//! Read-only Objective-C runtime metadata. The file-backed inspector and the
//! header exporter share the same parser for absolute and relative method lists.
use super::abi::*;
use super::types::{c_array, c_string, fixed, free, items, release_strings, section_name, Image};
use std::{collections::HashSet, ptr};

#[derive(Default)]
pub(super) struct Method {
    pub name: String,
    pub ty: String,
    pub imp: u64,
    pub class: bool,
    pub optional: bool,
}
#[derive(Default)]
pub(super) struct Entity {
    pub name: String,
    pub parent: String,
    pub address: u64,
    pub protocols: Vec<String>,
    pub methods: Vec<Method>,
    pub properties: Vec<(String, String)>,
    pub class_properties: Vec<(String, String)>,
    pub ivars: Vec<(String, String, u64)>,
}
#[derive(Default)]
pub(super) struct Runtime {
    pub classes: Vec<Entity>,
    pub categories: Vec<Entity>,
    pub protocols: Vec<Entity>,
}

struct Parser<'a, 'b> {
    image: &'a Image<'b>,
    segments: &'a [SegmentInfo],
    // Bound expansion when many records point to the same metadata list.
    remaining: usize,
}

impl<'a, 'b> Parser<'a, 'b> {
    fn offset(&self, va: u64) -> Option<u64> {
        let va = va & 0x0000_ffff_ffff_ffff;
        if va == 0 {
            return None;
        }
        self.segments.iter().find_map(|s| {
            let delta = va.checked_sub(s.vmaddr)?;
            if delta >= s.filesize {
                return None;
            }
            let off = s.fileoff.checked_add(delta)?;
            (off < self.image.len).then_some(off)
        })
    }
    fn word(&self, off: u64) -> u64 {
        self.image.u64(off).unwrap_or(0)
    }
    fn text(&self, va: u64) -> String {
        self.offset(va)
            .and_then(|o| self.image.name(o))
            .unwrap_or_default()
    }
    fn ro(&self, va: u64) -> Option<u64> {
        let cl = self.offset(va)?;
        if !self.image.fits(cl, 40) {
            return None;
        }
        let ro = self.offset(self.word(cl + 32) & !7)?;
        self.image.fits(ro, 72).then_some(ro)
    }
    fn class_name(&self, va: u64) -> String {
        self.ro(va)
            .map(|r| self.text(self.word(r + 24)))
            .unwrap_or_default()
    }
    fn consume(&mut self, count: usize) -> bool {
        if count > self.remaining {
            return false;
        }
        self.remaining -= count;
        true
    }
    fn records(&mut self, va: u64, min_stride: u32, method: bool) -> Option<(u64, u32, u32, u32)> {
        let off = self.offset(va)?;
        let flags = self.image.u32(off)?;
        let count = self.image.u32(off + 4)?;
        let small = method && flags >> 31 != 0;
        let min = if small { 12 } else { min_stride };
        let declared = if method { flags & 0xfffc } else { flags };
        let stride = if declared < min && method {
            min
        } else {
            declared
        };
        if stride < min
            || count > 10000
            || !self.image.fits(off + 8, count as u64 * stride as u64)
            || !self.consume(count as usize)
        {
            return None;
        }
        Some((off + 8, count, stride, flags))
    }
    fn methods(&mut self, va: u64, class: bool, optional: bool) -> Vec<Method> {
        let Some((start, count, stride, flags)) = self.records(va, 24, true) else {
            return Vec::new();
        };
        (0..count as u64)
            .filter_map(|i| {
                let p = start + i * stride as u64;
                let (selector, types, imp) = if flags >> 31 != 0 {
                    let base = va.checked_add(8 + i * stride as u64)?;
                    let relative = |field| {
                        base.checked_add(field)?
                            .checked_add_signed(self.image.u32(p + field)? as i32 as i64)
                    };
                    let name = relative(0)?;
                    (
                        if flags & (1 << 30) != 0 {
                            name
                        } else {
                            self.offset(name).map(|n| self.word(n)).unwrap_or(0)
                        },
                        relative(4)?,
                        relative(8)?,
                    )
                } else {
                    (self.word(p), self.word(p + 8), self.word(p + 16))
                };
                Some(Method {
                    name: self.text(selector),
                    ty: self.text(types),
                    imp,
                    class,
                    optional,
                })
            })
            .collect()
    }
    fn properties(&mut self, va: u64) -> Vec<(String, String)> {
        let Some((start, count, stride, _)) = self.records(va, 16, false) else {
            return Vec::new();
        };
        (0..count as u64)
            .map(|i| {
                let p = start + i * stride as u64;
                (self.text(self.word(p)), self.text(self.word(p + 8)))
            })
            .collect()
    }
    fn ivars(&mut self, va: u64) -> Vec<(String, String, u64)> {
        let Some((start, count, stride, _)) = self.records(va, 32, false) else {
            return Vec::new();
        };
        (0..count as u64)
            .map(|i| {
                let p = start + i * stride as u64;
                let off = self
                    .offset(self.word(p))
                    .and_then(|o| self.image.u32(o))
                    .unwrap_or(0);
                (
                    self.text(self.word(p + 8)),
                    self.text(self.word(p + 16)),
                    off as u64,
                )
            })
            .collect()
    }
    fn protocols(&mut self, va: u64) -> Vec<String> {
        let Some(off) = self.offset(va) else {
            return Vec::new();
        };
        let count = self.word(off);
        if count > 4096 || !self.image.fits(off + 8, count * 8) || !self.consume(count as usize) {
            return Vec::new();
        }
        (0..count)
            .filter_map(|i| self.offset(self.word(off + 8 + i * 8)))
            .map(|p| self.text(self.word(p + 8)))
            .collect()
    }
    fn class(&mut self, va: u64) -> Option<Entity> {
        let cl = self.offset(va)?;
        let ro = self.ro(va)?;
        let parent_va = self.word(cl + 8);
        let mut e = Entity {
            name: self.text(self.word(ro + 24)),
            parent: self.class_name(parent_va),
            address: va,
            methods: self.methods(self.word(ro + 32), false, false),
            properties: self.properties(self.word(ro + 64)),
            class_properties: Vec::new(),
            ivars: self.ivars(self.word(ro + 48)),
            protocols: self.protocols(self.word(ro + 40)),
        };
        if let Some(meta) = self.ro(self.word(cl)) {
            e.class_properties = self.properties(self.word(meta + 64));
            e.methods
                .extend(self.methods(self.word(meta + 32), true, false));
        }
        Some(e)
    }
    fn category(&mut self, va: u64) -> Option<Entity> {
        let p = self.offset(va)?;
        if !self.image.fits(p, 48) {
            return None;
        }
        let name = self.text(self.word(p));
        let parent = self.class_name(self.word(p + 8));
        if name.is_empty() && parent.is_empty() {
            return None;
        }
        let mut methods = self.methods(self.word(p + 16), false, false);
        methods.extend(self.methods(self.word(p + 24), true, false));
        Some(Entity {
            name,
            parent,
            address: va & 0x0000_ffff_ffff_ffff,
            methods,
            protocols: self.protocols(self.word(p + 32)),
            properties: self.properties(self.word(p + 40)),
            ..Entity::default()
        })
    }
    fn protocol(&mut self, va: u64) -> Option<Entity> {
        let p = self.offset(va)?;
        if !self.image.fits(p, 72) {
            return None;
        }
        let name = self.text(self.word(p + 8));
        if name.is_empty() {
            return None;
        }
        let mut methods = Vec::new();
        for group in 0..4 {
            methods.extend(self.methods(self.word(p + 24 + group * 8), group % 2 == 1, group >= 2));
        }
        Some(Entity {
            name,
            methods,
            protocols: self.protocols(self.word(p + 16)),
            properties: self.properties(self.word(p + 56)),
            class_properties: if self.image.u32(p + 64).unwrap_or(0) >= 96 && self.image.fits(p, 96)
            {
                self.properties(self.word(p + 88))
            } else {
                Vec::new()
            },
            ..Entity::default()
        })
    }
}

