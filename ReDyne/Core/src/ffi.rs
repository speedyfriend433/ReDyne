//! Ownership helpers for length-delimited arrays returned through the C ABI.
use std::ffi::c_char;
use std::{ptr, slice};

pub(crate) fn into_array<T>(values: Vec<T>) -> *mut T {
    if values.is_empty() {
        return ptr::null_mut();
    }
    Box::into_raw(values.into_boxed_slice()) as *mut T
}

/// The pointer and count must come from the same call to `into_array`.
pub(crate) unsafe fn take_array<T>(p: *mut T, count: usize) -> Box<[T]> {
    if p.is_null() {
        return Box::default();
    }
    Box::from_raw(ptr::slice_from_raw_parts_mut(p, count))
}

/// Borrow an array from a live native context for the duration of a call.
pub(crate) unsafe fn view<'a, T>(p: *const T, count: usize) -> &'a [T] {
    if p.is_null() || count == 0 {
        &[]
    } else {
        slice::from_raw_parts(p, count)
    }
}

pub(crate) fn copy_text(dst: &mut [c_char], src: &[u8]) {
    if let Some((last, body)) = dst.split_last_mut() {
        *last = 0;
        let n = body.len().min(src.len());
        for (d, s) in body[..n].iter_mut().zip(src) {
            *d = *s as c_char;
        }
        if n < body.len() {
            body[n] = 0;
        }
    }
}
