//! Parse one complete Objective-C type at a time. Stack offsets follow the
//! encoding, while array lengths and bitfield widths belong to the type.
use crate::types::{c_array, c_string, input};
use std::ffi::c_char;
use std::fmt::Write;
use std::ptr;

struct Encoding<'a>(&'a [u8]);
impl<'a> Encoding<'a> {
    fn take(&mut self) -> Option<u8> {
        let (&b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(b)
    }
    fn eat(&mut self, b: u8) -> bool {
        if self.0.first() == Some(&b) {
            self.0 = &self.0[1..];
            true
        } else {
            false
        }
    }
    fn prefix(&mut self, test: impl Fn(u8) -> bool) -> String {
        let len = self.0.iter().take_while(|&&b| test(b)).count();
        let (part, tail) = self.0.split_at(len);
        self.0 = tail;
        String::from_utf8_lossy(part).into_owned()
    }
    fn decode(&mut self, depth: usize) -> String {
        if depth > 64 {
            self.0 = &[];
            return "unknown_type".into();
        }
        let quals = self.prefix(|c| b"rnNoORV".contains(&c));
        let code = self.take().unwrap_or(0);
        let mut value = match code {
            b'v' => "void",
            b'c' => "char",
            b'C' => "unsigned char",
            b's' => "short",
            b'S' => "unsigned short",
            b'i' => "int",
            b'I' => "unsigned int",
            b'l' => "long",
            b'L' => "unsigned long",
            b'q' => "long long",
            b'Q' => "unsigned long long",
            b'f' => "float",
            b'd' => "double",
            b'D' => "long double",
            b'B' => "BOOL",
            b'*' => "char *",
            b'#' => "Class",
            b':' => "SEL",
            b'@' if self.eat(b'?') => "id /* block */",
            b'@' => "id",
            _ => "unknown_type",
        }
        .to_owned();
        match code {
            b'@' if value == "id" && self.eat(b'"') => {
                let name = self.prefix(|c| c != b'"');
                self.eat(b'"');
                value = if name.starts_with('<') {
                    format!("id{name}")
                } else {
                    format!("{name} *")
                };
            }
            b'^' => {
                let element = self.decode(depth + 1);
                value = if element.contains('[') {
                    format!("void * /* pointer to {element} */")
                } else {
                    format!("{element} *")
                };
            }
            b'[' => {
                let n = self.prefix(|c| c.is_ascii_digit());
                let element = self.decode(depth + 1);
                self.eat(b']');
                value = format!("{element}[{n}]");
            }
            b'{' | b'(' => {
                let (kind, end) = if code == b'{' {
                    ("struct", b'}')
                } else {
                    ("union", b')')
                };
                let name = self.prefix(|c| c != b'=' && c != end);
                if self.eat(b'=') {
                    while !self.0.is_empty() && self.0[0] != end {
                        if self.eat(b'"') {
                            self.prefix(|c| c != b'"');
                            self.eat(b'"');
                        } else {
                            self.decode(depth + 1);
                        }
                    }
                }
                self.eat(end);
                value = format!("{kind} {name}");
            }
            b'b' => {
                let n = self.prefix(|c| c.is_ascii_digit());
                value = format!("unsigned int /* {n} bits */");
            }
            _ => (),
        };
        if quals.contains('r') {
            format!("const {value}")
        } else {
            value
        }
    }
    fn offset(&mut self) {
        if matches!(self.0.first(), Some(b'+' | b'-')) {
            self.take();
        }
        while self.0.first().is_some_and(|c| c.is_ascii_digit()) {
            self.take();
        }
    }
}
fn signature_types(encoding: &str) -> Vec<String> {
    let mut parser = Encoding(encoding.as_bytes());
    let mut result = Vec::new();
    while !parser.0.is_empty() {
        result.push(parser.decode(0));
        parser.offset();
    }
    result
}
pub(super) fn signature(name: &str, ty: &str, class: bool) -> String {
    let types = signature_types(ty);
    let ret = types.first().map(String::as_str).unwrap_or("unknown_type");
    let mut out = format!("{} ({ret})", if class { '+' } else { '-' });
    if !name.contains(':') {
        out.push_str(name);
        return out;
    }
    let mut part = name;
    let mut idx = 0;
    while let Some((label, rest)) = part.split_once(':') {
        let param = types
            .get(idx + 3)
            .map(String::as_str)
            .unwrap_or("unknown_type");
        if idx != 0 {
            out.push(' ');
        }
        let _ = write!(out, "{label}:({param})arg{}", idx + 1);
        idx += 1;
        part = rest;
    }
    out
}
fn property_parts(attributes: &str) -> (String, Vec<String>) {
    let mut encoding = Encoding(attributes.as_bytes());
    let ty = if encoding.eat(b'T') {
        encoding.decode(0)
    } else {
        "unknown_type".into()
    };
    let mut quals = Vec::new();
    for attr in String::from_utf8_lossy(encoding.0).split(',') {
        let q = match attr {
            "R" => "readonly",
            "C" => "copy",
            "&" => "strong",
            "W" => "weak",
            "N" => "nonatomic",
            _ if attr.starts_with('G') => {
                quals.push(format!("getter={}", &attr[1..]));
                continue;
            }
            _ if attr.starts_with('S') => {
                quals.push(format!("setter={}", &attr[1..]));
                continue;
            }
            _ => continue,
        };
        quals.push(q.to_string());
    }
    (ty, quals)
}
pub(super) fn property(name: &str, attributes: &str) -> String {
    property_declaration(name, attributes, false)
}
pub(super) fn property_declaration(name: &str, attributes: &str, class: bool) -> String {
    let (ty, mut quals) = property_parts(attributes);
    if class {
        quals.insert(0, "class".into());
    }
    if quals.is_empty() {
        format!("@property {ty} {name}")
    } else {
        format!("@property ({}) {ty} {name}", quals.join(", "))
    }
}
pub(super) fn ivar(name: &str, encoding: Option<&str>) -> String {
    let ty = encoding
        .map(|s| Encoding(s.as_bytes()).decode(0))
        .unwrap_or_else(|| "id".into());
    match ty.split_once('[') {
        Some((base, dim)) => format!("{base} {name}[{dim}"),
        None => format!("{ty} {name}"),
    }
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_method_signature(
    ty: *const c_char,
    name: *const c_char,
    class: bool,
) -> *mut c_char {
    input(name).map_or(ptr::null_mut(), |n| {
        c_string(&signature(&n, &input(ty).unwrap_or_default(), class))
    })
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_generate_method_signature(
    name: *const c_char,
    ty: *const c_char,
    class: bool,
) -> *mut c_char {
    class_dump_extract_method_signature(ty, name, class)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_property_declaration(
    attr: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    input(name).map_or(ptr::null_mut(), |n| {
        c_string(&property(&n, &input(attr).unwrap_or_default()))
    })
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_generate_property_signature(
    name: *const c_char,
    attr: *const c_char,
) -> *mut c_char {
    class_dump_extract_property_declaration(attr, name)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_ivar_declaration(
    ty: *const c_char,
    name: *const c_char,
) -> *mut c_char {
    input(name).map_or(ptr::null_mut(), |n| {
        c_string(&ivar(&n, input(ty).as_deref()))
    })
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_generate_ivar_signature(
    name: *const c_char,
    ty: *const c_char,
) -> *mut c_char {
    class_dump_extract_ivar_declaration(ty, name)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_decode_type_encoding(ty: *const c_char) -> *mut c_char {
    input(ty).map_or(ptr::null_mut(), |s| {
        c_string(&Encoding(s.as_bytes()).decode(0))
    })
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_decode_method_return_type(ty: *const c_char) -> *mut c_char {
    c_string(&Encoding(input(ty).unwrap_or_default().as_bytes()).decode(0))
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_method_parameters(
    ty: *const c_char,
    n: *mut u32,
) -> *mut *mut c_char {
    let Some(n) = n.as_mut() else {
        return ptr::null_mut();
    };
    let params: Vec<_> = signature_types(&input(ty).unwrap_or_default())
        .into_iter()
        .skip(3)
        .map(|s| c_string(&s))
        .collect();
    *n = params.len() as u32;
    c_array(params)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_extract_property_type(attrs: *const c_char) -> *mut c_char {
    c_string(&property_parts(&input(attrs).unwrap_or_default()).0)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_convert_type_encoding_to_objc(
    ty: *const c_char,
) -> *mut c_char {
    class_dump_decode_type_encoding(ty)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_convert_ivar_type_to_objc(ty: *const c_char) -> *mut c_char {
    class_dump_decode_type_encoding(ty)
}
#[no_mangle]
pub unsafe extern "C" fn class_dump_convert_property_attributes_to_objc(
    attrs: *const c_char,
) -> *mut c_char {
    let Some(s) = input(attrs) else {
        return c_string("id");
    };
    let (ty, quals) = property_parts(&s);
    let qualifier = ["readonly", "copy", "weak"]
        .into_iter()
        .find(|&q| quals.iter().any(|s| s == q))
        .unwrap_or("strong");
    c_string(&format!("nonatomic, {qualifier} {ty}"))
}
