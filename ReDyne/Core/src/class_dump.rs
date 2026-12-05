//! Objective-C declarations rendered from the shared runtime parser or exported
//! symbol names. All memory exposed by ClassDumpC.h is owned by the C caller.
use super::abi::*;
use super::objc::{parse, Entity, Runtime};
use super::types::{c_array, c_string, free, input, items, release_strings, Image};
use std::collections::{HashMap, HashSet};
use std::ffi::{c_char, c_void, CStr, OsStr};
use std::fmt::Write;
use std::fs::File;
use std::os::unix::ffi::OsStrExt;
use std::ptr;
#[path = "class_dump/encoding.rs"]
mod encoding;

fn slice(im: &Image<'_>) -> Option<(u64, u64)> {
    let magic = im.u32(0)?;
    if magic == 0xfeedfacf {
        return Some((0, im.len));
    }
    let (stride, wide) = match magic {
        0xbebafeca => (20, false),
        0xbfbafeca => (32, true),
        _ => return None,
    };
    let count = im.u32(4)?.swap_bytes() as u64;
    let table_end = 8 + count * stride;
    if table_end > im.len {
        return None;
    }
    for i in 0..count {
        let arch = 8 + stride * i;
        if im.u32(arch)?.swap_bytes() != 0x0100000c {
            continue;
        }
        let (base, len) = if wide {
            (
                im.u64(arch + 8)?.swap_bytes(),
                im.u64(arch + 16)?.swap_bytes(),
            )
        } else {
            (
                im.u32(arch + 8)?.swap_bytes() as u64,
                im.u32(arch + 12)?.swap_bytes() as u64,
            )
        };
        if base < table_end || !im.fits(base, len) || base % 8 != 0 || im.u32(base)? != 0xfeedfacf {
            return None;
        }
        return Some((base, len));
    }
    None
}

fn inspect(im: &Image<'_>, metadata: bool, names: bool) -> Option<Runtime> {
    let (base, len) = slice(im)?;
    let bounded = im.window(base, len)?;
    // Small slices fit in a single bounded read. Metadata pointer chasing otherwise
    // repeatedly evicts pages containing the same selector and type strings.
    if len <= 8 * 1024 * 1024 {
        bounded.with_bytes(0, len as usize, |bytes| {
            inspect_slice(&Image::memory(bytes, false), metadata, names)
        })?
    } else {
        inspect_slice(&bounded, metadata, names)
    }
}

