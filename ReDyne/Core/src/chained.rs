//! Read-only decoding of LC_DYLD_CHAINED_FIXUPS. Segment page contents live
//! outside the link-edit blob, at the segment's absolute file offset.
use crate::abi::*;
use crate::ffi::{copy_text, into_array, take_array, view};
use crate::macho::{read_at, Fields};
use std::ffi::{c_char, CStr};
use std::ptr;

const MAX_ENTRIES: usize = 500_000;
const PTR_64: u16 = 2;
const PTR_64_OFFSET: u16 = 6;
const ARM64E: u16 = 1;
const ARM64E_USERLAND: u16 = 9;
const ARM64E_USERLAND24: u16 = 12;
type ParseResult<T> = Result<T, &'static str>;

#[no_mangle]
pub extern "C" fn chained_pointer_format_string(format: u16) -> *const c_char {
    let names: [&CStr; 13] = [
        c"UNKNOWN",
        c"ARM64E",
        c"PTR_64",
        c"PTR_32",
        c"PTR_32_CACHE",
        c"PTR_32_FIRMWARE",
        c"PTR_64_OFFSET",
        c"ARM64E_KERNEL",
        c"PTR_64_KERNEL_CACHE",
        c"ARM64E_USERLAND",
        c"ARM64E_FIRMWARE",
        c"X86_64_KERNEL_CACHE",
        c"ARM64E_USERLAND24",
    ];
    names.get(format as usize).unwrap_or(&names[0]).as_ptr()
}
#[no_mangle]
pub extern "C" fn chained_import_format_string(format: u32) -> *const c_char {
    match format {
        1 => c"DYLD_CHAINED_IMPORT",
        2 => c"DYLD_CHAINED_IMPORT_ADDEND",
        3 => c"DYLD_CHAINED_IMPORT_ADDEND64",
        _ => c"UNKNOWN",
    }
    .as_ptr()
}

