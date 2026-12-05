//! Mach-O file inspection behind the public C ABI.
use crate::abi::*;
use crate::ffi::{copy_text, into_array, take_array, view};
use std::ffi::{c_char, c_long, c_void, CStr, CString};
use std::{ptr, slice};

#[no_mangle]
pub extern "C" fn macho_magic_string(magic: u32) -> *const c_char {
    match magic {
        0xfeedfacf => c"MH_MAGIC_64 (64-bit Mach-O)".as_ptr(),
        0xfeedface => c"MH_MAGIC (32-bit Mach-O)".as_ptr(),
        0xcffaedfe => c"MH_CIGAM_64 (64-bit Mach-O, swapped)".as_ptr(),
        0xcefaedfe => c"MH_CIGAM (32-bit Mach-O, swapped)".as_ptr(),
        0xcafebabe => c"FAT_MAGIC (Universal Binary)".as_ptr(),
        0xbebafeca => c"FAT_CIGAM (Universal Binary, swapped)".as_ptr(),
        0xcafebabf => c"FAT_MAGIC_64 (64-bit Universal Binary)".as_ptr(),
        0xbfbafeca => c"FAT_CIGAM_64 (64-bit Universal Binary, swapped)".as_ptr(),
        0x696c7062 => c"Binary Property List (bplist container)".as_ptr(),
        _ => c"Unknown/Invalid".as_ptr(),
    }
}

#[no_mangle]
pub extern "C" fn macho_load_command_name(cmd: u32) -> *const c_char {
    match cmd {
        0x1 => c"LC_SEGMENT".as_ptr(),
        0x2 => c"LC_SYMTAB".as_ptr(),
        0x3 => c"LC_SYMSEG".as_ptr(),
        0x4 => c"LC_THREAD".as_ptr(),
        0x5 => c"LC_UNIXTHREAD".as_ptr(),
        0x6 => c"LC_LOADFVMLIB".as_ptr(),
        0x7 => c"LC_IDFVMLIB".as_ptr(),
        0x8 => c"LC_IDENT".as_ptr(),
        0x9 => c"LC_FVMFILE".as_ptr(),
        0xa => c"LC_PREPAGE".as_ptr(),
        0xb => c"LC_DYSYMTAB".as_ptr(),
        0xc => c"LC_LOAD_DYLIB".as_ptr(),
        0xd => c"LC_ID_DYLIB".as_ptr(),
        0xe => c"LC_LOAD_DYLINKER".as_ptr(),
        0xf => c"LC_ID_DYLINKER".as_ptr(),
        0x10 => c"LC_PREBOUND_DYLIB".as_ptr(),
        0x11 => c"LC_ROUTINES".as_ptr(),
        0x12 => c"LC_SUB_FRAMEWORK".as_ptr(),
        0x13 => c"LC_SUB_UMBRELLA".as_ptr(),
        0x14 => c"LC_SUB_CLIENT".as_ptr(),
        0x15 => c"LC_SUB_LIBRARY".as_ptr(),
        0x16 => c"LC_TWOLEVEL_HINTS".as_ptr(),
        0x17 => c"LC_PREBIND_CKSUM".as_ptr(),
        0x80000018 => c"LC_LOAD_WEAK_DYLIB".as_ptr(),
        0x19 => c"LC_SEGMENT_64".as_ptr(),
        0x1a => c"LC_ROUTINES_64".as_ptr(),
        0x1b => c"LC_UUID".as_ptr(),
        0x8000001c => c"LC_RPATH".as_ptr(),
        0x1d => c"LC_CODE_SIGNATURE".as_ptr(),
        0x1e => c"LC_SEGMENT_SPLIT_INFO".as_ptr(),
        0x8000001f => c"LC_REEXPORT_DYLIB".as_ptr(),
        0x20 => c"LC_LAZY_LOAD_DYLIB".as_ptr(),
        0x21 => c"LC_ENCRYPTION_INFO".as_ptr(),
        0x22 => c"LC_DYLD_INFO".as_ptr(),
        0x80000022 => c"LC_DYLD_INFO_ONLY".as_ptr(),
        0x80000023 => c"LC_LOAD_UPWARD_DYLIB".as_ptr(),
        0x24 => c"LC_VERSION_MIN_MACOSX".as_ptr(),
        0x25 => c"LC_VERSION_MIN_IPHONEOS".as_ptr(),
        0x26 => c"LC_FUNCTION_STARTS".as_ptr(),
        0x27 => c"LC_DYLD_ENVIRONMENT".as_ptr(),
        0x80000028 => c"LC_MAIN".as_ptr(),
        0x29 => c"LC_DATA_IN_CODE".as_ptr(),
        0x2a => c"LC_SOURCE_VERSION".as_ptr(),
        0x2b => c"LC_DYLIB_CODE_SIGN_DRS".as_ptr(),
        0x2c => c"LC_ENCRYPTION_INFO_64".as_ptr(),
        0x2d => c"LC_LINKER_OPTION".as_ptr(),
        0x2e => c"LC_LINKER_OPTIMIZATION_HINT".as_ptr(),
        0x2f => c"LC_VERSION_MIN_TVOS".as_ptr(),
        0x30 => c"LC_VERSION_MIN_WATCHOS".as_ptr(),
        0x31 => c"LC_NOTE".as_ptr(),
        0x32 => c"LC_BUILD_VERSION".as_ptr(),
        0x80000033 => c"LC_DYLD_EXPORTS_TRIE".as_ptr(),
        0x80000034 => c"LC_DYLD_CHAINED_FIXUPS".as_ptr(),
        0x80000035 => c"LC_FILESET_ENTRY".as_ptr(),
        _ => c"LC_UNKNOWN".as_ptr(),
    }
}

