//! Symbol-name heuristics and C-compatible storage shared by the metadata APIs.
use std::borrow::Cow;
use std::ffi::{c_char, c_void, CStr};
use std::ptr;

extern "C" {
    fn malloc(size: usize) -> *mut c_void;
    pub(super) fn free(pointer: *mut c_void);
}

pub(super) unsafe fn input<'a>(p: *const c_char) -> Option<Cow<'a, str>> {
    if p.is_null() {
        None
    } else {
        Some(CStr::from_ptr(p).to_string_lossy())
    }
}

pub(super) fn c_array<T>(mut values: Vec<T>) -> *mut T {
    if values.is_empty() {
        return ptr::null_mut();
    }
    let layout = std::alloc::Layout::array::<T>(values.len()).expect("array layout");
    unsafe {
        let dest = malloc(layout.size()).cast::<T>();
        if dest.is_null() {
            std::alloc::handle_alloc_error(layout);
        }
        ptr::copy_nonoverlapping(values.as_ptr(), dest, values.len());
        values.set_len(0);
        dest
    }
}

pub(super) fn c_string(value: &str) -> *mut c_char {
    let mut bytes = Vec::with_capacity(value.len() + 1);
    bytes.extend_from_slice(value.as_bytes());
    bytes.push(0);
    c_array(bytes).cast()
}

pub(super) unsafe fn items<'a, T>(p: *const T, len: usize) -> &'a [T] {
    if p.is_null() || len == 0 {
        &[]
    } else {
        std::slice::from_raw_parts(p, len)
    }
}

pub(super) unsafe fn release_strings(p: *mut *mut c_char, count: usize) {
    for &s in items(p, count) {
        free(s.cast());
    }
    free(p.cast());
}