pub(super) fn categories_from_symbols(
    image: &Image<'_>,
    segments: &[SegmentInfo],
    candidates: Vec<(u64, String, String)>,
) -> Vec<Entity> {
    let mut parser = Parser {
        image,
        segments,
        remaining: 300_000,
    };
    let mut recovered = Vec::new();
    for (address, owner, name) in candidates {
        // Property and method list symbols can share the category prefix. Verify
        // the category_t name pointer before treating the address as a record.
        let Some(off) = parser.offset(address) else {
            continue;
        };
        if parser.text(parser.word(off)) != name {
            continue;
        }
        if let Some(mut entity) = parser.category(address) {
            entity.parent = owner;
            recovered.push(entity);
        }
    }
    recovered
}

pub(super) fn parse(
    image: &Image<'_>,
    segments: &[SegmentInfo],
    sections: &[SectionInfo],
) -> Runtime {
    let mut parser = Parser {
        image,
        segments,
        remaining: 300_000,
    };
    let mut result = Runtime::default();
    let mut seen = HashSet::new();
    for section in sections {
        let section_kind = if section_name(&section.sectname, b"__objc_classlist")
            || section_name(&section.sectname, b"__objc_nlclslist")
        {
            0
        } else if section_name(&section.sectname, b"__objc_catlist")
            || section_name(&section.sectname, b"__objc_nlcatlist")
            || section_name(&section.sectname, b"__objc_catlist2")
        {
            1
        } else if section_name(&section.sectname, b"__objc_protolist") {
            2
        } else {
            continue;
        };
        let start = section.offset as u64;
        let count = section.size / 8;
        if !image.fits(start, section.size)
            || count > if section_kind == 0 { 100000 } else { 10000 }
        {
            continue;
        }
        for i in 0..count {
            let va = parser.word(start + i * 8) & 0x0000_ffff_ffff_ffff;
            if va == 0 || !seen.insert((section_kind, va)) {
                continue;
            }
            if !parser.consume(1) {
                return result;
            }
            match section_kind {
                0 => {
                    if let Some(e) = parser.class(va) {
                        result.classes.push(e)
                    }
                }
                1 => {
                    if let Some(e) = parser.category(va) {
                        result.categories.push(e)
                    }
                }
                _ => {
                    if let Some(e) = parser.protocol(va) {
                        result.protocols.push(e)
                    }
                }
            }
        }
    }
    result
}