fn inspect_slice(im: &Image<'_>, metadata: bool, names: bool) -> Option<Runtime> {
    let len = im.len;
    if len < 32 {
        return None;
    }
    let count = im.u32(16)?;
    let commands = im.u32(20)? as u64;
    if commands > len - 32 {
        return None;
    }
    let mut lc = 32;
    let end = lc + commands;
    let mut segments = Vec::new();
    let mut sections = Vec::new();
    let mut symtab = None;
    let mut bind_stream = None;
    let mut section_count = 0;
    for _ in 0..count {
        if end - lc < 8 {
            break;
        }
        let cmd = im.u32(lc)?;
        let size = im.u32(lc + 4)? as u64;
        if size < 8 || size > end - lc || size % 8 != 0 {
            break;
        }
        if cmd == 2 && size >= 24 {
            symtab = Some((
                im.u32(lc + 8)?,
                im.u32(lc + 12)?,
                im.u32(lc + 16)?,
                im.u32(lc + 20)?,
            ));
        }
        if metadata && matches!(cmd, 0x22 | 0x8000_0022) && size >= 48 {
            bind_stream = Some((im.u32(lc + 16)?, im.u32(lc + 20)?));
        }
        if cmd == 0x19 && size >= 72 {
            let nsects = im.u32(lc + 64)? as u64;
            let fileoff = im.u64(lc + 40)?;
            let filesize = im.u64(lc + 48)?;
            if nsects > (size - 72) / 80 {
                break;
            }
            section_count += nsects;
            if fileoff <= len && filesize <= len - fileoff {
                segments.push(SegmentInfo {
                    vmaddr: im.u64(lc + 24)?,
                    fileoff,
                    filesize,
                    ..Default::default()
                });
                for i in 0..nsects {
                    let p = lc + 72 + i * 80;
                    let sz = im.u64(p + 40)?;
                    let off = im.u32(p + 48)? as u64;
                    if off > len || sz > len - off {
                        continue;
                    }
                    let Ok(offset) = u32::try_from(off) else {
                        continue;
                    };
                    let mut sec = SectionInfo {
                        size: sz,
                        offset,
                        ..Default::default()
                    };
                    im.with_bytes(p, 16, |name| {
                        for (dst, src) in sec.sectname.iter_mut().zip(name) {
                            *dst = *src as c_char;
                        }
                    })?;
                    sections.push(sec);
                }
            }
        }
        lc += size;
    }
    let mut found = if metadata {
        parse(im, &segments, &sections)
    } else {
        Runtime::default()
    };
    if let Some((off, size)) =
        bind_stream.filter(|(_, size)| *size > 0 && *size <= 16 * 1024 * 1024)
    {
        // The class superclass field and category target field both occupy slot one.
        let mut parents: HashMap<_, _> = found
            .classes
            .iter_mut()
            .chain(&mut found.categories)
            .filter(|e| e.parent.is_empty())
            .filter_map(|e| Some((e.address.checked_add(8)?, &mut e.parent)))
            .collect();
        if !parents.is_empty() {
            im.with_bytes(u64::from(off), size as usize, |bytes| {
                for bind in crate::dyld::bindings(bytes, 8, false).unwrap_or_default() {
                    if bind.kind != 1 || bind.addend != 0 {
                        continue;
                    }
                    let Some(seg) = segments.get(usize::from(bind.segment)) else {
                        continue;
                    };
                    if bind.address >= seg.filesize {
                        continue;
                    }
                    let Some(slot) = seg.vmaddr.checked_add(bind.address) else {
                        continue;
                    };
                    if let Some(name) = bind
                        .name
                        .strip_prefix(b"_OBJC_CLASS_$_")
                        .and_then(|b| std::str::from_utf8(b).ok())
                    {
                        if let Some(parent) = parents.remove(&slot) {
                            *parent = name.to_string();
                        }
                    }
                }
            });
        }
    }
    if names {
        if let Some((symbols, count, strings, size)) = symtab {
            add_defined_symbols(
                im,
                (symbols, count, strings, size),
                section_count,
                &segments,
                &mut found,
            );
        }
    }
    Some(found)
}

fn strings(values: impl IntoIterator<Item = String>) -> (*mut *mut c_char, u32) {
    let v: Vec<_> = values.into_iter().map(|s| c_string(&s)).collect();
    let count = v.len() as u32;
    (c_array(v), count)
}

unsafe fn push<T>(ptr: &mut *mut T, count: &mut u32, cap: &mut u32, value: T) {
    extern "C" {
        fn realloc(p: *mut c_void, n: usize) -> *mut c_void;
    }
    if *count >= *cap || ptr.is_null() {
        let new_cap = (*cap).saturating_mul(2).max(16);
        let layout = std::alloc::Layout::array::<T>(new_cap as usize).expect("C result array");
        let p = realloc((*ptr).cast(), layout.size()).cast::<T>();
        if p.is_null() {
            std::alloc::handle_alloc_error(layout)
        }
        *ptr = p;
        *cap = new_cap;
    }
    ptr.add(*count as usize).write(value);
    *count += 1;
}

fn swift(name: &str) -> bool {
    name.contains("_Tt") || name.contains("Swift")
}
fn declarations(e: &Entity, class: bool) -> (*mut *mut c_char, u32) {
    strings(
        e.methods
            .iter()
            .filter(|m| m.class == class && !m.name.is_empty())
            .map(|m| encoding::signature(&m.name, &m.ty, m.class)),
    )
}

