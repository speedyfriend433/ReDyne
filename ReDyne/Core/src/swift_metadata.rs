//! Swift context descriptors, protocol conformances and stored field records.
use super::abi::*;
use super::types::{c_array, c_string, free, items, section_name, Image};
use std::ffi::{c_char, c_void};
use std::ptr;

fn descriptors<'a>(
    im: &'a Image<'_>,
    section: Option<&SectionInfo>,
) -> impl Iterator<Item = u64> + 'a {
    let (base, count) = section.map_or((0, 0), |s| (s.offset as u64, (s.size / 4).min(8192)));
    (0..count).filter_map(move |i| im.relative(base + i * 4))
}

fn descriptor_name(im: &Image<'_>, descriptor: u64) -> Option<String> {
    im.name(im.relative(descriptor.checked_add(8)?)?)
}

fn parse_type(im: &Image<'_>, address: u64) -> Option<SwiftTypeDescriptor> {
    if !im.fits(address, 20) {
        return None;
    }
    let flags = im.u32(address)?;
    let kind = match flags & 31 {
        16 => SWIFT_TYPE_CLASS,
        17 => SWIFT_TYPE_STRUCT,
        18 => SWIFT_TYPE_ENUM,
        _ => return None,
    };
    let name = descriptor_name(im, address)?;
    let fields = im
        .u32(address + if kind == SWIFT_TYPE_CLASS { 32 } else { 20 })
        .unwrap_or(0);
    Some(SwiftTypeDescriptor {
        name: c_string(&name),
        mangledName: c_string(&name),
        kind,
        address,
        fieldCount: if fields <= 10000 { fields } else { 0 },
        flags,
        isGeneric: flags & 128 != 0,
        hasVTable: kind == SWIFT_TYPE_CLASS && flags & (1 << 15) != 0,
    })
}

fn parse_conformance(im: &Image<'_>, address: u64) -> Option<SwiftProtocolConformance> {
    if !im.fits(address, 16) {
        return None;
    }
    let protocol = im.relative(address).and_then(|p| descriptor_name(im, p));
    let reference_kind = (im.u32(address + 12)? >> 3) & 7;
    let owner = im.relative(address + 4).and_then(|p| {
        if reference_kind == 0 {
            descriptor_name(im, p)
        } else {
            im.name(p)
        }
    });
    if protocol.is_none() && owner.is_none() {
        return None;
    }
    Some(SwiftProtocolConformance {
        protocolName: c_string(protocol.as_deref().unwrap_or("<unknown>")),
        typeName: c_string(owner.as_deref().unwrap_or("<unknown>")),
        address,
    })
}

fn parse_fields(im: &Image<'_>, section: &SectionInfo) -> Vec<SwiftFieldDescriptor> {
    let mut result = Vec::new();
    let base = section.offset as u64;
    let end = base + section.size;
    let mut append_descriptor = |desc: u64, bound: u64, legacy: bool| -> Option<u64> {
        if desc > bound || bound - desc < 16 {
            return None;
        }
        let declared = im.u16(desc + 10)? as u64;
        let stride = if legacy && declared == 0 {
            12
        } else {
            declared
        };
        let count = im.u32(desc + 12)? as u64;
        if stride < 12 || count > (bound - desc - 16) / stride {
            return None;
        }
        let owner = im.relative(desc).and_then(|p| im.name(p));
        for i in 0..count {
            if result.len() == 8192 {
                break;
            }
            let record = desc + 16 + stride * i;
            let Some(name) = im.relative(record + 8).and_then(|p| im.name(p)) else {
                continue;
            };
            let ty = im.relative(record + 4).and_then(|p| im.name(p));
            let flags = im.u32(record)?;
            result.push(SwiftFieldDescriptor {
                name: c_string(&name),
                typeName: c_string(ty.as_deref().unwrap_or("<unknown>")),
                ownerName: c_string(owner.as_deref().unwrap_or("<unknown>")),
                isMutable: flags & 2 != 0,
                isIndirect: flags & 1 != 0,
            });
        }
        Some(desc + 16 + stride * count)
    };
    // Native images contain consecutive field descriptors. Also accept the
    // relative-pointer table layout understood by earlier versions of ReDyne.
    if let Some(mut next) = append_descriptor(base, end, false) {
        while let Some(after) = append_descriptor(next, end, false) {
            next = after;
        }
    } else {
        for desc in descriptors(im, Some(section)) {
            append_descriptor(desc, im.len, true);
        }
    }
    result
}