unsafe fn section(ctx: *const MachOContext, name: &[u8]) -> Option<SectionInfo> {
    let ctx = ctx.as_ref()?;
    let size = u64::try_from(ctx.file_size).ok()?;
    items(ctx.sections, ctx.section_count as usize)
        .iter()
        .find(|s| {
            section_name(&s.sectname, name)
                && s.offset as u64 <= size
                && s.size <= size - s.offset as u64
        })
        .copied()
}
#[no_mangle]
pub unsafe extern "C" fn objc_has_runtime_data(ctx: *const MachOContext) -> bool {
    [
        b"__objc_classlist".as_slice(),
        b"__objc_nlclslist",
        b"__objc_catlist",
        b"__objc_nlcatlist",
        b"__objc_catlist2",
        b"__objc_protolist",
    ]
    .into_iter()
    .any(|s| section(ctx, s).is_some())
}
#[no_mangle]
pub unsafe extern "C" fn objc_get_class_count(ctx: *const MachOContext) -> i32 {
    let Some(ctx) = ctx.as_ref() else { return 0 };
    let Some(im) = Image::file(ctx.file, ctx.file_size as u64, ctx.header.is_swapped) else {
        return 0;
    };
    let mut addresses = HashSet::new();
    for section in items(ctx.sections, ctx.section_count as usize) {
        if !(section_name(&section.sectname, b"__objc_classlist")
            || section_name(&section.sectname, b"__objc_nlclslist"))
        {
            continue;
        }
        let start = u64::from(section.offset);
        if section.size / 8 > 100000 || !im.fits(start, section.size) {
            continue;
        }
        for i in 0..section.size / 8 {
            if let Some(va) = im.u64(start + i * 8) {
                let va = va & 0x0000_ffff_ffff_ffff;
                if va != 0 {
                    addresses.insert(va);
                }
            }
        }
    }
    addresses.len() as i32
}

