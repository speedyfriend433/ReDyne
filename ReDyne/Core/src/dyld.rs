//! Read-only decoding of the linker's binding streams and export trie.
use crate::abi::*;
use crate::ffi::{copy_text, into_array, take_array};
use crate::macho::{command_bytes, commands, read_at, Fields};
use std::ffi::CString;
use std::ptr;

pub(crate) const MAX_ENTRIES: usize = 100_000;
pub(crate) struct Cursor<'a>(pub &'a [u8]);

impl<'a> Cursor<'a> {
    pub fn byte(&mut self) -> Option<u8> {
        let (value, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*value)
    }
    pub fn take(&mut self, size: usize) -> Option<&'a [u8]> {
        let data = self.0.get(..size)?;
        self.0 = &self.0[size..];
        Some(data)
    }
    pub fn name(&mut self) -> Option<&'a [u8]> {
        let length = self.0.iter().position(|&b| b == 0)?;
        Some(&self.take(length + 1)?[..length])
    }
    fn leb(&mut self, signed: bool) -> Option<u64> {
        let mut result = 0;
        for shift in (0..64).step_by(7) {
            let byte = self.byte()?;
            let bits = byte & 0x7f;
            if shift == 63
                && !(if signed {
                    bits == 0 || bits == 127
                } else {
                    bits <= 1
                })
            {
                return None;
            }
            result |= u64::from(bits) << shift;
            if byte & 0x80 == 0 {
                if signed && bits & 64 != 0 && shift < 57 {
                    result |= u64::MAX << (shift + 7);
                }
                return Some(result);
            }
        }
        None
    }
    pub fn uleb(&mut self) -> Option<u64> {
        self.leb(false)
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Binding<'a> {
    pub segment: u8,
    pub address: u64,
    pub ordinal: i32,
    pub kind: u32,
    pub addend: i64,
    pub name: &'a [u8],
    pub flags: u8,
}