unsafe fn add_class(r: &mut class_dump_result_t, e: Entity) {
    let (instances, ic) = declarations(&e, false);
    let (class_methods, cc) = declarations(&e, true);
    let (protocols, pc) = strings(e.protocols.into_iter().filter(|n| !n.is_empty()));
    let (properties, prc) = strings(
        e.properties
            .iter()
            .filter(|(n, _)| !n.is_empty())
            .map(|(n, a)| encoding::property(n, a))
            .chain(
                e.class_properties
                    .iter()
                    .filter(|(n, _)| !n.is_empty())
                    .map(|(n, a)| encoding::property_declaration(n, a, true)),
            ),
    );
    let (ivars, vc) = strings(
        e.ivars
            .iter()
            .filter(|(n, _, _)| !n.is_empty())
            .map(|(n, ty, _)| encoding::ivar(n, Some(ty))),
    );
    push(
        &mut r.classes,
        &mut r.classCount,
        &mut r.classCapacity,
        class_dump_info_t {
            className: c_string(&e.name),
            superclassName: c_string(&e.parent),
            isSwift: swift(&e.name),
            isMetaClass: false,
            protocols,
            protocolCount: pc,
            instanceMethods: instances,
            instanceMethodCount: ic,
            classMethods: class_methods,
            classMethodCount: cc,
            ivars,
            ivarCount: vc,
            properties,
            propertyCount: prc,
        },
    );
}
unsafe fn add_category(r: &mut class_dump_result_t, e: Entity) {
    let (instances, ic) = declarations(&e, false);
    let (class_methods, cc) = declarations(&e, true);
    let (protocols, pc) = strings(e.protocols.into_iter().filter(|n| !n.is_empty()));
    let (properties, prc) = strings(
        e.properties
            .iter()
            .filter(|(n, _)| !n.is_empty())
            .map(|(n, a)| encoding::property(n, a)),
    );
    push(
        &mut r.categories,
        &mut r.categoryCount,
        &mut r.categoryCapacity,
        category_dump_info_t {
            categoryName: c_string(&e.name),
            className: c_string(if e.parent.is_empty() {
                "UnknownClass"
            } else {
                &e.parent
            }),
            protocols,
            protocolCount: pc,
            instanceMethods: instances,
            instanceMethodCount: ic,
            classMethods: class_methods,
            classMethodCount: cc,
            properties,
            propertyCount: prc,
        },
    );
}
unsafe fn add_protocol(r: &mut class_dump_result_t, e: Entity) {
    let mut methods = Vec::new();
    let mut optional = Vec::new();
    let optional_getters: HashSet<_> = e
        .methods
        .iter()
        .filter(|m| m.optional)
        .map(|m| (m.class, m.name.as_str()))
        .collect();
    for (class, properties) in [(false, e.properties), (true, e.class_properties)] {
        for (name, attributes) in properties.into_iter().filter(|(name, _)| !name.is_empty()) {
            let getter = attributes
                .split(',')
                .find_map(|a| a.strip_prefix('G'))
                .unwrap_or(&name);
            let dst = if optional_getters.contains(&(class, getter)) {
                &mut optional
            } else {
                &mut methods
            };
            dst.push(encoding::property_declaration(&name, &attributes, class));
        }
    }
    for m in e.methods.into_iter().filter(|m| !m.name.is_empty()) {
        let dst = if m.optional {
            &mut optional
        } else {
            &mut methods
        };
        dst.push(encoding::signature(&m.name, &m.ty, m.class));
    }
    if !optional.is_empty() {
        methods.push("@optional".to_owned());
        methods.extend(optional);
    }
    let (methods, mc) = strings(methods);
    let (protocols, pc) = strings(e.protocols.into_iter().filter(|n| !n.is_empty()));
    push(
        &mut r.protocols,
        &mut r.protocolCount,
        &mut r.protocolCapacity,
        protocol_dump_info_t {
            protocolName: c_string(&e.name),
            methods,
            methodCount: mc,
            protocols,
            protocolCount: pc,
        },
    );
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Class,
    Category,
    Protocol,
}
unsafe fn merge(r: &mut class_dump_result_t, found: Runtime, only: Option<Kind>) {
    if only.is_none() || only == Some(Kind::Class) {
        let mut seen: HashSet<_> = items(r.classes, r.classCount as usize)
            .iter()
            .filter_map(|x| input(x.className).map(|s| s.into_owned()))
            .collect();
        for e in found.classes {
            if !e.name.is_empty() && seen.insert(e.name.clone()) {
                add_class(r, e);
            }
        }
    }
    if only.is_none() || only == Some(Kind::Category) {
        let mut seen: HashSet<_> = items(r.categories, r.categoryCount as usize)
            .iter()
            .map(|x| {
                (
                    input(x.categoryName).unwrap_or_default().into_owned(),
                    input(x.className).unwrap_or_default().into_owned(),
                )
            })
            .collect();
        for e in found.categories {
            let owner = if e.parent.is_empty() {
                "UnknownClass"
            } else {
                &e.parent
            };
            if !e.name.is_empty()
                && (e.parent.is_empty() || seen.insert((e.name.clone(), owner.to_string())))
            {
                add_category(r, e);
            }
        }
    }
    if only.is_none() || only == Some(Kind::Protocol) {
        let mut seen: HashSet<_> = items(r.protocols, r.protocolCount as usize)
            .iter()
            .filter_map(|x| input(x.protocolName).map(|s| s.into_owned()))
            .collect();
        for e in found.protocols {
            if !e.name.is_empty() && seen.insert(e.name.clone()) {
                add_protocol(r, e);
            }
        }
    }
}