#[derive(Default)]
struct Parser {
    result: ChainedFixupsResult,
    imports: Vec<ChainedImportInfo>,
    entries: Vec<ChainedFixupEntry>,
}
impl Parser {
    fn warn(&mut self, msg: &str) {
        if let Some(w) = self
            .result
            .warnings
            .get_mut(self.result.warning_count as usize)
        {
            copy_text(w, msg.as_bytes());
            self.result.warning_count += 1;
        }
    }
    fn parse_imports(
        &mut self,
        blob: Fields<'_>,
        start: usize,
        symbols: usize,
        count: usize,
    ) -> ParseResult<()> {
        if count == 0 {
            return Ok(());
        }
        if symbols >= blob.0.len() || start >= blob.0.len() {
            return Err("Imports or symbols offset out of bounds");
        }
        let stride = match self.result.imports_format {
            1 => 4,
            2 => 8,
            3 => 16,
            _ => return Err("Unknown chained import format"),
        };
        if count > MAX_ENTRIES {
            return Err("Import count exceeds maximum");
        }
        if count > (blob.0.len() - start) / stride {
            return Err("Import entry read out of bounds");
        }
        self.imports
            .try_reserve_exact(count)
            .map_err(|_| "Failed to allocate imports array")?;
        let names = self.result.symbols_format == 0;
        if !names {
            self.warn("Unsupported chained symbol string format");
        }
        for i in 0..count {
            let p = start + i * stride;
            let (ordinal, weak, name, addend) = if stride == 16 {
                let raw = blob.u64(p).ok_or("Import64 entry read out of bounds")?;
                (
                    raw as u16 as i16 as i32,
                    (raw >> 16) & 1 != 0,
                    (raw >> 32) as usize,
                    blob.u64(p + 8)
                        .ok_or("Import64 addend read out of bounds")?,
                )
            } else {
                let raw = blob.u32(p).ok_or("Import entry read out of bounds")?;
                let addend = if stride == 8 {
                    blob.u32(p + 4).ok_or("Import addend read out of bounds")? as i32 as i64 as u64
                } else {
                    0
                };
                (
                    raw as u8 as i8 as i32,
                    (raw >> 8) & 1 != 0,
                    (raw >> 9) as usize,
                    addend,
                )
            };
            let mut imp = ChainedImportInfo {
                lib_ordinal: ordinal,
                is_weak: weak,
                addend,
                ..Default::default()
            };
            if names {
                if let Some(rest) = symbols.checked_add(name).and_then(|n| blob.0.get(n..)) {
                    let prefix = &rest[..rest.len().min(255)];
                    let len = prefix.iter().position(|&b| b == 0).unwrap_or(prefix.len());
                    copy_text(&mut imp.name, &prefix[..len]);
                } else {
                    self.warn("Import symbol name offset out of bounds");
                }
            }
            self.imports.push(imp);
        }
        Ok(())
    }
    fn walk_page(&mut self, data: &[u8], address: u64, start: u16, format: u16) -> ParseResult<()> {
        let ptr64 = matches!(format, PTR_64 | PTR_64_OFFSET);
        let mut off = start as usize;
        loop {
            if self.entries.len() >= MAX_ENTRIES {
                return Err("Fixup limit reached or allocation failure");
            }
            let raw = Fields(data, false).u64(off).ok_or(if ptr64 {
                "Chain walk read out of bounds (ptr64)"
            } else {
                "Chain walk read out of bounds (arm64e)"
            })?;
            let mut entry = ChainedFixupEntry {
                address: address
                    .checked_add(off as u64)
                    .ok_or("Chain address out of bounds")?,
                is_bind: if ptr64 {
                    raw >> 63 != 0
                } else {
                    raw & (1 << 62) != 0
                },
                ..Default::default()
            };
            let auth = !ptr64 && (raw >> 63) != 0;
            if entry.is_bind {
                let ordinal_mask = if ptr64 || format == ARM64E_USERLAND24 {
                    0x00ff_ffff
                } else {
                    0xffff
                };
                entry.bind_ordinal = (raw & ordinal_mask) as u32;
                entry.addend = if ptr64 {
                    ((raw >> 24) & 255) as i64
                } else if auth {
                    0
                } else {
                    (((raw >> 32) & 0x7ffff) as i64) << 45 >> 45
                };
                if let Some(imp) = self.imports.get(entry.bind_ordinal as usize) {
                    entry.symbol_name = imp.name;
                    entry.lib_ordinal = imp.lib_ordinal;
                    entry.is_weak = imp.is_weak;
                    entry.addend = entry.addend.wrapping_add(imp.addend as i64);
                }
                self.result.bind_count += 1;
            } else {
                // Authenticated ARM64e rebases carry a 32-bit runtime offset.
                // Otherwise the high byte is encoded after the target field.
                entry.rebase_target = if auth {
                    raw & 0xffff_ffff
                } else {
                    let width = if ptr64 { 36 } else { 43 };
                    (raw & ((1 << width) - 1)) | (((raw >> width) & 255) << 56)
                };
                self.result.rebase_count += 1;
            }
            self.entries.push(entry);
            let delta = if ptr64 {
                ((raw >> 51) & 0xfff) * 4
            } else {
                ((raw >> 51) & 0x7ff) * 8
            };
            if delta == 0 {
                return Ok(());
            }
            off += delta as usize;
            if off >= data.len() {
                return Err(if ptr64 {
                    "Chain walked past page boundary (ptr64)"
                } else {
                    "Chain walked past page boundary (arm64e)"
                });
            }
        }
    }
    fn read_segment(
        &mut self,
        ctx: &MachOContext,
        seg: &SegmentInfo,
        data: &[u8],
    ) -> ParseResult<()> {
        let data = Fields(data, false);
        let size = data.u32(0).ok_or("Segment starts offset out of bounds")? as usize;
        let data = Fields(
            data.0
                .get(..size)
                .ok_or("Segment starts offset out of bounds")?,
            false,
        );
        let page_size = data.u16(4).ok_or("Page start read out of bounds")? as u64;
        let format = data.u16(6).ok_or("Page start read out of bounds")?;
        let count = data.u16(20).ok_or("Page start read out of bounds")? as usize;
        if count == 0 || page_size == 0 {
            return Ok(());
        }
        if self.result.pointer_format == 0 {
            self.result.pointer_format = format;
        }
        if !matches!(
            format,
            ARM64E | PTR_64 | PTR_64_OFFSET | ARM64E_USERLAND | ARM64E_USERLAND24
        ) {
            return Err("Unsupported chained pointer format for walking");
        }
        for i in 0..count {
            let start = data
                .u16(22 + i * 2)
                .ok_or("Page start read out of bounds")?;
            if start == 0xffff {
                continue;
            }
            if start & 0x8000 != 0 {
                self.warn("Multi-start page encountered (unsupported)");
                continue;
            }
            let delta = i as u64 * page_size;
            let Some(len) = seg
                .filesize
                .checked_sub(delta)
                .map(|n| n.min(page_size))
                .filter(|&n| n > 0)
            else {
                self.warn("Page start read out of bounds");
                continue;
            };
            let Some(page) = seg
                .fileoff
                .checked_add(delta)
                .and_then(|off| read_at(ctx, off, len as usize))
            else {
                self.warn("Failed to read file data for chain walking");
                continue;
            };
            let address = seg
                .vmaddr
                .checked_add(delta)
                .ok_or("Chain address out of bounds")?;
            if let Err(msg) = self.walk_page(&page, address, start, format) {
                if self.entries.len() >= MAX_ENTRIES {
                    return Err(msg);
                }
                self.warn(msg);
            }
        }
        Ok(())
    }
    fn parse(&mut self, ctx: &MachOContext, bytes: &[u8]) -> ParseResult<()> {
        if bytes.len() < 28 {
            return Err("Fixups header read failed");
        }
        let blob = Fields(bytes, false);
        self.result.fixups_version = blob.u32(0).unwrap();
        let starts = blob.u32(4).unwrap() as usize;
        let imports = blob.u32(8).unwrap() as usize;
        let symbols = blob.u32(12).unwrap() as usize;
        let count = blob.u32(16).unwrap() as usize;
        self.result.imports_format = blob.u32(20).unwrap();
        self.result.symbols_format = blob.u32(24).unwrap();
        if self.result.fixups_version != 0 {
            return Err("Unsupported chained fixups version (expected 0)");
        }
        self.parse_imports(blob, imports, symbols, count)?;
        if starts == 0 || starts >= bytes.len() {
            return Err("Invalid starts_offset");
        }
        self.result.segment_count = blob
            .u32(starts)
            .ok_or("Cannot read seg_count from starts_in_image")?;
        if self.result.segment_count > 256 {
            return Err("Segment count exceeds maximum");
        }
        let segs = unsafe { view(ctx.segments, ctx.segment_count as usize) };
        for idx in 0..self.result.segment_count as usize {
            let off = blob
                .u32(starts + 4 + idx * 4)
                .ok_or("Segment offset array read out of bounds")? as usize;
            if off == 0 {
                continue;
            }
            let Some(bytes) = starts.checked_add(off).and_then(|p| bytes.get(p..)) else {
                self.warn("Segment starts offset out of bounds");
                continue;
            };
            // starts_in_image offsets are indexed in Mach-O load-command order.
            let Some(seg) = segs.get(idx) else {
                self.warn("Could not resolve segment for chain walking");
                continue;
            };
            if let Err(msg) = self.read_segment(ctx, seg, bytes) {
                if self.entries.len() >= MAX_ENTRIES {
                    return Err(msg);
                }
                self.warn(msg);
            }
        }
        Ok(())
    }
    fn finish(mut self) -> *mut ChainedFixupsResult {
        self.result.import_count = self.imports.len() as u32;
        self.result.imports = into_array(self.imports);
        self.result.fixup_count = self.entries.len() as u32;
        self.result.fixup_capacity = self.result.fixup_count;
        self.result.fixups = into_array(self.entries);
        Box::into_raw(Box::new(self.result))
    }
}

