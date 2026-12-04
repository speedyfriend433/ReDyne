//! Extract printable strings from raw bytes, C string sections and CFString records.
use crate::abi::{StringContext, StringInfo};
use crate::ffi::copy_text;
use crate::macho::{read_file, Fields};
use std::ffi::{c_char, c_void, CStr, CString};
use std::{ptr, slice};

const MIN_LENGTH: usize = 4;
const MAX_LENGTH: usize = 4095;
fn printable(byte: u8) -> bool {
    matches!(byte, b' '..=b'~' | b'\r' | b'\n' | b'\t')
}
#[no_mangle]
pub extern "C" fn redyne_is_printable(ch: c_char) -> bool {
    printable(ch as u8)
}

#[no_mangle]
pub extern "C" fn string_context_create(capacity: u32) -> *mut StringContext {
    let mut records = Vec::<StringInfo>::new();
    let capacity = if capacity == 0 { 256 } else { capacity };
    if records.try_reserve_exact(capacity as usize).is_err() {
        return ptr::null_mut();
    }
    let ctx = StringContext {
        strings: records.as_mut_ptr(),
        count: 0,
        capacity: records.capacity() as u32,
    };
    std::mem::forget(records);
    Box::into_raw(Box::new(ctx))
}

// StringContext publishes Vec's pointer, length and capacity through its original C fields.
// Reconstitute the Vec once per section, so the scanner can append directly.
unsafe fn collect(ctx: &mut StringContext, scan: impl FnOnce(&mut Vec<StringInfo>)) -> u32 {
    if ctx.strings.is_null() || ctx.count > ctx.capacity {
        return 0;
    }
    let mut records = Vec::from_raw_parts(ctx.strings, ctx.count as usize, ctx.capacity as usize);
    scan(&mut records);
    let count = records.len() as u32;
    let added = count - ctx.count;
    ctx.count = count;
    ctx.capacity = records.capacity() as u32;
    ctx.strings = records.as_mut_ptr();
    std::mem::forget(records);
    added
}

fn append(
    records: &mut Vec<StringInfo>,
    address: Option<u64>,
    offset: Option<u64>,
    bytes: &[u8],
    section: &[u8],
    cstring: bool,
) {
    let (Some(address), Some(offset)) = (address, offset) else {
        return;
    };
    if records.len() >= i32::MAX as usize || records.try_reserve(1).is_err() {
        return;
    }
    let Ok(content) = CString::new(bytes) else {
        return;
    };
    let mut info = StringInfo {
        address,
        offset,
        length: bytes.len() as u32,
        content: content.into_raw(),
        is_cstring: cstring,
        ..Default::default()
    };
    copy_text(&mut info.section, section);
    records.push(info);
}

#[no_mangle]
pub unsafe extern "C" fn string_extract_from_data(
    ctx: *mut StringContext,
    data: *const u8,
    size: usize,
    base: u64,
    section: *const c_char,
    minimum: u32,
) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    if data.is_null() || size > isize::MAX as usize {
        return 0;
    }
    let section = if section.is_null() {
        b""
    } else {
        CStr::from_ptr(section).to_bytes()
    };
    let bytes = slice::from_raw_parts(data, size);
    let minimum = (minimum as usize).max(MIN_LENGTH);
    collect(ctx, |records| {
        let mut start = 0;
        for (i, &byte) in bytes.iter().enumerate() {
            if printable(byte) {
                continue;
            }
            let len = (i - start).min(MAX_LENGTH);
            if byte == 0 && len >= minimum {
                append(
                    records,
                    base.checked_add(start as u64),
                    Some(start as u64),
                    &bytes[start..start + len],
                    section,
                    false,
                );
            }
            start = i + 1;
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn string_extract_cstrings(
    ctx: *mut StringContext,
    file: *mut c_void,
    offset: u64,
    size: u64,
    vmaddr: u64,
    section: *const c_char,
) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    let Ok(size) = usize::try_from(size) else {
        return 0;
    };
    let Some(data) = read_file(file, offset, size) else {
        return 0;
    };
    let section = if section.is_null() {
        b"__cstring"
    } else {
        CStr::from_ptr(section).to_bytes()
    };
    collect(ctx, |records| {
        let mut at = 0u64;
        for run in data.split(|b| *b == 0) {
            if (MIN_LENGTH..=MAX_LENGTH).contains(&run.len()) && run.iter().copied().all(printable)
            {
                append(
                    records,
                    vmaddr.checked_add(at),
                    offset.checked_add(at),
                    run,
                    section,
                    true,
                );
            }
            at += run.len() as u64 + 1;
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn string_extract_cfstrings(
    ctx: *mut StringContext,
    file: *mut c_void,
    offset: u64,
    size: u64,
    vmaddr: u64,
    wide: bool,
    file_data: *const u8,
    file_size: usize,
    text_vmaddr: u64,
    text_offset: u64,
) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    let stride = if wide { 32 } else { 16 };
    let Ok(size) = usize::try_from(size) else {
        return 0;
    };
    if size % stride != 0
        || file_size > isize::MAX as usize
        || !offset
            .checked_add(size as u64)
            .is_some_and(|n| n <= file_size as u64)
    {
        return 0;
    }
    let Some(data) = read_file(file, offset, size) else {
        return 0;
    };
    let mapped = if file_data.is_null() {
        None
    } else {
        Some(slice::from_raw_parts(file_data, file_size))
    };
    collect(ctx, |records| {
        for (i, entry) in data.chunks_exact(stride).enumerate() {
            let fields = Fields(entry, false);
            let pointer = fields.word(stride / 2, wide).unwrap();
            let len = fields.word(3 * stride / 4, wide).unwrap();
            if !(MIN_LENGTH as u64..=MAX_LENGTH as u64).contains(&len) {
                continue;
            }
            let Some(start) = pointer
                .checked_sub(text_vmaddr)
                .and_then(|rel| text_offset.checked_add(rel))
            else {
                continue;
            };
            let Some(end) = start.checked_add(len).filter(|n| *n <= file_size as u64) else {
                continue;
            };
            let owned;
            let content = if let Some(source) = mapped {
                &source[start as usize..end as usize]
            } else {
                let Some(buf) = read_file(file, start, len as usize) else {
                    continue;
                };
                owned = buf;
                &owned[..]
            };
            if content.iter().copied().all(printable) {
                let at = (i * stride) as u64;
                append(
                    records,
                    vmaddr.checked_add(at),
                    offset.checked_add(at),
                    content,
                    b"__cfstring",
                    false,
                );
            }
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn string_context_sort(ctx: *mut StringContext) {
    if let Some(ctx) = ctx.as_mut() {
        if !ctx.strings.is_null() {
            slice::from_raw_parts_mut(ctx.strings, ctx.count as usize)
                .sort_unstable_by_key(|s| s.address);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn string_context_free(ctx: *mut StringContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = Box::from_raw(ctx);
    if !ctx.strings.is_null() {
        let records = Vec::from_raw_parts(ctx.strings, ctx.count as usize, ctx.capacity as usize);
        for record in records {
            if !record.content.is_null() {
                drop(CString::from_raw(record.content));
            }
        }
    }
}