fn add_defined_symbols(
    im: &Image<'_>,
    table: (u32, u32, u32, u32),
    section_count: u64,
    segments: &[SegmentInfo],
    found: &mut Runtime,
) {
    let (offset, count, strings, size) = table;
    let mut candidates = Vec::new();
    if !im.fits(offset as u64, count as u64 * 16) || !im.fits(strings as u64, size as u64) {
        return;
    }
    let mut categories: HashMap<_, _> = found
        .categories
        .iter_mut()
        .map(|e| (e.address, e))
        .collect();
    let mut classes: HashSet<_> = found.classes.iter().map(|e| e.name.clone()).collect();
    let mut protocols: HashSet<_> = found.protocols.iter().map(|e| e.name.clone()).collect();
    // Keep symbol reads bounded even for very large file-backed slices.
    for i in 0..count {
        let off = offset as u64 + i as u64 * 16;
        let Some((index, kind, section, address)) = im.with_bytes(off, 16, |entry| {
            (
                u32::from_le_bytes(entry[..4].try_into().unwrap()),
                entry[4],
                entry[5],
                u64::from_le_bytes(entry[8..].try_into().unwrap()),
            )
        }) else {
            break;
        };
        if kind & 0xee != 0x0e
            || section == 0
            || u64::from(section) > section_count
            || index >= size
        {
            continue;
        }
        im.with_bytes(
            strings as u64 + index as u64,
            (size - index).min(4096) as usize,
            |bytes| {
                let bytes = bytes.strip_prefix(b"_").unwrap_or(bytes);
                if !bytes.starts_with(b"OBJC_") && !bytes.starts_with(b"_OBJC_") {
                    return;
                }
                let Some(end) = bytes.iter().position(|&b| b == 0) else {
                    return;
                };
                let Ok(name) = std::str::from_utf8(&bytes[..end]) else {
                    return;
                };
                let name = name.trim_start_matches('_');
                if let Some(n) = name
                    .strip_prefix("OBJC_CLASS_$_")
                    .or_else(|| name.strip_prefix("OBJC_METACLASS_$_"))
                {
                    if !n.is_empty() && classes.insert(n.to_owned()) {
                        found.classes.push(Entity {
                            name: n.into(),
                            ..Entity::default()
                        });
                    }
                } else if let Some(n) = name.strip_prefix("OBJC_PROTOCOL_$_") {
                    if !n.is_empty() && protocols.insert(n.to_owned()) {
                        found.protocols.push(Entity {
                            name: n.into(),
                            ..Entity::default()
                        });
                    }
                } else if let Some((owner, category)) = name
                    .strip_prefix("OBJC_$_CATEGORY_")
                    .and_then(|s| s.split_once("_$_"))
                {
                    if let Some(entity) = categories.get_mut(&address) {
                        if entity.parent.is_empty() && entity.name == category {
                            entity.parent = owner.to_owned();
                        }
                    } else {
                        candidates.push((address, owner.to_owned(), category.to_owned()));
                    }
                }
            },
        );
    }
    found
        .categories
        .extend(super::objc::categories_from_symbols(
            im, segments, candidates,
        ));
}