#[no_mangle]
pub unsafe extern "C" fn swift_metadata_parse(
    file: *mut c_void,
    sections: *const SectionInfo,
    count: u32,
    size: u64,
    _is64: bool,
) -> *mut SwiftMetadataResult {
    if file.is_null() || sections.is_null() || count == 0 || size == 0 {
        return ptr::null_mut();
    }
    let Some(im) = Image::file(file, size, false) else {
        return ptr::null_mut();
    };
    let sections = items(sections, count as usize);
    let find = |name: &[u8]| {
        sections
            .iter()
            .find(|s| section_name(&s.sectname, name) && im.fits(s.offset as u64, s.size))
    };
    let (ty, conf, field) = (
        find(b"__swift5_types"),
        find(b"__swift5_proto"),
        find(b"__swift5_fieldmd"),
    );
    let types: Vec<_> = descriptors(&im, ty)
        .filter_map(|p| parse_type(&im, p))
        .take(4096)
        .collect();
    let confs: Vec<_> = descriptors(&im, conf)
        .filter_map(|p| parse_conformance(&im, p))
        .take(4096)
        .collect();
    let fields = field.map_or_else(Vec::new, |s| parse_fields(&im, s));
    let result = SwiftMetadataResult {
        hasSwiftMetadata: ty.is_some() || conf.is_some() || field.is_some(),
        typeCount: types.len() as u32,
        conformanceCount: confs.len() as u32,
        fieldCount: fields.len() as u32,
        totalClasses: types.iter().filter(|t| t.kind == SWIFT_TYPE_CLASS).count() as u32,
        totalStructs: types.iter().filter(|t| t.kind == SWIFT_TYPE_STRUCT).count() as u32,
        totalEnums: types.iter().filter(|t| t.kind == SWIFT_TYPE_ENUM).count() as u32,
        totalProtocols: 0,
        types: c_array(types),
        conformances: c_array(confs),
        fields: c_array(fields),
    };
    Box::into_raw(Box::new(result))
}

#[no_mangle]
pub unsafe extern "C" fn swift_metadata_free(p: *mut SwiftMetadataResult) {
    if p.is_null() {
        return;
    }
    let r = Box::from_raw(p);
    for t in items(r.types, r.typeCount as usize) {
        free(t.name.cast());
        free(t.mangledName.cast());
    }
    for c in items(r.conformances, r.conformanceCount as usize) {
        free(c.typeName.cast());
        free(c.protocolName.cast());
    }
    for f in items(r.fields, r.fieldCount as usize) {
        free(f.name.cast());
        free(f.typeName.cast());
        free(f.ownerName.cast());
    }
    free(r.types.cast());
    free(r.conformances.cast());
    free(r.fields.cast());
}

#[no_mangle]
pub extern "C" fn swift_type_kind_string(kind: SwiftTypeKind) -> *const c_char {
    let name: &[u8] = match kind {
        SWIFT_TYPE_CLASS => b"Class\0",
        SWIFT_TYPE_STRUCT => b"Struct\0",
        SWIFT_TYPE_ENUM => b"Enum\0",
        SWIFT_TYPE_PROTOCOL => b"Protocol\0",
        _ => b"Unknown\0",
    };
    name.as_ptr().cast()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CStr;

    #[test]
    fn reads_inline_and_legacy_field_descriptors() {
        let mut data = [0u8; 160];
        let base = 48;
        let field = base + 16;
        data[4..8].copy_from_slice(&(base as i32 - 4).to_le_bytes());
        data[base..base + 4].copy_from_slice(&(108 - base as i32).to_le_bytes());
        data[base + 10..base + 12].copy_from_slice(&12u16.to_le_bytes());
        data[base + 12..base + 16].copy_from_slice(&1u32.to_le_bytes());
        data[field..field + 4].copy_from_slice(&2u32.to_le_bytes());
        data[field + 4..field + 8].copy_from_slice(&(120 - field as i32 - 4).to_le_bytes());
        data[field + 8..field + 12].copy_from_slice(&(132 - field as i32 - 8).to_le_bytes());
        data[108..113].copy_from_slice(b"Owner");
        data[120..123].copy_from_slice(b"Int");
        data[132..137].copy_from_slice(b"count");
        let im = Image::memory(&data, false);
        for (offset, size) in [(base as u32, 28), (4, 4)] {
            let fields = parse_fields(
                &im,
                &SectionInfo {
                    offset,
                    size,
                    ..Default::default()
                },
            );
            assert_eq!(fields.len(), 1);
            let f = &fields[0];
            assert!(f.isMutable && !f.isIndirect);
            unsafe {
                assert_eq!(CStr::from_ptr(f.name), c"count");
                assert_eq!(CStr::from_ptr(f.ownerName), c"Owner");
                assert_eq!(CStr::from_ptr(f.typeName), c"Int");
                free(f.name.cast());
                free(f.typeName.cast());
                free(f.ownerName.cast());
            }
        }
    }
}