#[no_mangle]
pub extern "C" fn macho_platform_string(platform: u32) -> *const c_char {
    match platform {
        0x0 => c"Unknown".as_ptr(),
        0x1 => c"macOS".as_ptr(),
        0x2 => c"iOS".as_ptr(),
        0x3 => c"tvOS".as_ptr(),
        0x4 => c"watchOS".as_ptr(),
        0x5 => c"bridgeOS".as_ptr(),
        0x6 => c"Mac Catalyst".as_ptr(),
        0x7 => c"iOS Simulator".as_ptr(),
        0x8 => c"tvOS Simulator".as_ptr(),
        0x9 => c"watchOS Simulator".as_ptr(),
        0xa => c"DriverKit".as_ptr(),
        0xb => c"visionOS".as_ptr(),
        0xc => c"visionOS Simulator".as_ptr(),
        0xd => c"Firmware".as_ptr(),
        0xe => c"SepOS".as_ptr(),
        _ => c"Unknown Platform".as_ptr(),
    }
}

#[no_mangle]
pub extern "C" fn macho_filetype_string(filetype: u32) -> *const c_char {
    match filetype {
        0x1 => c"Object File".as_ptr(),
        0x2 => c"Executable".as_ptr(),
        0x3 => c"Fixed VM Library".as_ptr(),
        0x4 => c"Core Dump".as_ptr(),
        0x5 => c"Preloaded Executable".as_ptr(),
        0x6 => c"Dynamic Library".as_ptr(),
        0x7 => c"Dynamic Linker".as_ptr(),
        0x8 => c"Bundle".as_ptr(),
        0x9 => c"Dynamic Library Stub".as_ptr(),
        0xa => c"dSYM Debug Symbols".as_ptr(),
        0xb => c"Kernel Extension".as_ptr(),
        0xc => c"File Set".as_ptr(),
        _ => c"Unknown File Type".as_ptr(),
    }
}

const FLAG_NAMES: &[(u32, &str)] = &[
    (0x1, "MH_NOUNDEFS"),
    (0x2, "MH_INCRLINK"),
    (0x4, "MH_DYLDLINK"),
    (0x8, "MH_BINDATLOAD"),
    (0x10, "MH_PREBOUND"),
    (0x20, "MH_SPLIT_SEGS"),
    (0x40, "MH_LAZY_INIT"),
    (0x80, "MH_TWOLEVEL"),
    (0x100, "MH_FORCE_FLAT"),
    (0x200, "MH_NOMULTIDEFS"),
    (0x400, "MH_NOFIXPREBINDING"),
    (0x800, "MH_PREBINDABLE"),
    (0x1000, "MH_ALLMODSBOUND"),
    (0x2000, "MH_SUBSECTIONS_VIA_SYMBOLS"),
    (0x4000, "MH_CANONICAL"),
    (0x8000, "MH_WEAK_DEFINES"),
    (0x10000, "MH_BINDS_TO_WEAK"),
    (0x20000, "MH_ALLOW_STACK_EXECUTION"),
    (0x40000, "MH_ROOT_SAFE"),
    (0x80000, "MH_SETUID_SAFE"),
    (0x100000, "MH_NO_REEXPORTED_DYLIBS"),
    (0x200000, "MH_PIE"),
    (0x800000, "MH_HAS_TLV_DESCRIPTORS"),
    (0x1000000, "MH_NO_HEAP_EXECUTION"),
    (0x2000000, "MH_APP_EXTENSION_SAFE"),
    (0x80000000, "MH_DYLIB_IN_CACHE"),
];

const MAX_FILE: usize = 200 * 1024 * 1024;
const ARM64: u32 = 0x0100_000c;
const X86_64: u32 = 0x0100_0007;
extern "C" {
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut c_void;
    fn fclose(stream: *mut c_void) -> i32;
    fn fileno(stream: *mut c_void) -> i32;
    fn fseek(stream: *mut c_void, offset: c_long, whence: i32) -> i32;
    fn ftell(stream: *mut c_void) -> c_long;
    fn pread(fd: i32, buffer: *mut c_void, count: usize, offset: i64) -> isize;
}

// Positional reads preserve the FILE cursor used by Objective-C.
pub(crate) unsafe fn read_file(stream: *mut c_void, offset: u64, size: usize) -> Option<Vec<u8>> {
    if stream.is_null() || size > MAX_FILE || offset.checked_add(size as u64)? > i64::MAX as u64 {
        return None;
    }
    let fd = fileno(stream);
    if fd < 0 {
        return None;
    }
    let mut data = vec![0; size];
    let mut filled = 0;
    while filled < size {
        let count = pread(
            fd,
            data.as_mut_ptr().add(filled).cast(),
            size - filled,
            (offset + filled as u64) as i64,
        );
        if count == -1 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
        {
            continue;
        }
        if count <= 0 {
            return None;
        }
        filled += count as usize;
    }
    Some(data)
}

