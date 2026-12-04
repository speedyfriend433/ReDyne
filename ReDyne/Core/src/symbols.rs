//! Parse nlist entries and keep each name borrowed from one terminated string table.
use crate::abi::*;
use crate::ffi::{into_array, take_array, view};
use crate::macho::{find_command, read_at, Fields};
use std::ffi::{c_char, CStr};
use std::{ptr, slice};

#[no_mangle]
pub extern "C" fn symbol_type_string(kind: SymbolType) -> *const c_char {
    match kind {
        SYMBOL_TYPE_UNDEFINED => c"Undefined",
        SYMBOL_TYPE_ABSOLUTE => c"Absolute",
        SYMBOL_TYPE_SECTION => c"Section",
        SYMBOL_TYPE_PREBOUND => c"Prebound",
        SYMBOL_TYPE_INDIRECT => c"Indirect",
        _ => c"Unknown",
    }
    .as_ptr()
}
#[no_mangle]
pub extern "C" fn symbol_scope_string(scope: SymbolScope) -> *const c_char {
    match scope {
        SYMBOL_SCOPE_LOCAL => c"Local",
        SYMBOL_SCOPE_GLOBAL => c"Global",
        SYMBOL_SCOPE_WEAK => c"Weak",
        SYMBOL_SCOPE_EXTERNAL => c"External",
        _ => c"Unknown",
    }
    .as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_create(macho: *mut MachOContext) -> *mut SymbolTableContext {
    let Some(file) = macho.as_ref() else {
        return ptr::null_mut();
    };
    let count = file.nsyms.min(500_000);
    if count == 0 {
        return ptr::null_mut();
    }
    let stride = if file.header.is_64bit { 16 } else { 12 };
    if !file
        .symtab_offset
        .checked_add(u64::from(count) * stride)
        .is_some_and(|end| end <= file.file_size as u64)
    {
        return ptr::null_mut();
    }
    Box::into_raw(Box::new(SymbolTableContext {
        macho_ctx: macho,
        symbols: into_array(vec![SymbolInfo::default(); count as usize]),
        symbol_count: count,
        ..Default::default()
    }))
}

unsafe fn symbols_mut(ctx: &mut SymbolTableContext) -> &mut [SymbolInfo] {
    if ctx.symbols.is_null() {
        &mut []
    } else {
        slice::from_raw_parts_mut(ctx.symbols, ctx.symbol_count as usize)
    }
}

#[no_mangle]
pub unsafe extern "C" fn symbol_table_free(ctx: *mut SymbolTableContext) {
    if ctx.is_null() {
        return;
    }
    let ctx = Box::from_raw(ctx);
    drop(take_array(ctx.symbols, ctx.symbol_count as usize));
    drop(take_array(
        ctx.string_table,
        ctx.string_table_size as usize + 1,
    ));
    drop(take_array(ctx.defined_indices, ctx.defined_count as usize));
    drop(take_array(
        ctx.undefined_indices,
        ctx.undefined_count as usize,
    ));
    drop(take_array(
        ctx.external_indices,
        ctx.external_count as usize,
    ));
    drop(take_array(
        ctx.function_indices,
        ctx.function_count as usize,
    ));
}

#[no_mangle]
pub unsafe extern "C" fn symbol_table_load_strings(ctx: *mut SymbolTableContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    if !ctx.string_table.is_null() {
        return true;
    }
    let Some(file) = ctx.macho_ctx.as_ref() else {
        return false;
    };
    if file.strsize == 0 {
        return false;
    }
    let Some(mut bytes) = read_at(file, file.stroff, file.strsize as usize) else {
        return false;
    };
    bytes.push(0);
    ctx.string_table_size = file.strsize;
    ctx.string_table = into_array(bytes).cast();
    true
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_get_string(
    ctx: *mut SymbolTableContext,
    index: u32,
) -> *const c_char {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null();
    };
    if ctx.string_table.is_null() || index >= ctx.string_table_size {
        ptr::null()
    } else {
        ctx.string_table.add(index as usize)
    }
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_parse(raw: *mut SymbolTableContext) -> bool {
    if !symbol_table_load_strings(raw) {
        return false;
    }
    let ctx = &mut *raw;
    let Some(file) = ctx.macho_ctx.as_ref() else {
        return false;
    };
    let wide = file.header.is_64bit;
    let swapped = file.header.is_swapped;
    let cpu = file.header.cputype;
    let stride = if wide { 16 } else { 12 };
    let Some(bytes) = read_at(file, file.symtab_offset, ctx.symbol_count as usize * stride) else {
        return false;
    };
    let table = ctx.string_table;
    let length = ctx.string_table_size;
    for (sym, row) in symbols_mut(ctx).iter_mut().zip(bytes.chunks_exact(stride)) {
        let f = Fields(row, swapped);
        let index = f.u32(0).unwrap();
        let name = if index < length {
            table.add(index as usize)
        } else {
            c"".as_ptr().cast_mut()
        };
        let bits = row[4];
        let desc = f.u16(6).unwrap();
        let is_external = bits & 1 != 0;
        let is_weak = desc & 0xc0 != 0;
        *sym = SymbolInfo {
            name,
            address: f.word(8, wide).unwrap(),
            size: 0,
            section: row[5],
            desc,
            n_type: bits,
            r#type: match bits & 0x0e {
                2 => SYMBOL_TYPE_ABSOLUTE,
                14 => SYMBOL_TYPE_SECTION,
                12 => SYMBOL_TYPE_PREBOUND,
                10 => SYMBOL_TYPE_INDIRECT,
                _ => SYMBOL_TYPE_UNDEFINED,
            },
            scope: if is_weak {
                SYMBOL_SCOPE_WEAK
            } else if is_external {
                SYMBOL_SCOPE_EXTERNAL
            } else if wide && bits & 0x10 != 0 {
                SYMBOL_SCOPE_GLOBAL
            } else {
                SYMBOL_SCOPE_LOCAL
            },
            is_external,
            is_weak,
            is_debug: bits & 0xe0 != 0,
            is_defined: bits & 0xe != 0,
            is_thumb: cpu == 12 && desc & 8 != 0,
        };
    }
    refresh_indices(ctx);
    true
}

unsafe fn replace_indices(ptr: &mut *mut u32, len: &mut u32, new: Vec<u32>) {
    drop(take_array(*ptr, *len as usize));
    *len = new.len() as u32;
    *ptr = into_array(new);
}
unsafe fn refresh_indices(ctx: &mut SymbolTableContext) {
    if ctx.defined_count + ctx.undefined_count > 0 {
        symbol_table_categorize(ctx);
    }
    if ctx.function_count > 0 {
        symbol_table_extract_functions(ctx);
    }
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_categorize(ctx: *mut SymbolTableContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    if ctx.symbols.is_null() {
        return false;
    }
    let (mut defined, mut undefined, mut external) = (Vec::new(), Vec::new(), Vec::new());
    for (i, s) in view(ctx.symbols, ctx.symbol_count as usize)
        .iter()
        .enumerate()
    {
        if s.is_defined {
            defined.push(i as u32);
        } else {
            undefined.push(i as u32);
        }
        if s.is_external {
            external.push(i as u32);
        }
    }
    replace_indices(&mut ctx.defined_indices, &mut ctx.defined_count, defined);
    replace_indices(
        &mut ctx.undefined_indices,
        &mut ctx.undefined_count,
        undefined,
    );
    replace_indices(&mut ctx.external_indices, &mut ctx.external_count, external);
    true
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_extract_functions(ctx: *mut SymbolTableContext) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    let indices = view(ctx.symbols, ctx.symbol_count as usize)
        .iter()
        .enumerate()
        .filter(|(_, s)| s.r#type == SYMBOL_TYPE_SECTION && s.address > 0 && !s.is_debug)
        .map(|(i, _)| i as u32)
        .collect();
    replace_indices(&mut ctx.function_indices, &mut ctx.function_count, indices);
    ctx.function_count
}
unsafe fn name(s: &SymbolInfo) -> &[u8] {
    if s.name.is_null() {
        b""
    } else {
        CStr::from_ptr(s.name).to_bytes()
    }
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_find_by_name(
    ctx: *mut SymbolTableContext,
    query: *const c_char,
) -> i32 {
    let Some(ctx) = ctx.as_ref() else {
        return -1;
    };
    if query.is_null() {
        return -1;
    }
    let needle = CStr::from_ptr(query).to_bytes();
    view(ctx.symbols, ctx.symbol_count as usize)
        .iter()
        .position(|s| !s.name.is_null() && name(s) == needle)
        .map_or(-1, |i| i as i32)
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_find_by_name_sorted(
    ctx: *mut SymbolTableContext,
    query: *const c_char,
) -> i32 {
    let Some(ctx) = ctx.as_ref() else {
        return -1;
    };
    if query.is_null() {
        return -1;
    }
    let needle = CStr::from_ptr(query).to_bytes();
    view(ctx.symbols, ctx.symbol_count as usize)
        .binary_search_by(|s| name(s).cmp(needle))
        .map_or(-1, |i| i as i32)
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_find_by_address(
    ctx: *mut SymbolTableContext,
    address: u64,
) -> i32 {
    let Some(ctx) = ctx.as_ref() else {
        return -1;
    };
    view(ctx.symbols, ctx.symbol_count as usize)
        .iter()
        .enumerate()
        .filter_map(|(i, s)| Some((address.checked_sub(s.address)?, i)))
        .min()
        .map_or(-1, |(_, i)| i as i32)
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_sort_by_address(ctx: *mut SymbolTableContext) {
    if let Some(ctx) = ctx.as_mut() {
        symbols_mut(ctx).sort_unstable_by_key(|s| s.address);
        refresh_indices(ctx);
    }
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_sort_by_name(ctx: *mut SymbolTableContext) {
    if let Some(ctx) = ctx.as_mut() {
        symbols_mut(ctx).sort_unstable_by(|a, b| name(a).cmp(name(b)));
        refresh_indices(ctx);
    }
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_parse_dyld_info(ctx: *mut SymbolTableContext) -> bool {
    ctx.as_ref().is_some_and(|c| !c.macho_ctx.is_null())
}
#[no_mangle]
pub unsafe extern "C" fn symbol_table_parse_dysymtab(ctx: *mut SymbolTableContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    let Some(file) = ctx.macho_ctx.as_ref() else {
        return false;
    };
    let Some(bytes) = find_command(file, 0xb) else {
        return false;
    };
    let f = Fields(&bytes, file.header.is_swapped);
    let range = |at| {
        let start = f.u32(at)? as usize;
        let end = start.checked_add(f.u32(at + 4)? as usize)?;
        if end > ctx.symbol_count as usize {
            None
        } else {
            Some(start..end)
        }
    };
    let (Some(local), Some(global), Some(undefined)) = (range(8), range(16), range(24)) else {
        return false;
    };
    if ctx.symbols.is_null() {
        return false;
    }
    let symbols = symbols_mut(ctx);
    for s in &mut symbols[local] {
        s.scope = SYMBOL_SCOPE_LOCAL;
    }
    for s in &mut symbols[global] {
        s.scope = SYMBOL_SCOPE_GLOBAL;
        s.is_external = true;
    }
    for s in &mut symbols[undefined] {
        s.is_external = true;
        s.is_defined = false;
    }
    refresh_indices(ctx);
    true
}