pub(crate) fn bindings(bytes: &[u8], word: u64, lazy: bool) -> Option<Vec<Binding<'_>>> {
    let mut stream = Cursor(bytes);
    let initial = Binding {
        segment: 0,
        address: 0,
        ordinal: 0,
        kind: 1,
        addend: 0,
        name: &[],
        flags: 0,
    };
    let mut state = initial;
    let mut result = Vec::new();
    while let Some(byte) = stream.byte() {
        let imm = byte & 15;
        match byte >> 4 {
            0 if lazy => state = initial,
            0 => break,
            1 => state.ordinal = i32::from(imm),
            2 => state.ordinal = i32::try_from(stream.uleb()?).ok()?,
            3 => {
                state.ordinal = if imm == 0 {
                    0
                } else {
                    (imm | 0xf0) as i8 as i32
                }
            }
            4 => {
                state.flags = imm;
                state.name = stream.name()?;
            }
            5 => state.kind = imm.into(),
            6 => state.addend = stream.leb(true)? as i64,
            // Legacy binding records use segment-relative offsets in the app's public model.
            7 => {
                state.segment = imm;
                state.address = stream.uleb()?;
            }
            // Linkers encode backwards moves as two's-complement unsigned LEBs.
            // This value is metadata, never a file offset used for a read.
            8 => state.address = state.address.wrapping_add(stream.uleb()?),
            op @ 9..=12 => {
                let (count, skip) = match op {
                    10 => (1, stream.uleb()?),
                    11 => (1, u64::from(imm) * word),
                    12 => (stream.uleb()?, stream.uleb()?),
                    _ => (1, 0),
                };
                let step = word.wrapping_add(skip);
                for _ in 0..count.min((MAX_ENTRIES - result.len()) as u64) {
                    result.push(state);
                    state.address = state.address.wrapping_add(step);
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

pub(crate) fn exports(ctx: &MachOContext) -> Option<Vec<ExportInfo>> {
    let (off, len) = if ctx.has_exports_trie {
        (ctx.exports_trie_offset, ctx.exports_trie_size)
    } else if ctx.has_dyld_info {
        (ctx.export_off, ctx.export_size)
    } else {
        return Some(Vec::new());
    };
    if len == 0 {
        return Some(Vec::new());
    }
    let data = read_at(ctx, off, len as usize)?;
    parse_trie(&data)
}

fn parse_trie(data: &[u8]) -> Option<Vec<ExportInfo>> {
    let mut trie = ExportTrie {
        data,
        path: Vec::new(),
        name: Vec::new(),
        entries: Vec::new(),
        // Bound work independently of the output count for shared, nonterminal nodes.
        remaining: MAX_ENTRIES * 4,
    };
    trie.node(0)?;
    Some(trie.entries)
}

struct ExportTrie<'a> {
    data: &'a [u8],
    path: Vec<usize>,
    name: Vec<u8>,
    entries: Vec<ExportInfo>,
    remaining: usize,
}

impl ExportTrie<'_> {
    fn node(&mut self, offset: usize) -> Option<()> {
        // A suffix can be shared by multiple prefixes. Only ancestors indicate a cycle.
        if self.path.len() > 128 || self.path.contains(&offset) {
            return Some(());
        }
        if self.remaining == 0 || self.entries.len() == MAX_ENTRIES {
            return Some(());
        }
        self.remaining -= 1;
        let mut node = Cursor(self.data.get(offset..)?);
        let size = usize::try_from(node.uleb()?).ok()?;
        let mut terminal = Cursor(node.take(size)?);
        if size != 0 {
            let flags = terminal.uleb()?;
            let value = terminal.uleb()?;
            let mut entry = ExportInfo {
                flags,
                is_reexport: flags & 8 != 0,
                is_weak_def: flags & 4 != 0,
                is_thread_local: flags & 3 == 1,
                ..Default::default()
            };
            copy_text(&mut entry.name, &self.name);
            if entry.is_reexport {
                copy_text(
                    &mut entry.reexport_lib,
                    format!("dylib[{}]", value).as_bytes(),
                );
                copy_text(&mut entry.reexport_name, terminal.name()?);
            } else {
                entry.address = value;
            }
            self.entries.push(entry);
        }
        self.path.push(offset);
        for _ in 0..node.byte()? {
            if self.remaining == 0 || self.entries.len() == MAX_ENTRIES {
                break;
            }
            let label = node.name()?;
            let child = usize::try_from(node.uleb()?).ok()?;
            let old_len = self.name.len();
            if old_len + label.len() > 255 {
                continue;
            }
            self.name.extend_from_slice(label);
            self.node(child)?;
            self.name.truncate(old_len);
        }
        self.path.pop();
        Some(())
    }
}

#[no_mangle]
pub unsafe extern "C" fn dyld_parse_imports(ctx: *mut MachOContext) -> *mut ImportList {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    let mut imports = Vec::new();
    if ctx.has_dyld_info && ctx.bind_size > 0 {
        if let Some(data) = read_at(ctx, ctx.bind_off, ctx.bind_size as usize) {
            for b in
                bindings(&data, if ctx.header.is_64bit { 8 } else { 4 }, false).unwrap_or_default()
            {
                let mut item = ImportInfo {
                    address: b.address,
                    bind_type: b.kind as i32,
                    library_ordinal: b.ordinal,
                    is_weak: b.flags & 1 != 0,
                    addend: b.addend,
                    ..Default::default()
                };
                copy_text(&mut item.name, b.name);
                copy_text(
                    &mut item.library_name,
                    format!("dylib[{}]", b.ordinal).as_bytes(),
                );
                imports.push(item);
            }
        }
    }
    Box::into_raw(Box::new(ImportList {
        import_count: imports.len() as i32,
        imports: into_array(imports),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn dyld_parse_exports(ctx: *mut MachOContext) -> *mut ExportList {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    let entries = exports(ctx).unwrap_or_default();
    Box::into_raw(Box::new(ExportList {
        export_count: entries.len() as i32,
        exports: into_array(entries),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn dyld_parse_libraries(ctx: *mut MachOContext) -> *mut LibraryList {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    let (mut names, mut times, mut versions, mut compat) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for cmd in commands(ctx) {
        if !matches!(cmd.cmd, 0xc | 0x80000018 | 0x8000001f | 0x80000023 | 0x20) {
            continue;
        }
        let data = command_bytes(cmd);

        let fields = Fields(data, ctx.header.is_swapped);
        let (Some(offset), Some(timestamp), Some(version), Some(compatible)) = (
            fields.u32(8),
            fields.u32(12),
            fields.u32(16),
            fields.u32(20),
        ) else {
            continue;
        };
        let name_offset = offset as usize;
        let Some(name) = data.get(name_offset..).and_then(|s| Cursor(s).name()) else {
            continue;
        };
        if name_offset < 24 {
            continue;
        }
        names.push(CString::new(name).unwrap().into_raw());
        times.push(timestamp);
        versions.push(version);
        compat.push(compatible);
        if names.len() == 500 {
            break;
        }
    }
    Box::into_raw(Box::new(LibraryList {
        library_count: names.len() as i32,
        library_names: into_array(names),
        timestamps: into_array(times),
        current_versions: into_array(versions),
        compatibility_versions: into_array(compat),
    }))
}

#[no_mangle]
pub unsafe extern "C" fn dyld_free_imports(list: *mut ImportList) {
    if list.is_null() {
        return;
    }
    let list = Box::from_raw(list);
    drop(take_array(list.imports, list.import_count as usize));
}
#[no_mangle]
pub unsafe extern "C" fn dyld_free_exports(list: *mut ExportList) {
    if list.is_null() {
        return;
    }
    let list = Box::from_raw(list);
    drop(take_array(list.exports, list.export_count as usize));
}
#[no_mangle]
pub unsafe extern "C" fn dyld_free_libraries(list: *mut LibraryList) {
    if list.is_null() {
        return;
    }
    let list = Box::from_raw(list);
    let n = list.library_count as usize;
    for &name in take_array(list.library_names, n).iter() {
        drop(CString::from_raw(name));
    }
    drop(take_array(list.timestamps, n));
    drop(take_array(list.current_versions, n));
    drop(take_array(list.compatibility_versions, n));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backward_offset_after_bind() {
        let mut bytes = vec![0x11, 0x40, b'A', 0, 0x71, 0x20, 0x90, 0x80];
        // Dyld adds this ULEB (-24 mod 2^64) to the current segment offset.
        bytes.extend_from_slice(&[
            0xe8, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x01, 0x90, 0,
        ]);
        let entries = bindings(&bytes, 8, false).unwrap();
        assert_eq!(
            entries.iter().map(|e| e.address).collect::<Vec<_>>(),
            [32, 16]
        );
        assert_eq!(entries[1].name, b"A");
    }

    #[test]
    fn shared_terminal_keeps_both_export_names() {
        // A and B share the same terminal with an ordinary export at address 12.
        let table = [0, 2, b'A', 0, 8, b'B', 0, 8, 2, 0, 12, 0];
        let entries = parse_trie(&table).unwrap();
        assert_eq!(entries.len(), 2);
        assert_eq!((entries[0].name[0], entries[1].name[0]), (65, 66));
        assert!(entries.iter().all(|e| e.address == 12));
    }
}
