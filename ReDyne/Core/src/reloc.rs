use crate::abi::*;
use crate::dyld::{bindings, exports, Cursor, MAX_ENTRIES};
use crate::ffi::{into_array, take_array, view};
use crate::macho::read_at;
use std::ffi::{c_char, CStr, CString};
use std::ptr;

#[no_mangle]
pub extern "C" fn reloc_create(macho_ctx: *mut MachOContext) -> *mut RelocationContext {
    if macho_ctx.is_null() {
        return ptr::null_mut();
    }
    Box::into_raw(Box::new(RelocationContext {
        macho_ctx,
        ..Default::default()
    }))
}

fn rebases(bytes: &[u8], word: u64) -> Option<Vec<RebaseEntry>> {
    let mut data = Cursor(bytes);
    let mut address = 0u64;
    let mut kind = REDYNE_REBASE_TYPE_POINTER;
    let mut result = Vec::new();
    while let Some(byte) = data.byte() {
        let imm = byte & 15;
        match byte >> 4 {
            0 => break,
            1 => kind = imm.into(),
            2 => address = data.uleb()?,
            3 => address = address.wrapping_add(data.uleb()?),
            4 => address = address.wrapping_add(u64::from(imm) * word),
            op @ 5..=8 => {
                let (count, skip) = match op {
                    5 => (u64::from(imm), 0),
                    6 => (data.uleb()?, 0),
                    7 => (1, data.uleb()?),
                    _ => (data.uleb()?, data.uleb()?),
                };
                let step = word.wrapping_add(skip);
                for _ in 0..count.min((MAX_ENTRIES - result.len()) as u64) {
                    result.push(RebaseEntry {
                        address,
                        r#type: kind,
                    });
                    address = address.wrapping_add(step);
                }
                if result.len() == MAX_ENTRIES {
                    break;
                }
            }
            _ => return None,
        }
    }
    Some(result)
}

#[no_mangle]
pub unsafe extern "C" fn reloc_parse_rebase(ctx: *mut RelocationContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    let Some(macho) = ctx.macho_ctx.as_ref().filter(|m| m.has_dyld_info) else {
        return false;
    };
    let Some(bytes) = read_at(macho, macho.rebase_off, macho.rebase_size as usize) else {
        return false;
    };
    let Some(result) = rebases(&bytes, if macho.header.is_64bit { 8 } else { 4 }) else {
        return false;
    };
    drop(take_array(ctx.rebases, ctx.rebase_count as usize));
    ctx.rebase_count = result.len() as u32;
    ctx.rebases = into_array(result);
    true
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    Lazy,
    Weak,
}

unsafe fn free_binds(p: *mut BindEntry, count: u32) {
    for entry in take_array(p, count as usize).iter() {
        drop(CString::from_raw(entry.symbol_name));
    }
}

unsafe fn parse_bind(ctx: *mut RelocationContext, mode: Mode) -> Option<()> {
    let ctx = ctx.as_mut()?;
    let macho = ctx.macho_ctx.as_ref().filter(|m| m.has_dyld_info)?;
    let (off, size, table, count) = match mode {
        Mode::Normal => (
            macho.bind_off,
            macho.bind_size,
            &mut ctx.binds,
            &mut ctx.bind_count,
        ),
        Mode::Lazy => (
            macho.lazy_bind_off,
            macho.lazy_bind_size,
            &mut ctx.lazy_binds,
            &mut ctx.lazy_bind_count,
        ),
        Mode::Weak => (
            macho.weak_bind_off,
            macho.weak_bind_size,
            &mut ctx.weak_binds,
            &mut ctx.weak_bind_count,
        ),
    };
    let bytes = read_at(macho, off, size as usize)?;
    let bindings = bindings(
        &bytes,
        if macho.header.is_64bit { 8 } else { 4 },
        mode == Mode::Lazy,
    )?;
    // One symbol opcode may feed thousands of bind operations. Limit expanded storage.
    let name_bytes = bindings
        .iter()
        .try_fold(0usize, |total, b| total.checked_add(b.name.len() + 1))?;
    if name_bytes > 64 * 1024 * 1024 {
        return None;
    }
    let entries = bindings
        .into_iter()
        .map(|b| BindEntry {
            r#type: b.kind,
            address: b.address,
            library_ordinal: b.ordinal,
            addend: b.addend,
            symbol_name: CString::new(b.name).unwrap().into_raw(),
            symbol_flags: b.flags,
            is_weak: mode == Mode::Weak || b.flags & 1 != 0,
            is_lazy: mode == Mode::Lazy,
        })
        .collect::<Vec<_>>();
    free_binds(*table, *count);
    *count = entries.len() as u32;
    *table = into_array(entries);
    Some(())
}