/// Sorted image-relative deltas emitted by the linker, converted to VM addresses.
pub(crate) fn function_starts(file: &MachOContext) -> Option<Vec<u64>> {
    if !file.has_function_starts || file.function_starts_size == 0 {
        return None;
    }
    let text = unsafe { view(file.segments, file.segment_count as usize) }
        .iter()
        .find(|s| crate::types::section_name(&s.segname, b"__TEXT"))?;
    let data = read_at(
        file,
        file.function_starts_offset,
        file.function_starts_size as usize,
    )?;
    let mut stream = crate::dyld::Cursor(&data);
    let mut address = text.vmaddr;
    let mut starts = Vec::new();
    while !stream.0.is_empty() {
        let delta = stream.uleb()?;
        if delta == 0 {
            break;
        }
        address = address.checked_add(delta)?;
        if address.checked_sub(text.vmaddr)? >= text.vmsize {
            return None;
        }
        starts.try_reserve(1).ok()?;
        starts.push(address);
    }
    Some(starts)
}

pub(crate) fn read_at(ctx: &MachOContext, offset: u64, size: usize) -> Option<Vec<u8>> {
    if offset.checked_add(size as u64)? > u64::try_from(ctx.file_size).ok()? {
        return None;
    }
    unsafe { read_file(ctx.file, offset, size) }
}

#[derive(Clone, Copy)]
pub(crate) struct Fields<'a>(pub &'a [u8], pub bool);

