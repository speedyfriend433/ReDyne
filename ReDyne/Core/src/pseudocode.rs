//! Register-level pseudocode. Unknown instructions retain their original assembly.
use crate::abi::*;
use crate::decoder::{field, put};
use std::collections::HashSet;
use std::ffi::{c_char, CStr, CString};
use std::fmt::{self, Write};
use std::ptr;
#[path = "pseudocode/native.rs"]
mod native;

#[derive(Clone)]
enum Expr {
    Integer(u64),
    Float(f64),
    Name(String),
    Binary(Operator, Box<Expr>, Box<Expr>),
    Unary(Operator, Box<Expr>),
    Memory(i32, Box<Expr>, Option<Box<Expr>>),
    Call(String, Vec<Expr>),
    Cast(String, Box<Expr>),
    Select(Box<Expr>, Box<Expr>, Box<Expr>),
}
const OPS: [&str; 21] = [
    "+", "-", "*", "/", "%", "<<", ">>", "&", "|", "^", "==", "!=", "<", "<=", ">", ">=", "&&",
    "||", "-", "~", "!",
];
fn symbol(op: Operator) -> &'static str {
    OPS.get(op as usize).copied().unwrap_or("?")
}
impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Integer(n) => write!(f, "0x{n:x}"),
            Self::Float(n) => write!(f, "{n}"),
            Self::Name(s) => f.write_str(s),
            Self::Binary(op, a, b) => write!(f, "({a} {} {b})", symbol(*op)),
            Self::Unary(op, a) => write!(f, "{}({a})", symbol(*op)),
            Self::Memory(size, base, off) => {
                write!(f, "*(uint{}_t *)((uint8_t *){base}", size.saturating_mul(8))?;
                if let Some(off) = off {
                    write!(f, " + {off}")?;
                }
                f.write_char(')')
            }
            Self::Call(name, args) => {
                write!(f, "{name}(")?;
                if args.is_empty() {
                    f.write_str("/* arguments unresolved */")?;
                }
                for (n, arg) in args.iter().enumerate() {
                    if n != 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{arg}")?;
                }
                f.write_char(')')
            }
            Self::Cast(t, e) => write!(f, "({t})({e})"),
            Self::Select(c, a, b) => write!(f, "({c} ? {a} : {b})"),
        }
    }
}
fn named(s: &str) -> Expr {
    Expr::Name(s.to_owned())
}
fn number(s: &str) -> Option<u64> {
    let s = s.trim().trim_start_matches('#');
    let negative = s.starts_with('-');
    let s = s
        .strip_prefix('-')
        .or_else(|| s.strip_prefix('+'))
        .unwrap_or(s);
    let n = if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u64::from_str_radix(hex, 16).ok()?
    } else {
        s.parse().ok()?
    };
    Some(if negative { 0u64.wrapping_sub(n) } else { n })
}
fn operand(s: &str) -> Expr {
    if s.starts_with('#') {
        if let Some(n) = number(s) {
            return Expr::Integer(n);
        }
    }
    if s.eq_ignore_ascii_case("xzr") || s.eq_ignore_ascii_case("wzr") {
        Expr::Integer(0)
    } else {
        named(s)
    }
}
fn binary_op(m: &str) -> Option<Operator> {
    Some(match m {
        "add" | "adds" => OP_ADD,
        "sub" | "subs" => OP_SUB,
        "mul" | "smull" | "umull" => OP_MUL,
        "sdiv" | "udiv" => OP_DIV,
        "and" => OP_AND,
        "orr" => OP_OR,
        "eor" => OP_XOR,
        "lsl" => OP_SHL,
        "lsr" | "asr" | "ror" => OP_SHR,
        _ => return None,
    })
}
fn build_expr(inst: &PseudocodeInstruction, ctx: Option<&PseudocodeContext>) -> Expr {
    let mn = field(&inst.mnemonic);
    let m = mn.to_ascii_lowercase();
    let args: Vec<_> = field(&inst.operands).split(',').map(str::trim).collect();
    if let Some(op) = binary_op(&m) {
        if let [_, a, b, ..] = args.as_slice() {
            return Expr::Binary(op, operand(a).into(), operand(b).into());
        }
    }
    let cond = |s: &str| {
        if let Some(c) = ctx.filter(|c| c.has_pending_cmp) {
            let cmp = match s.to_ascii_lowercase().as_str() {
                "eq" => "==",
                "ne" => "!=",
                "lt" => "<",
                "gt" => ">",
                "le" => "<=",
                "ge" => ">=",
                _ => "?",
            };
            format!(
                "({} {cmp} {})",
                field(&c.last_cmp_left),
                field(&c.last_cmp_right)
            )
        } else {
            format!("{s}_cond")
        }
    };
    match (m.as_str(), args.as_slice()) {
        ("mov", [_, a]) => operand(a),
        ("movz" | "movn" | "movk", _) => wide_move(&m, &args)
            .unwrap_or_else(|| named(&format!("__asm__(\"{mn} {}\")", field(&inst.operands)))),
        ("neg" | "mvn", [_, a, ..]) => {
            Expr::Unary(if m == "neg" { OP_NEG } else { OP_NOT }, operand(a).into())
        }
        ("csel", [_, a, b, c]) => {
            Expr::Select(named(&cond(c)).into(), operand(a).into(), operand(b).into())
        }
        ("cset" | "csinc", [_, c, ..]) => Expr::Name(if ctx.is_some_and(|c| c.has_pending_cmp) {
            format!("{} ? 1 : 0", cond(c))
        } else {
            format!("{c}_bool")
        }),
        ("bl" | "blr", [a, ..]) => Expr::Call(
            if a.is_empty() {
                format!("FUN_{:08x}", inst.address)
            } else {
                a.trim_start_matches('_').to_string()
            },
            Vec::new(),
        ),
        (m, [_, base, rest @ ..]) if m.starts_with("ldr") || m.starts_with("str") => {
            let size = match m.as_bytes().get(3) {
                Some(b'b') => 1,
                Some(b'h') => 2,
                Some(b'w') => 4,
                _ => 8,
            };
            Expr::Memory(
                size,
                named(base.trim_matches(['[', ']'])).into(),
                rest.first()
                    .and_then(|s| number(s.trim_end_matches(']')))
                    .map(|n| Box::new(Expr::Integer(n))),
            )
        }
        _ => Expr::Call(format!("__{mn}"), Vec::new()),
    }
}
#[derive(Clone)]
struct Line {
    addr: u64,
    kind: Kind,
}
#[derive(Clone)]
enum Kind {
    Assign(String, Expr),
    Return(Option<Expr>),
    Call(Expr),
    Label(String),
    Goto(String),
    If(Expr, Vec<Line>, Vec<Line>),
    Loop(bool, Expr, Vec<Line>),
    Break,
    Continue,
    Unknown(u32),
}
fn plain(l: &Line) -> bool {
    matches!(l.kind, Kind::Assign(..) | Kind::Call(..))
}
fn goto_destination(line: &Line) -> Option<&str> {
    if let Kind::If(_, then, other) = &line.kind {
        if other.is_empty() && then.len() == 1 {
            if let Kind::Goto(s) = &then[0].kind {
                return Some(s);
            }
        }
    }
    None
}
fn structure(lines: Vec<Line>) -> Vec<Line> {
    let mut folded: Vec<Line> = Vec::with_capacity(lines.len());
    let mut barrier: Option<usize> = None;
    for mut l in lines {
        if let (Some(target), Some(i)) = (goto_destination(&l), barrier) {
            if matches!(&folded[i], Line{kind:Kind::Label(s),..} if s==target) {
                let body = folded.split_off(i + 1);
                l.addr = folded[i].addr;
                if let Kind::If(c, _, _) = l.kind {
                    l.kind = Kind::Loop(true, c, body);
                }
            }
        }
        if !plain(&l) {
            barrier = Some(folded.len());
        }
        folded.push(l);
    }
    let mut result = Vec::with_capacity(folded.len());
    let mut iter = folded.into_iter().peekable();
    while let Some(mut l) = iter.next() {
        if let Some(target) = goto_destination(&l) {
            let mut body = Vec::new();
            while iter.peek().is_some_and(plain) {
                body.push(iter.next().unwrap());
            }
            if matches!(iter.peek(),Some(Line{kind:Kind::Label(s),..}) if s==target) {
                if let Kind::If(c, _, _) = l.kind {
                    l.kind = Kind::If(Expr::Unary(OP_LNOT, c.into()), body, vec![]);
                }
                result.push(l);
            } else {
                result.push(l);
                result.extend(body);
            }
        } else {
            result.push(l);
        }
    }
    result
}
fn conditional(m: &str) -> bool {
    m.starts_with("b.") || matches!(m, "cbz" | "cbnz" | "tbz" | "tbnz")
}
fn target(inst: &PseudocodeInstruction) -> Option<u64> {
    let raw = field(&inst.operands)
        .rsplit(',')
        .next()?
        .trim()
        .trim_start_matches('#');
    if raw
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("lab_") || s.eq_ignore_ascii_case("loc_"))
    {
        return u64::from_str_radix(&raw[4..], 16).ok();
    }
    if raw.starts_with("0x") || raw.starts_with("0X") {
        number(raw)
    } else {
        number(raw).map(|n| inst.address.wrapping_add(n))
    }
}
fn condition(m: &str, ops: &[&str]) -> Expr {
    if m.starts_with("cb") {
        return Expr::Name(format!(
            "{} {} 0",
            ops.first().unwrap_or(&"?"),
            if m == "cbz" { "==" } else { "!=" }
        ));
    }
    if m.starts_with("tb") {
        return Expr::Name(format!(
            "({} & (1ULL << {})) {} 0",
            ops.first().unwrap_or(&"?"),
            ops.get(1).and_then(|s| number(s)).unwrap_or(0),
            if m == "tbz" { "==" } else { "!=" }
        ));
    }
    Expr::Name(format!("condition_{}(nzcv)", m.get(2..).unwrap_or("?")))
}
fn wide_move(m: &str, args: &[&str]) -> Option<Expr> {
    let (&dest, rest) = args.split_first()?;
    let width = match dest.as_bytes().first()?.to_ascii_lowercase() {
        b'w' => 32,
        b'x' => 64,
        _ => return None,
    };
    let (&imm, shift) = rest.split_first()?;
    let shift = match shift {
        [] => 0,
        [s] => {
            let (op, v) = s.split_once(' ')?;
            if !op.eq_ignore_ascii_case("lsl") {
                return None;
            }
            number(v)?
        }
        _ => return None,
    };
    let imm = number(imm)?;
    if imm > 0xffff || shift >= width || shift % 16 != 0 {
        return None;
    }
    let value = imm << shift;
    let mask = if width == 32 {
        u32::MAX as u64
    } else {
        u64::MAX
    };
    let expr = match m {
        "movz" => Expr::Integer(value),
        "movn" => Expr::Integer(!value & mask),
        "movk" => Expr::Name(format!(
            "(({dest} & {:#x}ULL) | {value:#x})",
            mask & !(0xffff << shift)
        )),
        _ => return None,
    };
    Some(expr)
}
fn lift(inst: &PseudocodeInstruction, labels: &HashSet<u64>) -> Option<Kind> {
    let mn = field(&inst.mnemonic);
    let m = mn.to_ascii_lowercase();
    let raw = field(&inst.operands);
    let args: Vec<_> = raw.split(',').map(str::trim).collect();
    if m == "b" || conditional(&m) {
        if let Some(dest) = target(inst).filter(|a| labels.contains(a)) {
            let go = Kind::Goto(format!("LAB_{dest:08x}"));
            return Some(if m == "b" {
                go
            } else {
                let c = if m.starts_with("b.") {
                    condition(mn, &args)
                } else {
                    condition(&m, &args)
                };
                Kind::If(
                    c,
                    vec![Line {
                        addr: inst.address,
                        kind: go,
                    }],
                    vec![],
                )
            });
        }
        return Some(Kind::Call(Expr::Name(format!("__branch(\"{mn} {raw}\")"))));
    }
    if matches!(m.as_str(), "movz" | "movn" | "movk") {
        if let Some(expr) = wide_move(&m, &args) {
            return Some(Kind::Assign(args[0].into(), expr));
        }
    }
    match (m.as_str(), args.as_slice()) {
        ("nop", _) => None,
        ("ret" | "retaa" | "retab", _) => Some(Kind::Return(Some(named("x0")))),
        ("cmp" | "tst" | "cmn", [a, b]) => Some(Kind::Assign(
            "nzcv".into(),
            Expr::Name(format!("flags_{mn}({a}, {})", b.trim_start_matches('#'))),
        )),
        ("bl" | "blr", _) => Some(Kind::Assign("x0".into(), build_expr(inst, None))),
        ("mov", [dest, _]) => Some(Kind::Assign(dest.to_string(), build_expr(inst, None))),
        ("add" | "sub" | "mul" | "and" | "orr" | "eor" | "lsl" | "lsr", [dest, _, b])
            if !b.contains(char::is_whitespace) =>
        {
            Some(Kind::Assign(dest.to_string(), build_expr(inst, None)))
        }
        ("ldr" | "ldrb" | "ldrh" | "str" | "strb" | "strh", [dest, ..])
            if raw.ends_with(']') && dest.starts_with(['x', 'w', 'X', 'W']) =>
        {
            if let Some((_, memory)) = raw.split_once('[') {
                let mut parts = memory.trim_end_matches(']').split(',').map(str::trim);
                let base = parts.next().unwrap_or("");
                let off = parts.next().unwrap_or("0").trim_start_matches('#');
                if parts.next().is_none() && number(off).is_some() {
                    let bits = if m.ends_with('b') {
                        8
                    } else if m.ends_with('h') {
                        16
                    } else if dest.to_ascii_lowercase().starts_with('w') {
                        32
                    } else {
                        64
                    };
                    let deref = format!("*(uint{bits}_t *)((uint8_t *){base} + ({off}))");
                    return Some(if m.starts_with('s') {
                        Kind::Assign(deref, operand(dest))
                    } else {
                        Kind::Assign(dest.to_string(), Expr::Name(deref))
                    });
                }
            }
            Some(Kind::Call(Expr::Name(format!("__asm__(\"{mn} {raw}\")"))))
        }
        _ => Some(Kind::Call(Expr::Name(format!("__asm__(\"{mn} {raw}\")")))),
    }
}
struct Analysis {
    lines: Vec<Line>,
    blocks: i32,
    conditionals: i32,
    loops: i32,
    registers_written: i32,
}
fn analyze(ins: &[PseudocodeInstruction], fold: bool) -> Option<Analysis> {
    if ins.is_empty()
        || ins.len() >= i32::MAX as usize
        || ins.windows(2).any(|p| p[0].address >= p[1].address)
    {
        return None;
    }
    let mut labels = HashSet::new();
    let mut loops = HashSet::new();
    let mut leaders = vec![false; ins.len()];
    leaders[0] = true;
    let mut conditionals = 0;
    for (n, i) in ins.iter().enumerate() {
        let m = field(&i.mnemonic).to_ascii_lowercase();
        let cond = conditional(&m);
        if cond {
            conditionals += 1;
        }
        if cond || m == "b" {
            if let Some(t) = target(i) {
                if let Ok(pos) = ins.binary_search_by_key(&t, |i| i.address) {
                    labels.insert(t);
                    leaders[pos] = true;
                    if pos <= n {
                        loops.insert(pos);
                    }
                }
            }
        }
        if n + 1 < ins.len()
            && (cond || matches!(m.as_str(), "b" | "br" | "ret" | "retaa" | "retab"))
        {
            leaders[n + 1] = true;
        }
    }
    let mut registers = HashSet::new();
    let mut lines = Vec::with_capacity(ins.len());
    for i in ins {
        if labels.contains(&i.address) {
            lines.push(Line {
                addr: i.address,
                kind: Kind::Label(format!("LAB_{:08x}", i.address)),
            });
        }
        if let Some(kind) = lift(i, &labels) {
            if let Kind::Assign(dest, _) = &kind {
                let d = dest.as_bytes();
                if d.len() >= 2 && matches!(d[0].to_ascii_lowercase(), b'x' | b'w') {
                    if let Ok(n @ 0..=30) = dest[1..].parse::<u8>() {
                        registers.insert(n);
                    }
                }
            }
            lines.push(Line {
                addr: i.address,
                kind,
            });
        }
    }
    Some(Analysis {
        lines: if fold { structure(lines) } else { lines },
        blocks: leaders.into_iter().filter(|l| *l).count() as i32,
        conditionals,
        loops: loops.len() as i32,
        registers_written: registers.len() as i32,
    })
}
fn render(out: &mut String, lines: &[Line], indent: usize, addresses: bool) {
    for l in lines {
        if let Kind::Label(label) = &l.kind {
            let _ = writeln!(out, "{label}:;");
            continue;
        }
        if addresses {
            let _ = writeln!(out, "{:indent$}// 0x{:x}", "", l.addr);
        }
        let _ = write!(out, "{:indent$}", "");
        match &l.kind {
            Kind::Assign(dest, e) => {
                let _ = writeln!(out, "{dest} = {e};");
            }
            Kind::Return(Some(e)) => {
                let _ = writeln!(out, "return {e};");
            }
            Kind::Return(None) => out.push_str("return;\n"),
            Kind::Call(e) => {
                let _ = writeln!(out, "{e};");
            }
            Kind::Goto(label) => {
                let _ = writeln!(out, "goto {label};");
            }
            Kind::If(cond, yes, no) => {
                let _ = writeln!(out, "if ({cond}) {{");
                render(out, yes, indent + 4, false);
                if !no.is_empty() {
                    let _ = writeln!(out, "{:indent$}}} else {{", "");
                    render(out, no, indent + 4, false);
                }
                let _ = writeln!(out, "{:indent$}}}", "");
            }
            Kind::Loop(do_while, c, body) => {
                if *do_while {
                    out.push_str("do {\n");
                } else {
                    let _ = writeln!(out, "while ({c}) {{");
                }
                render(out, body, indent + 4, false);
                let _ = write!(out, "{:indent$}}}", "");
                if *do_while {
                    let _ = write!(out, " while ({c});");
                }
                out.push('\n');
            }
            Kind::Break => out.push_str("break;\n"),
            Kind::Continue => out.push_str("continue;\n"),
            Kind::Unknown(k) => {
                let _ = writeln!(out, "/* unsupported IR statement {k} */");
            }
            Kind::Label(_) => unreachable!(),
        }
    }
}
fn highlights(text: &str) -> Vec<SyntaxHighlight> {
    let bytes = text.as_bytes();
    let mut pos = 0;
    let mut result = vec![];
    while pos < bytes.len() {
        let start = pos;
        let b = bytes[pos];
        pos += 1;
        if !b.is_ascii_alphanumeric() && b != b'_' {
            continue;
        }
        while pos < bytes.len() && (bytes[pos].is_ascii_alphanumeric() || bytes[pos] == b'_') {
            pos += 1;
        }
        let word = &text[start..pos];
        let kind = match word {
            "if" | "else" | "while" | "for" | "do" | "switch" | "case" | "break" | "continue"
            | "return" | "goto" | "default" => HIGHLIGHT_KEYWORD,
            "void" | "int" | "uint" | "float" | "double" | "char" | "bool" | "uint8_t"
            | "uint16_t" | "uint32_t" | "uint64_t" | "int8_t" | "int16_t" | "int32_t"
            | "int64_t" => HIGHLIGHT_TYPE,
            "sp" | "pc" | "fp" | "lr" | "xzr" | "wzr" => HIGHLIGHT_REGISTER,
            w if w.starts_with("0x") || w.starts_with("0X") => HIGHLIGHT_CONSTANT,
            w if matches!(b, b'x' | b'w' | b'X' | b'W')
                && w.len() > 1
                && w[1..].bytes().all(|v| v.is_ascii_digit()) =>
            {
                HIGHLIGHT_REGISTER
            }
            _ if bytes[pos..].iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'(') => {
                HIGHLIGHT_FUNCTION
            }
            _ => continue,
        };
        result.push(SyntaxHighlight {
            start: start as i32,
            length: (pos - start) as i32,
            r#type: kind,
        });
    }
    result
}
pub struct Generator {
    instructions: Vec<PseudocodeInstruction>,
    name: Option<String>,
    config: PseudocodeConfig,
    text: CString,
    highlight: Vec<SyntaxHighlight>,
    output: PseudocodeGeneratorOutput,
    failed: bool,
}
#[no_mangle]
pub extern "C" fn pseudocode_generator_create() -> *mut Generator {
    Box::into_raw(Box::new(Generator {
        instructions: vec![],
        name: None,
        config: PseudocodeConfig {
            verbosity_level: 2,
            show_types: 1,
            show_addresses: 0,
            simplify_expressions: 1,
            infer_types: 1,
            use_simple_names: 1,
            max_inlining_depth: 3,
            collapse_constants: 1,
        },
        text: CString::default(),
        highlight: vec![],
        output: Default::default(),
        failed: false,
    }))
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_destroy(g: *mut Generator) {
    if !g.is_null() {
        drop(Box::from_raw(g));
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_set_config(
    g: *mut Generator,
    c: *const PseudocodeConfig,
) {
    if let (Some(g), Some(c)) = (g.as_mut(), c.as_ref()) {
        g.config = *c;
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_add_instruction(
    g: *mut Generator,
    i: *const PseudocodeInstruction,
) {
    if let (Some(g), Some(i)) = (g.as_mut(), i.as_ref()) {
        if g.instructions.try_reserve(1).is_err() {
            g.failed = true;
            return;
        }
        g.instructions.push(*i);
    }
}
/// Append little-endian ARM64 words directly, preserving undecoded words as .long.
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_add_arm64_bytes(
    g: *mut Generator,
    bytes: *const u8,
    size: usize,
    start: u64,
) -> bool {
    let Some(g) = g.as_mut() else { return false };
    if bytes.is_null()
        || size == 0
        || size % 4 != 0
        || size > isize::MAX as usize
        || start.checked_add((size - 4) as u64).is_none()
    {
        return false;
    }
    if g.instructions.try_reserve(size / 4).is_err() {
        return false;
    }
    for (n, word) in std::slice::from_raw_parts(bytes, size)
        .chunks_exact(4)
        .enumerate()
    {
        let raw = u32::from_le_bytes(word.try_into().unwrap());
        let address = start + (n * 4) as u64;
        let (decoded, _) = crate::decoder::decode(raw, address);
        let mut inst = PseudocodeInstruction {
            address,
            raw_bytes: raw,
            mnemonic: decoded.mnemonic,
            ..Default::default()
        };
        crate::decoder::write_operands(
            &decoded,
            &mut crate::decoder::TextField::new(&mut inst.operands),
        );
        g.instructions.push(inst);
    }
    true
}

/// Resolve an exact defined __text symbol, then decode only its machine code.
/// LC_FUNCTION_STARTS also bounds functions whose following neighbor was stripped.
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_add_named_arm64_function(
    g: *mut Generator,
    path: *const c_char,
    symbol: *const c_char,
) -> bool {
    use crate::macho::*;
    use crate::symbols::*;
    use crate::types::section_name;
    if g.is_null() || path.is_null() || symbol.is_null() {
        return false;
    }
    let ctx = macho_open(path, std::ptr::null_mut());
    if ctx.is_null() {
        return false;
    }
    let result = (|| {
        if !macho_parse_header(ctx)
            || (*ctx).header.cputype != 0x0100_000c
            || !macho_parse_load_commands(ctx)
            || macho_extract_segments(ctx) == 0
            || macho_extract_sections(ctx) == 0
        {
            return None;
        }
        let file = &*ctx;
        let (index, section) = crate::ffi::view(file.sections, file.section_count as usize)
            .iter()
            .enumerate()
            .find(|(_, s)| {
                section_name(&s.sectname, b"__text") && section_name(&s.segname, b"__TEXT")
            })?;
        let limit = section.addr.checked_add(section.size)?;
        let table = symbol_table_create(ctx);
        if table.is_null() {
            return None;
        }
        let bounds = (|| {
            if !symbol_table_parse(table) {
                return None;
            }
            let table = &*table;
            let code = || {
                crate::ffi::view(table.symbols, table.symbol_count as usize)
                    .iter()
                    .filter(|s| {
                        !s.is_debug
                            && s.r#type == SYMBOL_TYPE_SECTION
                            && s.section as usize == index + 1
                            && (section.addr..limit).contains(&s.address)
                    })
            };
            let wanted = CStr::from_ptr(symbol).to_bytes();
            if wanted.is_empty() {
                return None;
            }
            let exact = |s: &SymbolInfo| CStr::from_ptr(s.name).to_bytes();
            let start = code()
                .find(|s| exact(s) == wanted)
                .or_else(|| code().find(|s| exact(s).strip_prefix(b"_") == Some(wanted)))?
                .address;
            let mut end = code()
                .map(|s| s.address)
                .filter(|&a| a > start)
                .min()
                .unwrap_or(limit);
            if let Some(starts) = function_starts(file) {
                match starts.binary_search(&start) {
                    Ok(index) => end = starts.get(index + 1).copied().unwrap_or(limit).min(limit),
                    Err(index) => {
                        if let Some(next) = starts.get(index) {
                            end = end.min(*next);
                        }
                    }
                }
            }
            Some((start, end))
        })();
        symbol_table_free(table);
        let (start, end) = bounds?;
        let offset = u64::from(section.offset).checked_add(start - section.addr)?;
        let bytes = read_at(file, offset, usize::try_from(end.checked_sub(start)?).ok()?)?;
        pseudocode_generator_add_arm64_bytes(g, bytes.as_ptr(), bytes.len(), start).then_some(())
    })();
    macho_close(ctx);
    result.is_some()
}

#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_set_function_name(
    g: *mut Generator,
    name: *const *const c_char,
) {
    if let (Some(g), Some(&p)) = (g.as_mut(), name.as_ref()) {
        if !p.is_null() {
            let s = CStr::from_ptr(p).to_string_lossy();
            g.name = (s != "unknown_function").then(|| s.into_owned());
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_generate(g: *mut Generator) -> i32 {
    let Some(g) = g.as_mut() else { return 0 };
    if g.failed {
        return 0;
    }
    let Some(a) = analyze(&g.instructions, g.config.verbosity_level > 0) else {
        return 0;
    };
    let name = g
        .name
        .clone()
        .unwrap_or_else(|| format!("FUN_{:08x}", g.instructions[0].address));
    let mut signature = [0; 256];
    let prefix = if g.config.show_types != 0 {
        "uint64_t "
    } else {
        ""
    };
    put(&mut signature, &format!("{prefix}{name}()"));
    let mut code=format!("// Register-level ARM64 pseudocode. Intrinsics retain unresolved machine semantics.\n{} {{\n",field(&signature));
    render(&mut code, &a.lines, 4, g.config.show_addresses != 0);
    code.push_str("}\n");
    if code.len() > i32::MAX as usize {
        return 0;
    }
    g.highlight = highlights(&code);
    let Ok(text) = CString::new(code) else {
        return 0;
    };
    g.text = text;
    g.output = PseudocodeGeneratorOutput {
        function_signature: signature,
        pseudocode: g.text.as_ptr().cast_mut(),
        instruction_count: g.instructions.len() as i32,
        basic_block_count: a.blocks,
        complexity: a.conditionals + 1,
        conditional_count: a.conditionals,
        loop_count: a.loops,
        variable_count: a.registers_written,
        syntax_highlights: g.highlight.as_mut_ptr(),
        highlight_count: g.highlight.len() as i32,
    };
    1
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generator_get_output(
    g: *mut Generator,
) -> *mut PseudocodeGeneratorOutput {
    g.as_mut()
        .map(|g| ptr::addr_of_mut!(g.output))
        .unwrap_or(ptr::null_mut())
}