struct Members {
    instances: Vec<ObjCMethodInfo>,
    classes: Vec<ObjCMethodInfo>,
    properties: Vec<ObjCPropertyInfo>,
    protocols: Vec<*mut std::ffi::c_char>,
}
fn method(m: Method) -> ObjCMethodInfo {
    ObjCMethodInfo {
        name: fixed(&m.name),
        types: fixed(&m.ty),
        implementation: m.imp,
        is_class_method: m.class,
    }
}
fn members(e: &mut Entity) -> Members {
    let (classes, instances) = e
        .methods
        .drain(..)
        .map(method)
        .partition(|m| m.is_class_method);
    Members {
        instances,
        classes,
        properties: e
            .properties
            .drain(..)
            .map(|(n, a)| ObjCPropertyInfo {
                name: fixed(&n),
                attributes: fixed(&a),
            })
            .collect(),
        protocols: e.protocols.drain(..).map(|s| c_string(&s)).collect(),
    }
}
#[no_mangle]
pub unsafe extern "C" fn objc_parse_runtime(ctx: *const MachOContext) -> *mut ObjCRuntimeInfo {
    if !objc_has_runtime_data(ctx) {
        return ptr::null_mut();
    }
    let ctx = &*ctx;
    let Some(im) = Image::file(ctx.file, ctx.file_size as u64, ctx.header.is_swapped) else {
        return ptr::null_mut();
    };
    let runtime = parse(
        &im,
        items(ctx.segments, ctx.segment_count as usize),
        items(ctx.sections, ctx.section_count as usize),
    );
    let classes: Vec<_> = runtime
        .classes
        .into_iter()
        .map(|mut e| {
            let m = members(&mut e);
            ObjCClassInfo {
                name: fixed(&e.name),
                superclass_name: fixed(&e.parent),
                address: e.address,
                instance_method_count: m.instances.len() as i32,
                instance_methods: c_array(m.instances),
                class_method_count: m.classes.len() as i32,
                class_methods: c_array(m.classes),
                property_count: m.properties.len() as i32,
                properties: c_array(m.properties),
                ivar_count: e.ivars.len() as i32,
                ivars: c_array(
                    e.ivars
                        .into_iter()
                        .map(|(n, t, offset)| ObjCIvarInfo {
                            name: fixed(&n),
                            r#type: fixed(&t),
                            offset,
                        })
                        .collect(),
                ),
                protocol_count: m.protocols.len() as i32,
                protocols: c_array(m.protocols),
                is_swift: e.name.starts_with("_Tt") || e.name.contains('.'),
                is_meta_class: false,
            }
        })
        .collect();
    let categories: Vec<_> = runtime
        .categories
        .into_iter()
        .map(|mut e| {
            let m = members(&mut e);
            ObjCCategoryInfo {
                name: fixed(&e.name),
                class_name: fixed(&e.parent),
                instance_method_count: m.instances.len() as i32,
                instance_methods: c_array(m.instances),
                class_method_count: m.classes.len() as i32,
                class_methods: c_array(m.classes),
                property_count: m.properties.len() as i32,
                properties: c_array(m.properties),
                protocol_count: m.protocols.len() as i32,
                protocols: c_array(m.protocols),
            }
        })
        .collect();
    let protocols: Vec<_> = runtime
        .protocols
        .into_iter()
        .map(|e| ObjCProtocolInfo {
            name: fixed(&e.name),
            protocol_count: e.protocols.len() as u32,
            protocols: c_array(e.protocols.into_iter().map(|s| c_string(&s)).collect()),
            method_count: e.methods.len() as i32,
            methods: c_array(e.methods.into_iter().map(method).collect()),
        })
        .collect();
    Box::into_raw(Box::new(ObjCRuntimeInfo {
        class_count: classes.len() as i32,
        classes: c_array(classes),
        category_count: categories.len() as i32,
        categories: c_array(categories),
        protocol_count: protocols.len() as i32,
        protocols: c_array(protocols),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn objc_free_runtime_info(p: *mut ObjCRuntimeInfo) {
    if p.is_null() {
        return;
    }
    let r = Box::from_raw(p);
    for c in items(r.classes, r.class_count as usize) {
        free(c.instance_methods.cast());
        free(c.class_methods.cast());
        free(c.properties.cast());
        free(c.ivars.cast());
        release_strings(c.protocols, c.protocol_count as usize);
    }
    for c in items(r.categories, r.category_count as usize) {
        free(c.instance_methods.cast());
        free(c.class_methods.cast());
        free(c.properties.cast());
        release_strings(c.protocols, c.protocol_count as usize);
    }
    for c in items(r.protocols, r.protocol_count as usize) {
        free(c.methods.cast());
        release_strings(c.protocols, c.protocol_count as usize);
    }
    free(r.classes.cast());
    free(r.categories.cast());
    free(r.protocols.cast());
}