unsafe fn data_image<'a>(p: *const c_char, len: usize) -> Option<Image<'a>> {
    if p.is_null() || len > isize::MAX as usize {
        return None;
    }
    Some(Image::memory(items(p.cast::<u8>(), len), false))
}

#[no_mangle]
pub unsafe extern "C" fn class_dump_binary(path: *const c_char) -> *mut class_dump_result_t {
    if path.is_null() {
        return ptr::null_mut();
    }
    let path = OsStr::from_bytes(CStr::from_ptr(path).to_bytes());
    let Ok(file) = File::open(path) else {
        return ptr::null_mut();
    };
    let Ok(meta) = file.metadata() else {
        return ptr::null_mut();
    };
    if !meta.is_file() || meta.len() == 0 {
        return ptr::null_mut();
    }
    let im = Image::from_file(file, meta.len(), false);
    let Some(found) = inspect(&im, true, true) else {
        return ptr::null_mut();
    };
    let mut r = class_dump_result_t::default();
    merge(&mut r, found, None);
    c_array(vec![r])
}
#[no_mangle]
pub unsafe extern "C" fn analyze_objc_runtime_sections(
    p: *const c_char,
    len: usize,
    r: *mut class_dump_result_t,
) {
    if let (Some(r), Some(found)) = (
        r.as_mut(),
        data_image(p, len).and_then(|im| inspect(&im, true, false)),
    ) {
        merge(r, found, None)
    }
}
#[no_mangle]
pub unsafe extern "C" fn analyze_symbol_table_for_objc(
    p: *const c_char,
    len: usize,
    r: *mut class_dump_result_t,
) {
    if let (Some(r), Some(found)) = (
        r.as_mut(),
        data_image(p, len).and_then(|im| inspect(&im, false, true)),
    ) {
        merge(r, found, None);
    }
}
#[no_mangle]
pub unsafe extern "C" fn analyze_strings_for_objc(
    p: *const c_char,
    len: usize,
    r: *mut class_dump_result_t,
) {
    analyze_objc_runtime_sections(p, len, r)
}
macro_rules! analysis {
    ($name:ident,$field:ident,$kind:ident,$add:ident,$table:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(
            p: *const c_char,
            len: usize,
            r: *mut class_dump_result_t,
        ) -> bool {
            let (Some(r), Some(im)) = (r.as_mut(), data_image(p, len)) else {
                return false;
            };
            if r.$field == 0 {
                if let Some(found) = inspect(&im, true, false) {
                    merge(r, found, Some(Kind::$kind))
                }
            }
            r.$field != 0
        }
        #[no_mangle]
        pub unsafe extern "C" fn $add(r: *mut class_dump_result_t, p: *const c_char) {
            let (Some(r), Some(name)) = (r.as_mut(), input(p)) else {
                return;
            };
            let mut found = Runtime::default();
            found.$table.push(Entity {
                name: name.into_owned(),
                ..Default::default()
            });
            merge(r, found, Some(Kind::$kind));
        }
    };
}
analysis!(
    class_dump_analyze_classes,
    classCount,
    Class,
    add_class_to_result,
    classes
);
analysis!(
    class_dump_analyze_categories,
    categoryCount,
    Category,
    add_category_to_result,
    categories
);
analysis!(
    class_dump_analyze_protocols,
    protocolCount,
    Protocol,
    add_protocol_to_result,
    protocols
);