#[no_mangle]
pub unsafe extern "C" fn chained_fixups_parse(
    ctx: *const MachOContext,
) -> *mut ChainedFixupsResult {
    let Some(ctx) = ctx.as_ref() else {
        return ptr::null_mut();
    };
    if !ctx.has_chained_fixups || ctx.chained_fixups_size == 0 || ctx.chained_fixups_offset == 0 {
        return ptr::null_mut();
    }
    let Some(data) = read_at(
        ctx,
        ctx.chained_fixups_offset,
        ctx.chained_fixups_size as usize,
    ) else {
        return ptr::null_mut();
    };
    let mut parser = Parser::default();
    if let Err(msg) = parser.parse(ctx, &data) {
        parser.warn(msg);
    }
    parser.finish()
}
#[no_mangle]
pub unsafe extern "C" fn chained_fixups_free(result: *mut ChainedFixupsResult) {
    if result.is_null() {
        return;
    }
    let r = Box::from_raw(result);
    drop(take_array(r.fixups, r.fixup_count as usize));
    drop(take_array(r.imports, r.import_count as usize));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resolves_import_and_stops_at_page_boundary() {
        let mut parser = Parser::default();
        parser.result.imports_format = 2;
        let mut blob = [0u8; 20];
        blob[..4].copy_from_slice(&0x1ffu32.to_le_bytes()); // special library -1, weak import
        blob[4..8].copy_from_slice(&(-3i32).to_le_bytes());
        blob[8..13].copy_from_slice(b"_name");
        parser.parse_imports(Fields(&blob, false), 0, 8, 1).unwrap();
        let mut page = [0u8; 16];
        page[..8].copy_from_slice(&((1u64 << 63) | (2 << 51) | (4 << 24)).to_le_bytes());
        page[8..].copy_from_slice(&((2u64 << 51) | 0x1234).to_le_bytes());
        assert!(parser.walk_page(&page, 0x1000, 0, PTR_64).is_err());
        assert_eq!(parser.entries.len(), 2);
        let bind = &parser.entries[0];
        assert!(bind.is_bind && bind.is_weak);
        assert_eq!(bind.lib_ordinal, -1);
        assert_eq!(bind.addend, 1);
        assert_eq!(
            unsafe { CStr::from_ptr(bind.symbol_name.as_ptr()) },
            c"_name"
        );
        assert_eq!(parser.entries[1].rebase_target, 0x1234);
        assert_eq!(parser.entries[1].address, 0x1008);
        let auth = ((1u64 << 63) | (1 << 62) | (0xff << 32)).to_le_bytes();
        parser
            .walk_page(&auth, 0x2000, 0, ARM64E_USERLAND24)
            .unwrap();
        assert_eq!(parser.entries[2].addend, -3); // authentication bits are not a pointer addend
    }
}
