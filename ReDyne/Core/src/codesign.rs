//! Read the CodeDirectory and XML entitlements from a Mach-O embedded signature.
use crate::abi::{CodeSignatureInfo, EntitlementsInfo, MachOContext};
use crate::ffi::{copy_text, into_array, take_array};
use crate::macho::{find_command, read_at, Fields};
use std::ptr;

const SUPER_BLOB: u32 = 0xfade_0cc0;
const CODE_DIRECTORY: u32 = 0xfade_0c02;
const XML_ENTITLEMENTS: u32 = 0xfade_7171;
const DER_ENTITLEMENTS: u32 = 0xfade_7172;

fn location(ctx: &MachOContext) -> Option<(u64, u32)> {
    let cmd = find_command(ctx, 0x1d)?;
    let fields = Fields(&cmd, ctx.header.is_swapped);
    let offset = fields.u32(8)?;
    let size = fields.u32(12)?;
    if offset == 0 || size == 0 {
        return None;
    }
    let absolute = ctx.base_offset.checked_add(offset.into())?;
    if absolute.checked_add(size.into())? > u64::try_from(ctx.file_size).ok()? {
        return None;
    }
    Some((absolute, size))
}

// Each index references a blob whose length includes its eight-byte header.
fn visit(data: &[u8], mut on_blob: impl FnMut(u32, usize, Fields)) -> Option<()> {
    let big = match Fields(data, true).u32(0)? {
        SUPER_BLOB => true,
        n if n.swap_bytes() == SUPER_BLOB => false,
        _ => return None,
    };
    let header = Fields(data, big);
    let bytes = data.get(..header.u32(4)? as usize)?;
    let table = Fields(bytes, big);
    let count = table.u32(8)? as usize;
    let table_end = 12usize.checked_add(count.checked_mul(8)?)?;
    let index = bytes.get(12..table_end)?;
    for record in index.chunks_exact(8) {
        let row = Fields(record, big);
        let offset = row.u32(4)? as usize;
        if offset < table_end {
            return None;
        }
        let tail = bytes.get(offset..)?;
        let size = Fields(tail, big).u32(4)? as usize;
        if size < 8 {
            return None;
        }
        on_blob(row.u32(0)?, offset, Fields(tail.get(..size)?, big));
    }
    Some(())
}

fn read_name(blob: Fields<'_>, field: usize) -> Option<&[u8]> {
    let offset = blob.u32(field)? as usize;
    if offset == 0 {
        return None;
    }
    let tail = blob.0.get(offset..)?;
    Some(&tail[..tail.iter().position(|&b| b == 0)?])
}

#[no_mangle]
pub unsafe extern "C" fn codesign_is_signed(ctx: *mut MachOContext) -> bool {
    ctx.as_ref().and_then(location).is_some()
}

#[no_mangle]
pub unsafe extern "C" fn codesign_parse_signature(
    ctx: *mut MachOContext,
) -> *mut CodeSignatureInfo {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    let mut info = CodeSignatureInfo::default();
    if let Some((offset, size)) = location(ctx) {
        if let Some(data) = read_at(ctx, offset, size as usize) {
            let valid = visit(&data, |slot, at, blob| match blob.u32(0) {
                Some(CODE_DIRECTORY) if slot == 0 => {
                    info.code_directory_offset = at as u32;
                    info.is_adhoc_signed = blob.u32(12).is_some_and(|flags| flags & 2 != 0);
                    if let Some(name) = read_name(blob, 20) {
                        copy_text(&mut info.bundle_id, name);
                    }
                    if blob.u32(8).is_some_and(|version| version >= 0x20200) {
                        if let Some(team) = read_name(blob, 48) {
                            copy_text(&mut info.team_id, team);
                        }
                    }
                }
                Some(XML_ENTITLEMENTS | DER_ENTITLEMENTS) => info.has_entitlements = true,
                _ => {}
            });
            if valid.is_some() {
                info.is_signed = true;
                info.signature_size = size;
                if info.team_id[0] == 0 {
                    copy_text(&mut info.team_id, b"(not embedded)");
                }
                if info.bundle_id[0] == 0 {
                    copy_text(&mut info.bundle_id, b"(unknown)");
                }
            } else {
                info = CodeSignatureInfo::default();
            }
        }
    }
    Box::into_raw(Box::new(info))
}
#[no_mangle]
pub unsafe extern "C" fn codesign_parse_entitlements(
    ctx: *mut MachOContext,
) -> *mut EntitlementsInfo {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    let mut info = EntitlementsInfo::default();
    if let Some((offset, size)) = location(ctx) {
        if let Some(data) = read_at(ctx, offset, size as usize) {
            let mut xml_range = None;
            let valid = visit(&data, |_, at, blob| {
                if xml_range.is_none() && blob.u32(0) == Some(XML_ENTITLEMENTS) && blob.0.len() > 8
                {
                    xml_range = Some(at + 8..at + blob.0.len());
                }
            });
            if let (Some(()), Some(range)) = (valid, xml_range) {
                let mut xml = data[range].to_vec();
                info.xml_length = xml.len();
                xml.push(0);
                info.entitlements_xml = into_array(xml).cast();
            }
        }
    }
    Box::into_raw(Box::new(info))
}
#[no_mangle]
pub unsafe extern "C" fn codesign_free_signature(info: *mut CodeSignatureInfo) {
    if !info.is_null() {
        drop(Box::from_raw(info));
    }
}
#[no_mangle]
pub unsafe extern "C" fn codesign_free_entitlements(info: *mut EntitlementsInfo) {
    if !info.is_null() {
        let info = Box::from_raw(info);
        drop(take_array(info.entitlements_xml, info.xml_length + 1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indexed_entitlements_can_end_exactly_at_superblob_boundary() {
        let mut data = Vec::new();
        let xml = b"<plist/>";
        for word in [
            SUPER_BLOB,
            28 + 8,
            1,
            5,
            20,
            XML_ENTITLEMENTS,
            8 + xml.len() as u32,
        ] {
            data.extend_from_slice(&word.to_be_bytes());
        }
        data.extend_from_slice(xml);
        let mut found = false;
        assert!(visit(&data, |slot, _, blob| {
            assert_eq!(slot, 5);
            assert_eq!(blob.u32(0), Some(XML_ENTITLEMENTS));
            assert_eq!(&blob.0[8..], xml);
            found = true;
        })
        .is_some());
        assert!(found);
        data.pop();
        assert!(visit(&data, |_, _, _| {}).is_none());
    }
}