#[no_mangle]
pub unsafe extern "C" fn reloc_parse_bind(ctx: *mut RelocationContext) -> bool {
    parse_bind(ctx, Mode::Normal).is_some()
}
#[no_mangle]
pub unsafe extern "C" fn reloc_parse_lazy_bind(ctx: *mut RelocationContext) -> bool {
    parse_bind(ctx, Mode::Lazy).is_some()
}
#[no_mangle]
pub unsafe extern "C" fn reloc_parse_weak_bind(ctx: *mut RelocationContext) -> bool {
    parse_bind(ctx, Mode::Weak).is_some()
}
unsafe fn free_exports(entries: *mut ExportEntry, count: u32) {
    for e in take_array(entries, count as usize).iter() {
        drop(CString::from_raw(e.symbol_name));
    }
}
#[no_mangle]
pub unsafe extern "C" fn reloc_parse_exports(ctx: *mut RelocationContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    let Some(macho) = ctx
        .macho_ctx
        .as_ref()
        .filter(|m| m.has_exports_trie || m.has_dyld_info)
    else {
        return false;
    };
    let Some(exports) = exports(macho) else {
        return false;
    };
    let entries = exports
        .into_iter()
        .filter(|e| e.address != 0 && e.name[0] != 0)
        .map(|e| ExportEntry {
            address: e.address,
            flags: e.flags,
            symbol_name: CStr::from_ptr(e.name.as_ptr()).to_owned().into_raw(),
        })
        .collect::<Vec<_>>();
    free_exports(ctx.exports, ctx.export_count);
    ctx.export_count = entries.len() as u32;
    ctx.exports = into_array(entries);
    true
}
#[no_mangle]
pub unsafe extern "C" fn reloc_apply_slide(ctx: *mut RelocationContext, address: u64) -> u64 {
    address.wrapping_add(ctx.as_ref().map_or(0, |c| c.slide as u64))
}
#[no_mangle]
pub unsafe extern "C" fn reloc_find_bind(
    ctx: *mut RelocationContext,
    address: u64,
) -> *mut BindEntry {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    view(ctx.binds, ctx.bind_count as usize)
        .iter()
        .position(|b| b.address == address)
        .map_or(ptr::null_mut(), |i| ctx.binds.add(i))
}
#[no_mangle]
pub unsafe extern "C" fn reloc_find_export(
    ctx: *mut RelocationContext,
    name: *const c_char,
) -> *mut ExportEntry {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    if name.is_null() {
        return ptr::null_mut();
    }
    let name = CStr::from_ptr(name);
    view(ctx.exports, ctx.export_count as usize)
        .iter()
        .position(|e| CStr::from_ptr(e.symbol_name) == name)
        .map_or(ptr::null_mut(), |i| ctx.exports.add(i))
}
#[no_mangle]
pub unsafe extern "C" fn reloc_free(ctx: *mut RelocationContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = Box::from_raw(ctx);
    drop(take_array(ctx.rebases, ctx.rebase_count as usize));
    free_binds(ctx.binds, ctx.bind_count);
    free_binds(ctx.lazy_binds, ctx.lazy_bind_count);
    free_binds(ctx.weak_binds, ctx.weak_bind_count);
    free_exports(ctx.exports, ctx.export_count);
}