unsafe fn append_protocols(out: &mut String, protocols: *mut *mut c_char, count: u32) {
    if count == 0 {
        return;
    }
    out.push_str(" <");
    for (i, &n) in items(protocols, count as usize).iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        out.push_str(input(n).as_deref().unwrap_or("UnknownProtocol"));
    }
    out.push('>');
}
unsafe fn append_methods(out: &mut String, methods: *mut *mut c_char, count: u32, class: bool) {
    for &p in items(methods, count as usize) {
        let Some(s) = input(p) else { continue };
        if s == "@optional" || s == "@required" {
            let _ = writeln!(out, "{s}");
        } else if s.starts_with(['-', '+']) || s.starts_with("@property ") {
            let _ = writeln!(out, "{s};");
        } else {
            let _ = writeln!(out, "{};", encoding::signature(&s, "", class));
        }
    }
}
unsafe fn append_properties(out: &mut String, props: *mut *mut c_char, count: u32) {
    for &p in items(props, count as usize) {
        if let Some(s) = input(p) {
            if !s.starts_with("@property") {
                out.push_str("@property unknown_type ");
            }
            let _ = writeln!(out, "{s};");
        }
    }
}
unsafe fn class_header(c: &class_dump_info_t) -> Option<String> {
    let mut s = format!("@interface {}", input(c.className)?);
    if let Some(parent) = input(c.superclassName).filter(|n| !n.is_empty()) {
        let _ = write!(s, " : {parent}");
    }
    append_protocols(&mut s, c.protocols, c.protocolCount);
    s.push('\n');
    if c.ivarCount > 0 {
        s.push_str("{\n");
        for &p in items(c.ivars, c.ivarCount as usize) {
            let _ = writeln!(
                s,
                "    {};",
                input(p).as_deref().unwrap_or("unknown_type unknown_ivar")
            );
        }
        s.push_str("}\n");
    }
    append_properties(&mut s, c.properties, c.propertyCount);
    append_methods(&mut s, c.instanceMethods, c.instanceMethodCount, false);
    append_methods(&mut s, c.classMethods, c.classMethodCount, true);
    s.push_str("@end\n\n");
    Some(s)
}
unsafe fn category_header(c: &category_dump_info_t) -> Option<String> {
    let mut s = format!(
        "@interface {} ({})",
        input(c.className)?,
        input(c.categoryName)?
    );
    append_protocols(&mut s, c.protocols, c.protocolCount);
    s.push('\n');
    append_properties(&mut s, c.properties, c.propertyCount);
    append_methods(&mut s, c.instanceMethods, c.instanceMethodCount, false);
    append_methods(&mut s, c.classMethods, c.classMethodCount, true);
    s.push_str("@end\n\n");
    Some(s)
}
unsafe fn protocol_header(c: &protocol_dump_info_t) -> Option<String> {
    let mut s = format!("@protocol {}", input(c.protocolName)?);
    append_protocols(&mut s, c.protocols, c.protocolCount);
    s.push('\n');
    append_methods(&mut s, c.methods, c.methodCount, false);
    s.push_str("@end\n\n");
    Some(s)
}
macro_rules! header {
    ($name:ident,$alias:ident,$ty:ty,$render:ident) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *const $ty) -> *mut c_char {
            p.as_ref()
                .and_then(|v| $render(v))
                .map_or(ptr::null_mut(), |s| c_string(&s))
        }
        #[no_mangle]
        pub unsafe extern "C" fn $alias(p: *const $ty) -> *mut c_char {
            $name(p)
        }
    };
}
header!(
    class_dump_generate_class_header,
    class_dump_format_class_interface,
    class_dump_info_t,
    class_header
);
header!(
    class_dump_generate_category_header,
    class_dump_format_category_interface,
    category_dump_info_t,
    category_header
);
header!(
    class_dump_generate_protocol_header,
    class_dump_format_protocol_declaration,
    protocol_dump_info_t,
    protocol_header
);
#[no_mangle]
pub unsafe extern "C" fn class_dump_generate_header(path: *const c_char) -> *mut c_char {
    let p = class_dump_binary(path);
    let header = class_dump_render_header(p);
    class_dump_free_result(p);
    header
}