impl Fields<'_> {
    pub fn u16(self, at: usize) -> Option<u16> {
        let bytes = self.0.get(at..)?.get(..2)?.try_into().ok()?;
        Some(if self.1 {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    }
    pub fn u32(self, at: usize) -> Option<u32> {
        let bytes = self.0.get(at..)?.get(..4)?.try_into().ok()?;
        Some(if self.1 {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        })
    }
    pub fn u64(self, at: usize) -> Option<u64> {
        let bytes = self.0.get(at..)?.get(..8)?.try_into().ok()?;
        Some(if self.1 {
            u64::from_be_bytes(bytes)
        } else {
            u64::from_le_bytes(bytes)
        })
    }
    pub fn word(self, at: usize, wide: bool) -> Option<u64> {
        if wide {
            self.u64(at)
        } else {
            self.u32(at).map(u64::from)
        }
    }
}

pub(crate) fn commands(ctx: &MachOContext) -> &[LoadCommandInfo] {
    unsafe { view(ctx.load_commands, ctx.load_command_count as usize) }
}
pub(crate) fn command_bytes(command: &LoadCommandInfo) -> &[u8] {
    unsafe { view(command.data.cast(), command.cmdsize as usize) }
}
fn warning(ctx: &mut MachOContext, message: &[u8], offset: u32, severity: u32) {
    if let Some(slot) = ctx.warnings.get_mut(ctx.warning_count as usize) {
        copy_text(&mut slot.message, message);
        slot.offset = offset;
        slot.severity = severity;
        ctx.warning_count += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn macho_add_warning(
    ctx: *mut MachOContext,
    message: *const c_char,
    offset: u32,
    severity: u32,
) {
    if let Some(ctx) = ctx.as_mut() {
        if !message.is_null() {
            warning(ctx, CStr::from_ptr(message).to_bytes(), offset, severity);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn macho_flags_description(
    flags: u32,
    buffer: *mut c_char,
    bufsize: usize,
) -> *const c_char {
    if buffer.is_null() || bufsize == 0 {
        return c"".as_ptr();
    }
    let target = slice::from_raw_parts_mut(buffer, bufsize);
    let mut used = 0;
    for &(bit, name) in FLAG_NAMES {
        if flags & bit == 0 {
            continue;
        }
        let sep = if used == 0 { "" } else { ", " };
        if name.len() + sep.len() >= bufsize - used {
            break;
        }
        copy_text(&mut target[used..], sep.as_bytes());
        used += sep.len();
        copy_text(&mut target[used..], name.as_bytes());
        used += name.len();
    }
    target[used] = 0;
    buffer
}
#[no_mangle]
pub extern "C" fn macho_cpu_type_string(cpu: u32) -> *const c_char {
    match cpu {
        ARM64 => c"ARM64",
        0x0200_000c => c"ARM64_32",
        12 => c"ARM",
        X86_64 => c"x86_64",
        7 => c"i386",
        18 => c"PowerPC",
        0x0100_0012 => c"PowerPC64",
        _ => c"Unknown",
    }
    .as_ptr()
}
#[no_mangle]
pub extern "C" fn macho_cpu_subtype_string(cpu: u32, subtype: u32) -> *const c_char {
    match (cpu, subtype & 0xff_ffff) {
        (ARM64, 0) => c"ARM64_ALL",
        (ARM64, 1) => c"ARM64_V8",
        (ARM64, 2) => c"ARM64E",
        (ARM64, _) => c"ARM64_UNKNOWN",
        (12, 5) => c"ARMv4T",
        (12, 6) => c"ARMv6",
        (12, 7) => c"ARMv5TEJ",
        (12, 8) => c"XSCALE",
        (12, 9) => c"ARMv7",
        (12, 10) => c"ARMv7F",
        (12, 11) => c"ARMv7S",
        (12, 12) => c"ARMv7K",
        (12, 14) => c"ARMv6M",
        (12, 15) => c"ARMv7M",
        (12, 16) => c"ARMv7EM",
        (12, _) => c"ARM_UNKNOWN",
        (X86_64, 3) => c"x86_64_ALL",
        (X86_64, 4) => c"x86_64_ARCH1",
        (X86_64, 8) => c"x86_64_H (Haswell)",
        (X86_64, _) => c"x86_64_UNKNOWN",
        (7, _) => c"i386",
        _ => c"",
    }
    .as_ptr()
}
fn is_fat(magic: u32) -> bool {
    matches!(magic, 0xcafe_babe | 0xbeba_feca | 0xcafe_babf | 0xbfba_feca)
}
#[no_mangle]
pub extern "C" fn macho_is_valid_magic(magic: u32) -> bool {
    matches!(magic, 0xfeed_face | 0xfeed_facf | 0xcefa_edfe | 0xcffa_edfe) || is_fat(magic)
}
#[no_mangle]
pub extern "C" fn swap_uint16(value: u16) -> u16 {
    value.swap_bytes()
}
#[no_mangle]
pub extern "C" fn swap_uint32(value: u32) -> u32 {
    value.swap_bytes()
}
#[no_mangle]
pub extern "C" fn swap_uint64(value: u64) -> u64 {
    value.swap_bytes()
}

unsafe fn open_file(path: *const c_char) -> Result<Box<MachOContext>, &'static str> {
    if path.is_null() {
        return Err("Missing file path");
    }
    let mut ctx = Box::new(MachOContext::default());
    ctx.file = fopen(path, c"rb".as_ptr());
    if ctx.file.is_null() {
        return Err("Failed to open file");
    }
    let result = (|| {
        if fseek(ctx.file, 0, 2) != 0 {
            return Err("Unable to determine file size");
        }
        ctx.file_size = ftell(ctx.file);
        fseek(ctx.file, 0, 0);
        if ctx.file_size < 4 {
            return Err("File too small to be a valid Mach-O binary");
        }
        if ctx.file_size as usize > MAX_FILE {
            return Err("File too large (max 200 MB)");
        }
        ctx.base_offset = container_start(&ctx)?;
        Ok(())
    })();
    if let Err(message) = result {
        fclose(ctx.file);
        return Err(message);
    }
    Ok(ctx)
}
#[no_mangle]
pub unsafe extern "C" fn macho_open(path: *const c_char, error: *mut c_char) -> *mut MachOContext {
    match open_file(path) {
        Ok(ctx) => Box::into_raw(ctx),
        Err(message) => {
            if !error.is_null() {
                ptr::copy_nonoverlapping(message.as_ptr().cast(), error, message.len());
                *error.add(message.len()) = 0;
            }
            ptr::null_mut()
        }
    }
}
fn magic_at(ctx: &MachOContext, offset: u64) -> Option<u32> {
    Fields(&read_at(ctx, offset, 4)?, false).u32(0)
}
fn container_start(ctx: &MachOContext) -> Result<u64, &'static str> {
    let magic = magic_at(ctx, 0).ok_or("Failed to read magic number from file")?;
    if macho_is_valid_magic(magic) {
        return Ok(0);
    }
    if magic != u32::from_le_bytes(*b"bpli") {
        return Err("Invalid magic number: expected Mach-O or Universal Binary format");
    }
    let limit = (ctx.file_size as usize).min(16 * 1024 * 1024);
    if limit > 8 {
        let data = read_at(ctx, 8, limit - 8).ok_or("Unable to read property list")?;
        if let Some(index) = data
            .chunks_exact(4)
            .position(|word| macho_is_valid_magic(Fields(word, false).u32(0).unwrap()))
        {
            return Ok((8 + index * 4) as u64);
        }
    }
    Err("Binary property list contains no embedded Mach-O binary")
}
#[no_mangle]
pub unsafe extern "C" fn macho_is_fat_binary(ctx: *mut MachOContext) -> bool {
    ctx.as_ref()
        .and_then(|c| magic_at(c, container_start(c).ok()?))
        .is_some_and(is_fat)
}
fn select_slice(ctx: &MachOContext) -> Option<(u64, u64)> {
    let base = container_start(ctx).ok()?;
    let magic = magic_at(ctx, base)?;
    if !is_fat(magic) {
        return Some((base, ctx.file_size as u64));
    }
    let big = matches!(magic, 0xbeba_feca | 0xbfba_feca);
    let wide = matches!(magic, 0xcafe_babf | 0xbfba_feca);
    let count = Fields(&read_at(ctx, base + 4, 4)?, big).u32(0)? as usize;
    if count > 20 {
        return None;
    }
    let stride = if wide { 32 } else { 20 };
    let entries = read_at(ctx, base + 8, count * stride)?;
    let mut best = None;
    for row in entries.chunks_exact(stride) {
        let fields = Fields(row, big);
        let rank = match (fields.u32(0)?, fields.u32(4)? & 0xff_ffff) {
            (ARM64, 2) => 0,
            (ARM64, _) => 1,
            (X86_64, _) => 2,
            (12, _) => 3,
            (7, _) => 4,
            _ => continue,
        };
        let start = base.checked_add(fields.word(8, wide)?)?;
        let end = start.checked_add(fields.word(if wide { 16 } else { 12 }, wide)?)?;
        if start < base + (8 + count * stride) as u64
            || end > ctx.file_size as u64
            || end - start < 28
        {
            continue;
        }
        if best.map_or(true, |(current, _, _)| rank < current) {
            best = Some((rank, start, end));
        }
    }
    best.map(|(_, start, end)| (start, end))
}
#[no_mangle]
pub unsafe extern "C" fn macho_select_architecture(ctx: *mut MachOContext) -> u64 {
    ctx.as_ref().map_or(0, |c| {
        select_slice(c).map_or(c.base_offset, |(start, _)| start)
    })
}
fn parse_header(ctx: &mut MachOContext) -> Option<()> {
    let (start, end) = select_slice(ctx)?;
    let magic = magic_at(ctx, start)?;
    if is_fat(magic) || !macho_is_valid_magic(magic) {
        return None;
    }
    let wide = matches!(magic, 0xfeed_facf | 0xcffa_edfe);
    let big = matches!(magic, 0xcefa_edfe | 0xcffa_edfe);
    let size = if wide { 32 } else { 28 };
    if start + size as u64 > end {
        return None;
    }
    let data = read_at(ctx, start, size)?;
    let f = Fields(&data, big);
    let header = MachOHeaderInfo {
        magic,
        cputype: f.u32(4)?,
        cpusubtype: f.u32(8)?,
        filetype: f.u32(12)?,
        ncmds: f.u32(16)?,
        sizeofcmds: f.u32(20)?,
        flags: f.u32(24)?,
        reserved: f.u32(28).unwrap_or(0).into(),
        is_64bit: wide,
        is_swapped: big,
    };
    if start + size as u64 + u64::from(header.sizeofcmds) > end {
        return None;
    }
    ctx.base_offset = start;
    ctx.header = header;
    Some(())
}
#[no_mangle]
pub unsafe extern "C" fn macho_parse_header(ctx: *mut MachOContext) -> bool {
    ctx.as_mut().and_then(parse_header).is_some()
}
#[no_mangle]
pub unsafe extern "C" fn macho_validate_load_commands(ctx: *mut MachOContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    let size = ctx.header.sizeofcmds;
    let count = ctx.header.ncmds;
    if count > 10000 || count > size / 8 || u64::from(size) > ctx.file_size as u64 {
        warning(
            ctx,
            b"Load command count or size is outside the file limits",
            0,
            2,
        );
        return false;
    }
    true
}

const SEGMENT: u32 = 1;
const SEGMENT64: u32 = 0x19;
fn segment_layout(wide: bool) -> (usize, usize, usize) {
    if wide {
        (72, 80, 8)
    } else {
        (56, 68, 4)
    }
}

fn inspect_command(
    ctx: &mut MachOContext,
    cmd: u32,
    offset: u64,
    data: &[u8],
    slice_end: u64,
) -> Option<()> {
    let f = Fields(data, ctx.header.is_swapped);
    let base = ctx.base_offset;
    let linkedit = |at| -> Option<(u64, u32)> {
        Some((base.checked_add(u64::from(f.u32(at)?))?, f.u32(at + 4)?))
    };
    let fits = |offset: u64, length: u64| -> Option<()> {
        if length == 0 || offset.checked_add(length)? <= slice_end {
            Some(())
        } else {
            None
        }
    };
    match cmd {
        SEGMENT | SEGMENT64 => {
            let wide = cmd == SEGMENT64;
            let (header, stride, _) = segment_layout(wide);
            let seg = segment(f, base, wide)?;
            fits(seg.fileoff, seg.filesize)?;
            let nsects = seg.nsects as usize;
            if data.len().checked_sub(header)? / stride < nsects {
                return None;
            }
            for bytes in data[header..].chunks_exact(stride).take(nsects) {
                let s = section(Fields(bytes, ctx.header.is_swapped), base, wide)?;
                // Zerofill sections reserve virtual memory without file bytes.
                if !matches!(s.flags & 0xff, 1 | 0xc | 0x12) {
                    fits(s.offset.into(), s.size)?;
                }
                fits(s.reloff.into(), u64::from(s.nreloc) * 8)?;
            }
        }
        0x2 => {
            (ctx.symtab_offset, ctx.nsyms) = linkedit(8)?;
            (ctx.stroff, ctx.strsize) = linkedit(16)?;
            fits(
                ctx.symtab_offset,
                u64::from(ctx.nsyms) * if ctx.header.is_64bit { 16 } else { 12 },
            )?;
            fits(ctx.stroff, ctx.strsize.into())?;
        }
        0xb => {
            data.get(..80)?;
            ctx.dysymtab_offset = offset;
        }
        0x22 | 0x8000_0022 => {
            ctx.has_dyld_info = true;
            (ctx.rebase_off, ctx.rebase_size) = linkedit(8)?;
            (ctx.bind_off, ctx.bind_size) = linkedit(16)?;
            (ctx.weak_bind_off, ctx.weak_bind_size) = linkedit(24)?;
            (ctx.lazy_bind_off, ctx.lazy_bind_size) = linkedit(32)?;
            (ctx.export_off, ctx.export_size) = linkedit(40)?;
            for at in [8, 16, 24, 32, 40] {
                let (off, len) = linkedit(at)?;
                fits(off, len.into())?;
            }
        }
        0x21 | 0x2c => {
            (ctx.cryptoff, ctx.cryptsize) = linkedit(8)?;
            fits(ctx.cryptoff, ctx.cryptsize.into())?;
            ctx.cryptid = f.u32(16)?;
            ctx.is_encrypted = ctx.cryptid != 0;
        }
        0x1b => {
            ctx.uuid.copy_from_slice(data.get(8..24)?);
            ctx.has_uuid = true;
        }
        0x8000_0028 => {
            data.get(..24)?;
            ctx.entry_point_offset = f.u64(8)?;
            ctx.has_entry_point = true;
        }
        0x26 => {
            (ctx.function_starts_offset, ctx.function_starts_size) = linkedit(8)?;
            fits(ctx.function_starts_offset, ctx.function_starts_size.into())?;
            ctx.has_function_starts = true;
        }
        0x29 => {
            (ctx.data_in_code_offset, ctx.data_in_code_size) = linkedit(8)?;
            fits(ctx.data_in_code_offset, ctx.data_in_code_size.into())?;
            ctx.has_data_in_code = true;
        }
        0x8000_0034 => {
            (ctx.chained_fixups_offset, ctx.chained_fixups_size) = linkedit(8)?;
            fits(ctx.chained_fixups_offset, ctx.chained_fixups_size.into())?;
            ctx.has_chained_fixups = true;
        }
        0x8000_0033 => {
            (ctx.exports_trie_offset, ctx.exports_trie_size) = linkedit(8)?;
            fits(ctx.exports_trie_offset, ctx.exports_trie_size.into())?;
            ctx.has_exports_trie = true;
        }
        0x32 => {
            ctx.platform = f.u32(8)?;
            ctx.minos = f.u32(12)?;
            ctx.sdk = f.u32(16)?;
            ctx.build_tool_count = f.u32(20)?;
            if ctx.build_tool_count as usize > (data.len() - 24) / 8 {
                return None;
            }
        }
        0x2a => {
            ctx.source_version = f.u64(8)?;
            ctx.has_source_version = true;
        }
        0x8000_001c => {
            let tail = data.get(f.u32(8)? as usize..)?;
            let path = tail.split(|b| *b == 0).next()?;
            if let Some(slot) = ctx.rpaths.get_mut(ctx.rpath_count as usize) {
                *slot = CString::new(path).ok()?.into_raw();
                ctx.rpath_count += 1;
            }
        }
        0x2d => {
            data.get(..12)?;
            ctx.linker_option_count += 1;
        }
        0x24 | 0x25 | 0x2f | 0x30 => {
            let min = f.u32(8)?;
            let sdk = f.u32(12)?;
            if ctx.platform == 0 {
                ctx.platform = match cmd {
                    0x24 => 1,
                    0x25 => 2,
                    0x2f => 3,
                    _ => 4,
                };
                ctx.minos = min;
                ctx.min_version = min;
                ctx.sdk = sdk;
                ctx.sdk_version = sdk;
            }
        }
        0xc | 0xd | 0x8000_0018 | 0x8000_001f | 0x20 | 0x8000_0023 => {
            data.get(..24)?;
            let name = f.u32(8)? as usize;
            if name < 24 || !data.get(name..)?.contains(&0) {
                return None;
            }
        }
        0x1d | 0x1e | 0x2b | 0x2e => {
            let (off, len) = linkedit(8)?;
            fits(off, len.into())?;
        }
        _ => {
            if unsafe { CStr::from_ptr(macho_load_command_name(cmd)) } == c"LC_UNKNOWN" {
                warning(
                    ctx,
                    format!("Unrecognized load command 0x{cmd:X}").as_bytes(),
                    offset as u32,
                    1,
                );
            }
        }
    }
    Some(())
}

unsafe fn clear_tables(ctx: &mut MachOContext) {
    for cmd in commands(ctx) {
        // Command records are word-aligned for C consumers, plus one zero byte.
        drop(take_array(
            cmd.data.cast::<u64>(),
            cmd.cmdsize as usize / 8 + 1,
        ));
    }
    drop(take_array(
        ctx.load_commands,
        ctx.load_command_count as usize,
    ));
    drop(take_array(ctx.segments, ctx.segment_count as usize));
    drop(take_array(ctx.sections, ctx.section_count as usize));
    for &path in ctx.rpaths.iter().take(ctx.rpath_count as usize) {
        if !path.is_null() {
            drop(CString::from_raw(path));
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn macho_close(ctx: *mut MachOContext) {
    if !ctx.is_null() {
        let mut ctx = Box::from_raw(ctx);
        clear_tables(&mut ctx);
        if !ctx.file.is_null() {
            fclose(ctx.file);
        }
    }
}

fn load_commands(ctx: &mut MachOContext) -> Option<()> {
    let start = ctx
        .base_offset
        .checked_add(if ctx.header.is_64bit { 32 } else { 28 })?;
    let data = read_at(ctx, start, ctx.header.sizeofcmds as usize)?;
    let (_, slice_end) = select_slice(ctx)?;
    let mut spans = Vec::with_capacity(ctx.header.ncmds as usize);
    let mut at = 0;
    for _ in 0..ctx.header.ncmds {
        let header = Fields(data.get(at..)?, ctx.header.is_swapped);
        let cmd = header.u32(0)?;
        let size = header.u32(4)? as usize;
        if size < 8 {
            return None;
        }
        let end = at.checked_add(size)?;
        inspect_command(ctx, cmd, start + at as u64, data.get(at..end)?, slice_end)?;
        spans.push((cmd, at..end));
        at = end;
    }
    let mut commands = Vec::with_capacity(spans.len());
    for &(cmd, ref range) in &spans {
        let bytes = &data[range.clone()];
        let mut words = vec![0_u64; bytes.len() / 8 + 1];
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), words.as_mut_ptr().cast(), bytes.len());
        }
        commands.push(LoadCommandInfo {
            cmd,
            cmdsize: bytes.len() as u32,
            data: into_array(words).cast(),
        });
    }
    ctx.load_command_count = commands.len() as u32;
    ctx.load_commands = into_array(commands);
    Some(())
}

#[no_mangle]
pub unsafe extern "C" fn macho_parse_load_commands(ctx: *mut MachOContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    if ctx.header.ncmds == 0 || !macho_validate_load_commands(ctx) {
        return false;
    }
    let mut parsed = MachOContext {
        file: ctx.file,
        file_size: ctx.file_size,
        base_offset: ctx.base_offset,
        header: ctx.header,
        is_pie: ctx.header.flags & 0x20_0000 != 0,
        allows_stack_execution: ctx.header.flags & 0x2_0000 != 0,
        no_heap_execution: ctx.header.flags & 0x100_0000 != 0,
        ..MachOContext::default()
    };
    if load_commands(&mut parsed).is_none() {
        clear_tables(&mut parsed);
        warning(ctx, b"Truncated or invalid load command", 0, 2);
        return false;
    }
    clear_tables(ctx);
    *ctx = parsed;
    true
}

fn segment(f: Fields, base: u64, wide: bool) -> Option<SegmentInfo> {
    let (_, _, word) = segment_layout(wide);
    let mut seg = SegmentInfo::default();
    copy_text(&mut seg.segname, f.0.get(8..24)?);
    seg.vmaddr = f.word(24, wide)?;
    seg.vmsize = f.word(24 + word, wide)?;
    seg.fileoff = base.checked_add(f.word(24 + 2 * word, wide)?)?;
    seg.filesize = f.word(24 + 3 * word, wide)?;
    let tail = 24 + 4 * word;
    seg.maxprot = f.u32(tail)?;
    seg.initprot = f.u32(tail + 4)?;
    seg.nsects = f.u32(tail + 8)?;
    seg.flags = f.u32(tail + 12)?;
    Some(seg)
}

#[no_mangle]
pub unsafe extern "C" fn macho_extract_segments(ctx: *mut MachOContext) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    let mut segments = Vec::new();
    let mut warnings = Vec::new();
    let mut restricted = false;
    for cmd in commands(ctx)
        .iter()
        .filter(|c| matches!(c.cmd, SEGMENT | SEGMENT64))
    {
        if segments.len() >= 256 {
            warnings.push((b"Excessive segment count".as_slice(), 0, 2));
            break;
        }
        let Some(seg) = segment(
            Fields(command_bytes(cmd), ctx.header.is_swapped),
            ctx.base_offset,
            cmd.cmd == SEGMENT64,
        ) else {
            return 0;
        };
        if seg.filesize > 0
            && !seg
                .fileoff
                .checked_add(seg.filesize)
                .is_some_and(|n| n <= ctx.file_size as u64)
        {
            warnings.push((
                b"Segment extends beyond file".as_slice(),
                seg.fileoff as u32,
                1,
            ));
        }
        if seg.initprot & 7 == 7 {
            warnings.push((b"Segment has RWX permissions".as_slice(), 0, 1));
        }
        if CStr::from_ptr(seg.segname.as_ptr()) == c"__RESTRICT" {
            restricted = true;
        }
        segments.push(seg);
    }
    for (message, offset, severity) in warnings {
        warning(ctx, message, offset, severity);
    }
    drop(take_array(ctx.segments, ctx.segment_count as usize));
    ctx.segment_count = segments.len() as u32;
    ctx.segments = into_array(segments);
    ctx.has_restrict_segment = restricted;
    ctx.segment_count
}
fn section(f: Fields, base: u64, wide: bool) -> Option<SectionInfo> {
    let (_, _, word) = segment_layout(wide);
    let mut sec = SectionInfo::default();
    copy_text(&mut sec.sectname, f.0.get(..16)?);
    copy_text(&mut sec.segname, f.0.get(16..32)?);
    sec.addr = f.word(32, wide)?;
    sec.size = f.word(32 + word, wide)?;
    let tail = 32 + 2 * word;
    sec.offset = u32::try_from(base.checked_add(u64::from(f.u32(tail)?))?).ok()?;
    sec.align = f.u32(tail + 4)?;
    sec.reloff = f.u32(tail + 8)?;
    if sec.reloff != 0 {
        sec.reloff = u32::try_from(base.checked_add(u64::from(sec.reloff))?).ok()?;
    }
    sec.nreloc = f.u32(tail + 12)?;
    sec.flags = f.u32(tail + 16)?;
    Some(sec)
}
#[no_mangle]
pub unsafe extern "C" fn macho_extract_sections(ctx: *mut MachOContext) -> u32 {
    let Some(ctx) = ctx.as_mut() else {
        return 0;
    };
    let mut sections = Vec::new();
    let mut warnings = Vec::new();
    let segments = view(ctx.segments, ctx.segment_count as usize);
    for (cmd, seg) in commands(ctx)
        .iter()
        .filter(|c| matches!(c.cmd, SEGMENT | SEGMENT64))
        .zip(segments)
    {
        let wide = cmd.cmd == SEGMENT64;
        let (header, stride, _) = segment_layout(wide);
        let Some(data) = command_bytes(cmd).get(header..) else {
            return 0;
        };
        for bytes in data.chunks_exact(stride).take(seg.nsects as usize) {
            if sections.len() >= 4096 {
                warnings.push((b"Excessive section count".as_slice(), 0, 2));
                break;
            }
            let Some(sec) = section(Fields(bytes, ctx.header.is_swapped), ctx.base_offset, wide)
            else {
                return 0;
            };
            if sec.offset != 0
                && seg.filesize != 0
                && !(seg.fileoff..seg.fileoff.saturating_add(seg.filesize))
                    .contains(&u64::from(sec.offset))
            {
                warnings.push((
                    b"Section offset outside parent segment".as_slice(),
                    sec.offset,
                    1,
                ));
            }
            sections.push(sec);
        }
        if sections.len() >= 4096 {
            break;
        }
    }
    for (message, offset, severity) in warnings {
        warning(ctx, message, offset, severity);
    }
    drop(take_array(ctx.sections, ctx.section_count as usize));
    ctx.section_count = sections.len() as u32;
    ctx.sections = into_array(sections);
    ctx.section_count
}
#[no_mangle]
pub unsafe extern "C" fn macho_resolve_entry_point(ctx: *mut MachOContext) -> bool {
    let Some(ctx) = ctx.as_mut() else {
        return false;
    };
    if !ctx.has_entry_point {
        return false;
    }
    for seg in view(ctx.segments, ctx.segment_count as usize) {
        if CStr::from_ptr(seg.segname.as_ptr()) == c"__TEXT" {
            let Some(address) = seg.vmaddr.checked_add(ctx.entry_point_offset) else {
                return false;
            };
            ctx.entry_point_address = address;
            return true;
        }
    }
    false
}

// Some public metadata APIs are called immediately after parsing only the header.
pub(crate) fn find_command(ctx: &MachOContext, wanted: u32) -> Option<Vec<u8>> {
    if !ctx.load_commands.is_null() {
        return commands(ctx)
            .iter()
            .find(|c| c.cmd == wanted)
            .map(|c| command_bytes(c).to_vec());
    }
    if ctx.header.ncmds > 10_000 {
        return None;
    }
    let start = ctx
        .base_offset
        .checked_add(if ctx.header.is_64bit { 32 } else { 28 })?;
    let bytes = read_at(ctx, start, ctx.header.sizeofcmds as usize)?;
    let mut remaining = bytes.as_slice();
    for _ in 0..ctx.header.ncmds {
        let header = Fields(remaining, ctx.header.is_swapped);
        let id = header.u32(0)?;
        let size = header.u32(4)? as usize;
        if size < 8 || size > remaining.len() {
            return None;
        }
        let (cmd, tail) = remaining.split_at(size);
        if id == wanted {
            return Some(cmd.to_vec());
        }
        remaining = tail;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbols::{symbol_table_create, symbol_table_free, symbol_table_parse};
    use std::io::Write;
    use std::os::unix::ffi::OsStrExt;

    // A big-endian 32-bit slice inside a universal binary. The nlist and its
    // string table immediately follow the load commands, relative to the slice.
    fn fat_symbol(slice_size: u32) -> Vec<u8> {
        let mut file = Vec::new();
        for word in [0xcafebabe_u32, 1, 12, 9, 64, slice_size, 2] {
            file.extend_from_slice(&word.to_be_bytes());
        }
        file.resize(64, 0);
        for word in [0xfeedface_u32, 12, 9, 1, 1, 24, 0, 2, 24, 52, 1, 64, 4] {
            file.extend_from_slice(&word.to_be_bytes());
        }
        file.extend_from_slice(&[0, 0, 0, 0, 0x0f, 1, 0, 0]);
        file.extend_from_slice(&0x1234_u32.to_be_bytes());
        file.extend_from_slice(b"main");
        file
    }
    fn with_fixture(bytes: &[u8], test: impl FnOnce(*mut MachOContext)) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "redyne-loader-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = std::fs::File::create_new(&path).unwrap();
        file.write_all(bytes).unwrap();
        let name = CString::new(path.as_os_str().as_bytes()).unwrap();
        let raw = unsafe { macho_open(name.as_ptr(), ptr::null_mut()) };
        std::fs::remove_file(&path).unwrap();
        assert!(!raw.is_null());
        test(raw);
        unsafe {
            macho_close(raw);
        }
    }
    #[test]
    fn swapped_fat_slice_offsets_and_bounded_symbol_names() {
        with_fixture(&fat_symbol(68), |raw| unsafe {
            assert!(macho_is_fat_binary(raw));
            assert!(macho_parse_header(raw));
            assert!(macho_is_fat_binary(raw));
            assert_eq!(macho_select_architecture(raw), 64);
            assert!((*raw).header.is_swapped);
            assert!(!(*raw).header.is_64bit);
            assert!(macho_parse_load_commands(raw));
            assert_eq!((*raw).symtab_offset, 116);
            let symbols = symbol_table_create(raw);
            assert!(symbol_table_parse(symbols));
            let symbol = &*(*symbols).symbols;
            assert_eq!(symbol.address, 0x1234);
            assert_eq!(CStr::from_ptr(symbol.name), c"main");
            symbol_table_free(symbols);
        });
    }
    #[test]
    fn linkedit_must_remain_within_selected_slice() {
        with_fixture(&fat_symbol(64), |raw| unsafe {
            assert!(macho_parse_header(raw));
            assert!(!macho_parse_load_commands(raw));
            assert_eq!((*raw).load_command_count, 0);
            assert_eq!((*raw).warning_count, 1);
        });
    }
}