fn contains_any(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

macro_rules! predicate {
    ($name:ident, $test:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(name: *const c_char) -> bool {
            input(name).is_some_and(|s| ($test)(&s))
        }
    };
}

predicate!(c_is_class_symbol, |s: &str| contains_any(
    s,
    &["_OBJC_CLASS_$_", "Class", "class"]
));
predicate!(c_is_struct_symbol, |s: &str| contains_any(
    s,
    &["struct", "Struct"]
));
predicate!(c_is_enum_symbol, |s: &str| contains_any(
    s,
    &["enum", "Enum"]
));
predicate!(c_is_protocol_symbol, |s: &str| contains_any(
    s,
    &["protocol", "Protocol"]
));
predicate!(c_is_function_symbol, |s: &str| s.starts_with('_')
    && contains_any(s, &["func", "method", "selector"]));
predicate!(c_contains_class_definition, |s: &str| s.contains("class ")
    && s.contains(':'));
predicate!(c_contains_struct_definition, |s: &str| s
    .contains("struct ")
    && s.contains('{'));
predicate!(c_contains_enum_definition, |s: &str| s.contains("enum ")
    && s.contains("case"));

macro_rules! member_functions {
    ($pred:ident, $extract:ident, $words:expr) => {
        #[no_mangle]
        pub unsafe extern "C" fn $pred(name: *const c_char, owner: *const c_char) -> bool {
            let (Some(n), Some(o)) = (input(name), input(owner)) else {
                return false;
            };
            n.contains(&*o) && contains_any(&n, $words)
        }
        #[no_mangle]
        pub unsafe extern "C" fn $extract(
            name: *const c_char,
            owner: *const c_char,
        ) -> *mut c_char {
            let (Some(n), Some(o)) = (input(name), input(owner)) else {
                return ptr::null_mut();
            };
            c_string(
                n.split_once(&*o)
                    .map_or(&*n, |(_, tail)| tail.strip_prefix('_').unwrap_or(tail)),
            )
        }
    };
}
member_functions!(
    c_is_property_symbol,
    c_extract_property_name,
    &["property", "field", "member", "ivar", "_"]
);
member_functions!(
    c_is_method_symbol,
    c_extract_method_name,
    &["method", "func", "selector", "imp"]
);
member_functions!(
    c_is_enum_case_symbol,
    c_extract_enum_case_name,
    &["case", "value", "option"]
);

macro_rules! strip_name {
    ($name:ident, $marker:literal) => {
        #[no_mangle]
        pub unsafe extern "C" fn $name(p: *const c_char) -> *mut c_char {
            input(p).map_or(ptr::null_mut(), |s| {
                c_string(s.split_once($marker).map_or(&*s, |(_, tail)| tail))
            })
        }
    };
}
strip_name!(c_extract_class_name, "_OBJC_CLASS_$_");
strip_name!(c_extract_struct_name, "_struct_");
strip_name!(c_extract_enum_name, "_enum_");
strip_name!(c_extract_protocol_name, "_protocol_");

#[no_mangle]
pub unsafe extern "C" fn c_extract_function_name(p: *const c_char) -> *mut c_char {
    input(p).map_or(ptr::null_mut(), |s| {
        c_string(s.strip_prefix('_').unwrap_or(&s))
    })
}

#[no_mangle]
pub unsafe extern "C" fn c_infer_property_type(p: *const c_char, size: u64) -> *mut c_char {
    let Some(n) = input(p) else {
        return ptr::null_mut();
    };
    c_string(if n.contains("str") {
        "String"
    } else if contains_any(&n, &["int", "number"]) {
        "Int"
    } else if contains_any(&n, &["bool", "flag"]) {
        "Bool"
    } else if contains_any(&n, &["float", "double"]) {
        "Double"
    } else {
        match size {
            1 => "Int8",
            2 => "Int16",
            4 => "Int32",
            8 => "Int64",
            _ => "Any",
        }
    })
}
#[no_mangle]
pub unsafe extern "C" fn c_infer_return_type(p: *const c_char, _size: u64) -> *mut c_char {
    let Some(n) = input(p) else {
        return ptr::null_mut();
    };
    c_string(if contains_any(&n, &["init", "alloc"]) {
        "Self"
    } else if contains_any(&n, &["bool", "flag"]) {
        "Bool"
    } else if n.contains("str") {
        "String"
    } else if contains_any(&n, &["int", "number"]) {
        "Int"
    } else if contains_any(&n, &["void", "empty"]) {
        "Void"
    } else {
        "Any"
    })
}
#[no_mangle]
pub unsafe extern "C" fn c_infer_access_level(p: *const c_char) -> i32 {
    let n = input(p).unwrap_or_default();
    if n.contains("private") {
        2
    } else if n.contains("internal") {
        1
    } else if n.contains("open") {
        4
    } else {
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn c_extract_type_name_from_string(
    p: *const c_char,
    keyword: *const c_char,
) -> *mut c_char {
    let (Some(s), Some(k)) = (input(p), input(keyword)) else {
        return ptr::null_mut();
    };
    s.split_once(&*k)
        .and_then(|(_, t)| t.trim_start_matches(' ').split([' ', ':', '{']).next())
        .filter(|s| !s.is_empty())
        .map_or(ptr::null_mut(), c_string)
}
#[no_mangle]
pub unsafe extern "C" fn c_estimate_class_size(p: *const c_char) -> u64 {
    let n = input(p).unwrap_or_default();
    if contains_any(&n, &["View", "Controller"]) {
        200
    } else if n.contains("Model") {
        100
    } else if n.contains("Manager") {
        150
    } else {
        64
    }
}
#[no_mangle]
pub unsafe extern "C" fn c_estimate_struct_size(p: *const c_char) -> u64 {
    let n = input(p).unwrap_or_default();
    if contains_any(&n, &["Point", "Size"]) {
        16
    } else if n.contains("Rect") {
        32
    } else if n.contains("Range") {
        16
    } else {
        24
    }
}
#[no_mangle]
pub unsafe extern "C" fn c_estimate_enum_size(p: *const c_char) -> u64 {
    if contains_any(&input(p).unwrap_or_default(), &["Int", "Raw"]) {
        8
    } else {
        4
    }
}
#[no_mangle]
pub unsafe extern "C" fn c_free_string(s: *mut c_char) {
    free(s.cast());
}

// A small direct-mapped page cache makes the FILE-based entry points usable on
// large images without seeking for each field or copying the complete binary.
use std::cell::RefCell;
use std::fs::File;
use std::os::fd::{BorrowedFd, RawFd};
use std::os::unix::fs::FileExt;

const PAGE: usize = 16 * 1024;
struct Page {
    start: u64,
    bytes: Vec<u8>,
}
enum Source<'a> {
    Memory(&'a [u8]),
    File(File, RefCell<Vec<Option<Page>>>),
}

pub(super) struct Image<'a> {
    source: Source<'a>,
    origin: u64,
    pub len: u64,
    pub swapped: bool,
}

impl<'a> Image<'a> {
    pub fn memory(data: &'a [u8], swapped: bool) -> Self {
        Self {
            source: Source::Memory(data),
            origin: 0,
            len: data.len() as u64,
            swapped,
        }
    }
    pub unsafe fn file(stream: *mut c_void, len: u64, swapped: bool) -> Option<Self> {
        extern "C" {
            fn fileno(file: *mut c_void) -> RawFd;
            fn fflush(file: *mut c_void) -> i32;
        }
        if stream.is_null() {
            return None;
        }
        // A caller may just have populated a tmpfile through stdio.
        if fflush(stream) != 0 {
            return None;
        }
        let fd = fileno(stream);
        if fd < 0 {
            return None;
        }
        let file = File::from(BorrowedFd::borrow_raw(fd).try_clone_to_owned().ok()?);
        Some(Self::from_file(file, len, swapped))
    }
    pub fn from_file(file: File, len: u64, swapped: bool) -> Self {
        let pages = (0..16).map(|_| None).collect();
        Self {
            source: Source::File(file, RefCell::new(pages)),
            origin: 0,
            len,
            swapped,
        }
    }
    // Normalize slice-relative offsets without reading a universal binary into memory.
    pub fn window(&self, offset: u64, len: u64) -> Option<Image<'_>> {
        if !self.fits(offset, len) {
            return None;
        }
        match &self.source {
            Source::Memory(data) => Some(Image::memory(
                &data[offset as usize..(offset + len) as usize],
                self.swapped,
            )),
            Source::File(file, _) => {
                let mut window = Image::from_file(file.try_clone().ok()?, len, self.swapped);
                window.origin = self.origin.checked_add(offset)?;
                Some(window)
            }
        }
    }
    pub fn fits(&self, offset: u64, len: u64) -> bool {
        offset <= self.len && len <= self.len - offset
    }
    pub fn with_bytes<T>(&self, off: u64, len: usize, f: impl FnOnce(&[u8]) -> T) -> Option<T> {
        if !self.fits(off, len as u64) {
            return None;
        }
        match &self.source {
            Source::Memory(data) => Some(f(&data[off as usize..off as usize + len])),
            Source::File(file, cache) => {
                let start = off / PAGE as u64 * PAGE as u64;
                let within = (off - start) as usize;
                if within + len > PAGE {
                    let mut data = vec![0; len];
                    file.read_exact_at(&mut data, self.origin.checked_add(off)?)
                        .ok()?;
                    return Some(f(&data));
                }
                let mut entries = cache.borrow_mut();
                let index = (start / PAGE as u64 % entries.len() as u64) as usize;
                let slot = &mut entries[index];
                if slot.as_ref().map(|p| p.start) != Some(start) {
                    let mut bytes = slot.take().map(|p| p.bytes).unwrap_or_default();
                    bytes.resize((self.len - start).min(PAGE as u64) as usize, 0);
                    file.read_exact_at(&mut bytes, self.origin.checked_add(start)?)
                        .ok()?;
                    *slot = Some(Page { start, bytes });
                }
                Some(f(&slot.as_ref()?.bytes[within..within + len]))
            }
        }
    }
    pub fn u16(&self, off: u64) -> Option<u16> {
        self.with_bytes(off, 2, |b| {
            if self.swapped {
                u16::from_be_bytes([b[0], b[1]])
            } else {
                u16::from_le_bytes([b[0], b[1]])
            }
        })
    }
    pub fn u32(&self, off: u64) -> Option<u32> {
        self.with_bytes(off, 4, |b| {
            if self.swapped {
                u32::from_be_bytes(b.try_into().unwrap())
            } else {
                u32::from_le_bytes(b.try_into().unwrap())
            }
        })
    }
    pub fn u64(&self, off: u64) -> Option<u64> {
        self.with_bytes(off, 8, |b| {
            if self.swapped {
                u64::from_be_bytes(b.try_into().unwrap())
            } else {
                u64::from_le_bytes(b.try_into().unwrap())
            }
        })
    }
    pub fn relative(&self, off: u64) -> Option<u64> {
        let delta = self.u32(off)? as i32;
        if delta == 0 {
            return None;
        }
        off.checked_add_signed(delta as i64)
            .filter(|p| *p < self.len)
    }
    pub fn name(&self, off: u64) -> Option<String> {
        let len = self.len.checked_sub(off)?.min(512) as usize;
        self.with_bytes(off, len, |b| {
            let end = b.iter().position(|&c| c == 0).unwrap_or(b.len().min(511));
            (end != 0).then(|| String::from_utf8_lossy(&b[..end]).into_owned())
        })?
    }
}

pub(super) fn fixed<const N: usize>(s: &str) -> [c_char; N] {
    let mut out = [0; N];
    for (d, &b) in out.iter_mut().take(N.saturating_sub(1)).zip(s.as_bytes()) {
        *d = b as c_char;
    }
    out
}
pub(super) fn section_name(name: &[c_char], expected: &[u8]) -> bool {
    let len = name.iter().position(|&x| x == 0).unwrap_or(name.len());
    len == expected.len() && name.iter().zip(expected).all(|(&a, &b)| a as u8 == b)
}