#[no_mangle]
pub unsafe extern "C" fn class_dump_render_header(p: *const class_dump_result_t) -> *mut c_char {
    let Some(r) = p.as_ref() else {
        return ptr::null_mut();
    };
    let classes = items(r.classes, r.classCount as usize);
    let protocols = items(r.protocols, r.protocolCount as usize);
    let mut s =
        String::from("// Generated by ReDyne Class Dump\n#import <Foundation/Foundation.h>\n\n");
    for c in classes {
        let _ = writeln!(s, "@class {};", input(c.className).unwrap_or_default());
    }
    for c in protocols {
        let _ = writeln!(
            s,
            "@protocol {};",
            input(c.protocolName).unwrap_or_default()
        );
    }
    for c in protocols {
        if let Some(h) = protocol_header(c) {
            s.push_str(&h)
        }
    }
    for c in classes {
        if let Some(h) = class_header(c) {
            s.push_str(&h)
        }
    }
    for c in items(r.categories, r.categoryCount as usize) {
        if let Some(h) = category_header(c) {
            s.push_str(&h)
        }
    }
    c_string(&s)
}
fn implementation(name: &str) -> *mut c_char {
    c_string(&format!(
        "@implementation {name}\n// Method bodies are unavailable in runtime metadata.\n@end\n"
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_format_class_implementation(
    p: *const class_dump_info_t,
) -> *mut c_char {
    p.as_ref()
        .and_then(|c| input(c.className))
        .map_or(ptr::null_mut(), |s| implementation(&s))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_format_category_implementation(
    p: *const category_dump_info_t,
) -> *mut c_char {
    let Some(c) = p.as_ref() else {
        return ptr::null_mut();
    };
    let (Some(n), Some(cat)) = (input(c.className), input(c.categoryName)) else {
        return ptr::null_mut();
    };
    implementation(&format!("{n} ({cat})"))
}

#[no_mangle]
pub unsafe extern "C" fn class_dump_free_class_info(p: *mut class_dump_info_t) {
    let Some(c) = p.as_mut() else { return };
    let c = std::mem::take(c);
    free(c.className.cast());
    free(c.superclassName.cast());
    release_strings(c.protocols, c.protocolCount as usize);
    release_strings(c.instanceMethods, c.instanceMethodCount as usize);
    release_strings(c.classMethods, c.classMethodCount as usize);
    release_strings(c.properties, c.propertyCount as usize);
    release_strings(c.ivars, c.ivarCount as usize);
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_free_category_info(p: *mut category_dump_info_t) {
    let Some(c) = p.as_mut() else { return };
    let c = std::mem::take(c);
    free(c.categoryName.cast());
    free(c.className.cast());
    release_strings(c.protocols, c.protocolCount as usize);
    release_strings(c.instanceMethods, c.instanceMethodCount as usize);
    release_strings(c.classMethods, c.classMethodCount as usize);
    release_strings(c.properties, c.propertyCount as usize);
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_free_protocol_info(p: *mut protocol_dump_info_t) {
    let Some(c) = p.as_mut() else { return };
    let c = std::mem::take(c);
    free(c.protocolName.cast());
    release_strings(c.protocols, c.protocolCount as usize);
    release_strings(c.methods, c.methodCount as usize);
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_free_result(p: *mut class_dump_result_t) {
    let Some(r) = p.as_ref() else { return };
    if !r.classes.is_null() {
        for i in 0..r.classCount {
            class_dump_free_class_info(r.classes.add(i as usize));
        }
    }
    if !r.categories.is_null() {
        for i in 0..r.categoryCount {
            class_dump_free_category_info(r.categories.add(i as usize));
        }
    }
    if !r.protocols.is_null() {
        for i in 0..r.protocolCount {
            class_dump_free_protocol_info(r.protocols.add(i as usize));
        }
    }
    free(r.classes.cast());
    free(r.categories.cast());
    free(r.protocols.cast());
    free(r.generatedHeader.cast());
    free(p.cast());
}
macro_rules! extracted {
    ($name:ident,$prefix:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *const c_char) -> *mut c_char {
            input(p).map_or(ptr::null_mut(), |s| {
                c_string(s.split_once($prefix).map_or(&*s, |(_, name)| name))
            })
        }
    };
}
extracted!(class_dump_extract_class_name, "_OBJC_CLASS_$_");
extracted!(class_dump_extract_category_name, "_OBJC_CATEGORY_$_");
extracted!(class_dump_extract_protocol_name, "_OBJC_PROTOCOL_$_");
unsafe fn printable_name(p: *const c_char, max: usize) -> *mut c_char {
    if p.is_null() {
        return ptr::null_mut();
    }
    // The original API permits bounded unterminated input.
    for i in 0..max {
        let c = *p.add(i) as u8;
        if c == 0 {
            return if i > 0 {
                c_string(std::str::from_utf8_unchecked(items(p.cast::<u8>(), i)))
            } else {
                ptr::null_mut()
            };
        }
        if !(32..127).contains(&c) {
            break;
        }
    }
    ptr::null_mut()
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_method_name(p: *const c_char) -> *mut c_char {
    printable_name(p, 512)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_property_name(p: *const c_char) -> *mut c_char {
    printable_name(p, 256)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_ivar_name(p: *const c_char) -> *mut c_char {
    printable_name(p, 256)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_is_swift_class(p: *const c_char) -> bool {
    input(p).is_some_and(|s| swift(&s))
}
macro_rules! predicate {
    ($name:ident,$pattern:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *const c_char) -> bool {
            input(p).is_some_and(|s| s.contains($pattern))
        }
    };
}
predicate!(class_dump_is_meta_class, "_OBJC_METACLASS_$_");
predicate!(class_dump_is_class_method, "_OBJC_$_CLASS_METHODS_");
predicate!(class_dump_is_instance_method, "_OBJC_$_INSTANCE_METHODS_");
predicate!(class_dump_is_optional_method, "optional");

fn log(s: std::fmt::Arguments<'_>) {
    use std::io::Write;
    let _ = writeln!(std::io::stdout().lock(), "[ClassDump] {s}");
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_analysis_start(p: *const c_char) {
    log(format_args!(
        "Starting class dump analysis of: {}",
        input(p).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_class_found(p: *const c_char, addr: u64) {
    log(format_args!(
        "Found class for dump: {} at {addr:#x}",
        input(p).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_category_found(p: *const c_char, c: *const c_char) {
    log(format_args!(
        "Found category for dump: {} on {}",
        input(p).unwrap_or_default(),
        input(c).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_protocol_found(p: *const c_char) {
    log(format_args!(
        "Found protocol for dump: {}",
        input(p).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_method_found(p: *const c_char, c: *const c_char) {
    log(format_args!(
        "Found method for dump: {} in {}",
        input(p).unwrap_or_default(),
        input(c).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_property_found(p: *const c_char, c: *const c_char) {
    log(format_args!(
        "Found property for dump: {} in {}",
        input(p).unwrap_or_default(),
        input(c).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_header_generated(p: *const c_char, size: usize) {
    log(format_args!(
        "Generated header: {} ({size} bytes)",
        input(p).unwrap_or_default()
    ))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_log_analysis_complete(p: *const class_dump_result_t) {
    if let Some(r) = p.as_ref() {
        log(format_args!(
            "Class dump complete: {} classes, {} categories, {} protocols",
            r.classCount, r.categoryCount, r.protocolCount
        ));
    }
}
