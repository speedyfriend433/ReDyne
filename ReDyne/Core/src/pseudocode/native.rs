//! Marshal the optional low-level C IR API. The app's generator retains its Rust-owned IR.
use super::*;
use crate::ffi::view;
use std::{
    alloc::{handle_alloc_error, Layout},
    ffi::c_void,
    slice,
};
extern "C" {
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

// These arrays, strings and records may be released directly with free() by native clients.
fn array<T: Copy>(items: &[T]) -> *mut T {
    if items.is_empty() {
        return ptr::null_mut();
    }
    let layout = Layout::array::<T>(items.len()).expect("array size exceeds address space");
    unsafe {
        let p = malloc(layout.size()).cast::<T>();
        if p.is_null() {
            handle_alloc_error(layout);
        }
        ptr::copy_nonoverlapping(items.as_ptr(), p, items.len());
        p
    }
}
fn record<T: Copy>(v: T) -> *mut T {
    array(slice::from_ref(&v))
}
fn string(s: &str) -> *mut c_char {
    let mut b = s.as_bytes().to_vec();
    b.push(0);
    array(&b).cast()
}
unsafe fn values<'a, T>(p: *const T, n: i32) -> &'a [T] {
    view(p, n.max(0) as usize)
}
unsafe fn release<T>(p: *mut T) {
    free(p.cast());
}
unsafe fn release_list<T>(p: *mut *mut T, n: i32, mut destroy: impl FnMut(*mut T)) {
    for &v in values(p, n) {
        destroy(v);
    }
    release(p);
}
fn ctype(t: PseudoType, size: i32, name: &str) -> PseudoTypeInfo {
    let mut info = PseudoTypeInfo {
        r#type: t,
        size,
        ..Default::default()
    };
    put(&mut info.name, name);
    info
}
fn pack_expr(expr: &Expr) -> *mut Expression {
    let mut x = Expression::default();
    x.r#type = match expr {
        Expr::Integer(n) => {
            x.anonymous.constant = Expression_anonymous_constant {
                value: *n,
                ..Default::default()
            };
            EXPR_CONSTANT
        }
        Expr::Float(n) => {
            x.anonymous.constant = Expression_anonymous_constant {
                isFloat: true,
                floatValue: *n,
                ..Default::default()
            };
            EXPR_CONSTANT
        }
        Expr::Name(n) => {
            let mut v = Expression_anonymous_variable::default();
            put(&mut v.name, n);
            x.anonymous.variable = v;
            EXPR_VARIABLE
        }
        Expr::Binary(op, a, b) => {
            x.anonymous.binaryOp = Expression_anonymous_binaryOp {
                op: *op,
                left: pack_expr(a),
                right: pack_expr(b),
            };
            EXPR_BINARY_OP
        }
        Expr::Unary(op, a) => {
            x.anonymous.unaryOp = Expression_anonymous_unaryOp {
                op: *op,
                operand: pack_expr(a),
            };
            EXPR_UNARY_OP
        }
        Expr::Memory(size, base, off) => {
            x.anonymous.memAccess = Expression_anonymous_memAccess {
                size: *size,
                base: pack_expr(base),
                offset: off.as_deref().map(pack_expr).unwrap_or(ptr::null_mut()),
            };
            EXPR_MEMORY_ACCESS
        }
        Expr::Call(n, args) => {
            let mut v = Expression_anonymous_call::default();
            put(&mut v.name, n);
            v.args = array(&args.iter().map(pack_expr).collect::<Vec<_>>());
            v.argCount = args.len() as i32;
            x.anonymous.call = v;
            EXPR_FUNCTION_CALL
        }
        Expr::Select(c, a, b) => {
            x.anonymous.ternary = Expression_anonymous_ternary {
                condition: pack_expr(c),
                trueExpr: pack_expr(a),
                falseExpr: pack_expr(b),
            };
            EXPR_TERNARY
        }
        Expr::Cast(t, a) => {
            x.anonymous.cast = Expression_anonymous_cast {
                targetType: record(ctype(TYPE_UNKNOWN, 0, t)),
                expr: pack_expr(a),
            };
            EXPR_CAST
        }
    };
    record(x)
}
unsafe fn unpack_expr(p: *const Expression) -> Expr {
    let Some(x) = p.as_ref() else {
        return named("unknown_value");
    };
    let u = &x.anonymous;
    match x.r#type {
        EXPR_CONSTANT if u.constant.isFloat => Expr::Float(u.constant.floatValue),
        EXPR_CONSTANT => Expr::Integer(u.constant.value),
        EXPR_VARIABLE => named(field(&u.variable.name)),
        EXPR_BINARY_OP => Expr::Binary(
            u.binaryOp.op,
            unpack_expr(u.binaryOp.left).into(),
            unpack_expr(u.binaryOp.right).into(),
        ),
        EXPR_UNARY_OP => Expr::Unary(u.unaryOp.op, unpack_expr(u.unaryOp.operand).into()),
        EXPR_MEMORY_ACCESS => Expr::Memory(
            u.memAccess.size,
            unpack_expr(u.memAccess.base).into(),
            u.memAccess
                .offset
                .as_ref()
                .map(|o| Box::new(unpack_expr(o))),
        ),
        EXPR_FUNCTION_CALL => Expr::Call(
            field(&u.call.name).into(),
            values(u.call.args, u.call.argCount)
                .iter()
                .map(|&p| unpack_expr(p))
                .collect(),
        ),
        EXPR_CAST => Expr::Cast(
            u.cast
                .targetType
                .as_ref()
                .map(|t| field(&t.name))
                .unwrap_or("unknown_type")
                .into(),
            unpack_expr(u.cast.expr).into(),
        ),
        EXPR_TERNARY => Expr::Select(
            unpack_expr(u.ternary.condition).into(),
            unpack_expr(u.ternary.trueExpr).into(),
            unpack_expr(u.ternary.falseExpr).into(),
        ),
        _ => named("unknown_value"),
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_free_expression(p: *mut Expression) {
    let Some(x) = p.as_ref() else { return };
    let u = &x.anonymous;
    match x.r#type {
        EXPR_BINARY_OP => {
            pseudocode_free_expression(u.binaryOp.left);
            pseudocode_free_expression(u.binaryOp.right);
        }
        EXPR_UNARY_OP => pseudocode_free_expression(u.unaryOp.operand),
        EXPR_MEMORY_ACCESS => {
            pseudocode_free_expression(u.memAccess.base);
            pseudocode_free_expression(u.memAccess.offset);
        }
        EXPR_FUNCTION_CALL => release_list(u.call.args, u.call.argCount, |v| {
            pseudocode_free_expression(v)
        }),
        EXPR_CAST => {
            pseudocode_free_expression(u.cast.expr);
            release(u.cast.targetType);
        }
        EXPR_TERNARY => {
            for e in [u.ternary.condition, u.ternary.trueExpr, u.ternary.falseExpr] {
                pseudocode_free_expression(e);
            }
        }
        _ => (),
    }
    release(x.dataType);
    release(p);
}
fn pack_lines(lines: &[Line]) -> *mut *mut Statement {
    array(
        &lines
            .iter()
            .enumerate()
            .map(|(n, l)| pack_line(l, n))
            .collect::<Vec<_>>(),
    )
}
fn pack_line(l: &Line, n: usize) -> *mut Statement {
    let mut s = Statement {
        address: l.addr,
        lineNumber: (n + 1) as i32,
        ..Default::default()
    };
    s.r#type = match &l.kind {
        Kind::Assign(name, e) => {
            let mut a = Statement_anonymous_assignment::default();
            put(&mut a.varName, name);
            a.value = pack_expr(e);
            s.anonymous.assignment = a;
            STMT_ASSIGNMENT
        }
        Kind::Return(e) => {
            s.anonymous.returnStmt = Statement_anonymous_returnStmt {
                value: e.as_ref().map(pack_expr).unwrap_or(ptr::null_mut()),
            };
            STMT_RETURN
        }
        Kind::Call(e) => {
            s.anonymous.callStmt = Statement_anonymous_callStmt { call: pack_expr(e) };
            STMT_CALL
        }
        Kind::Goto(name) | Kind::Label(name) => {
            let mut lab = Statement_anonymous_gotoLabel::default();
            put(&mut lab.label, name);
            s.anonymous.gotoLabel = lab;
            if matches!(l.kind, Kind::Goto(_)) {
                STMT_GOTO
            } else {
                STMT_LABEL
            }
        }
        Kind::If(c, yes, no) => {
            s.anonymous.ifStmt = Statement_anonymous_ifStmt {
                condition: pack_expr(c),
                thenBlock: pack_lines(yes),
                thenCount: yes.len() as i32,
                elseBlock: pack_lines(no),
                elseCount: no.len() as i32,
            };
            STMT_IF
        }
        Kind::Loop(do_while, c, body) => {
            s.anonymous.whileStmt = Statement_anonymous_whileStmt {
                condition: pack_expr(c),
                body: pack_lines(body),
                bodyCount: body.len() as i32,
            };
            if *do_while {
                STMT_DO_WHILE
            } else {
                STMT_WHILE
            }
        }
        Kind::Break => STMT_BREAK,
        Kind::Continue => STMT_CONTINUE,
        Kind::Unknown(t) => *t,
    };
    record(s)
}
unsafe fn unpack_lines(p: *const *mut Statement, n: i32) -> Vec<Line> {
    values(p, n)
        .iter()
        .filter_map(|&p| {
            let s = p.as_ref()?;
            let u = &s.anonymous;
            let kind = match s.r#type {
                STMT_ASSIGNMENT => Kind::Assign(
                    field(&u.assignment.varName).into(),
                    unpack_expr(u.assignment.value),
                ),
                STMT_CALL => Kind::Call(unpack_expr(u.callStmt.call)),
                STMT_RETURN => Kind::Return(u.returnStmt.value.as_ref().map(|v| unpack_expr(v))),
                STMT_GOTO => Kind::Goto(field(&u.gotoLabel.label).into()),
                STMT_LABEL => Kind::Label(field(&u.gotoLabel.label).into()),
                STMT_IF => Kind::If(
                    unpack_expr(u.ifStmt.condition),
                    unpack_lines(u.ifStmt.thenBlock, u.ifStmt.thenCount),
                    unpack_lines(u.ifStmt.elseBlock, u.ifStmt.elseCount),
                ),
                STMT_WHILE | STMT_DO_WHILE => Kind::Loop(
                    s.r#type == STMT_DO_WHILE,
                    unpack_expr(u.whileStmt.condition),
                    unpack_lines(u.whileStmt.body, u.whileStmt.bodyCount),
                ),
                STMT_BREAK => Kind::Break,
                STMT_CONTINUE => Kind::Continue,
                t => Kind::Unknown(t),
            };
            Some(Line {
                addr: s.address,
                kind,
            })
        })
        .collect()
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_free_statement(p: *mut Statement) {
    let Some(s) = p.as_ref() else { return };
    let u = &s.anonymous;
    let body = |p, n| release_list(p, n, |v| pseudocode_free_statement(v));
    match s.r#type {
        STMT_ASSIGNMENT => pseudocode_free_expression(u.assignment.value),
        STMT_CALL => pseudocode_free_expression(u.callStmt.call),
        STMT_RETURN => pseudocode_free_expression(u.returnStmt.value),
        STMT_IF => {
            pseudocode_free_expression(u.ifStmt.condition);
            body(u.ifStmt.thenBlock, u.ifStmt.thenCount);
            body(u.ifStmt.elseBlock, u.ifStmt.elseCount);
        }
        STMT_WHILE | STMT_DO_WHILE => {
            pseudocode_free_expression(u.whileStmt.condition);
            body(u.whileStmt.body, u.whileStmt.bodyCount);
        }
        STMT_FOR => {
            pseudocode_free_statement(u.forStmt.init);
            pseudocode_free_expression(u.forStmt.condition);
            pseudocode_free_statement(u.forStmt.update);
            body(u.forStmt.body, u.forStmt.bodyCount);
        }
        STMT_CASE => body(u.caseStmt.body, u.caseStmt.bodyCount),
        STMT_BLOCK => body(u.block.statements, u.block.count),
        STMT_SWITCH => {
            pseudocode_free_expression(u.switchStmt.expr);
            body(u.switchStmt.cases, u.switchStmt.caseCount);
        }
        _ => (),
    }
    release(p);
}
#[no_mangle]
pub extern "C" fn pseudocode_create_context() -> *mut PseudocodeContext {
    record(PseudocodeContext {
        generateComments: true,
        simplifyExpressions: true,
        reconstructLoops: true,
        useTypeCasting: true,
        indentSize: 4,
        ..Default::default()
    })
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_free_context(p: *mut PseudocodeContext) {
    if let Some(c) = p.as_ref() {
        release_list(c.functions, c.functionCount, |f| {
            pseudocode_free_function(f)
        });
        release_list(c.typeCache, c.typeCacheSize, |p| release(p));
        release_list(c.symbolNames, c.symbolCount, |p| release(p));
        release(c.symbolAddresses);
        release(p);
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_build_expression(
    c: *mut PseudocodeContext,
    i: *const PseudocodeInstruction,
) -> *mut Expression {
    match (c.as_ref(), i.as_ref()) {
        (Some(c), Some(i)) => pack_expr(&build_expr(i, Some(c))),
        _ => ptr::null_mut(),
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_format_expression(x: *const Expression) -> *mut c_char {
    string(&unpack_expr(x).to_string())
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_format_type(t: *const PseudoTypeInfo) -> *mut c_char {
    t.as_ref()
        .map(|t| {
            string(&format!(
                "{}{}",
                field(&t.name),
                "*".repeat(t.pointerLevel.clamp(0, 256) as usize)
            ))
        })
        .unwrap_or_else(|| string("void"))
}
fn infer(e: &Expr) -> PseudoTypeInfo {
    match e {
        Expr::Integer(n) if *n <= u8::MAX as u64 => ctype(TYPE_UINT8, 1, "uint8_t"),
        Expr::Integer(n) if *n <= u16::MAX as u64 => ctype(TYPE_UINT16, 2, "uint16_t"),
        Expr::Integer(n) if *n <= u32::MAX as u64 => ctype(TYPE_UINT32, 4, "uint32_t"),
        Expr::Integer(_) | Expr::Name(_) => ctype(TYPE_UINT64, 8, "uint64_t"),
        Expr::Memory(..) => {
            let mut t = ctype(TYPE_POINTER, 8, "void*");
            t.pointerLevel = 1;
            t
        }
        Expr::Binary(_, a, b) => {
            let a = infer(a);
            let b = infer(b);
            if a.size >= b.size {
                a
            } else {
                b
            }
        }
        Expr::Float(_) => ctype(TYPE_FLOAT64, 8, "double"),
        _ => ctype(TYPE_UNKNOWN, 0, "unknown"),
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_infer_type(
    _c: *mut PseudocodeContext,
    x: *const Expression,
) -> *mut PseudoTypeInfo {
    if x.is_null() {
        ptr::null_mut()
    } else {
        record(infer(&unpack_expr(x)))
    }
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_reconstruct_control_flow(
    c: *mut PseudocodeContext,
    i: *const PseudocodeInstruction,
    n: i32,
    out: *mut i32,
) -> *mut *mut Statement {
    let Some(out) = out.as_mut() else {
        return ptr::null_mut();
    };
    *out = 0;
    let Some(c) = c.as_ref() else {
        return ptr::null_mut();
    };
    let Some(a) = analyze(values(i, n), c.reconstructLoops) else {
        return ptr::null_mut();
    };
    *out = a.lines.len() as i32;
    pack_lines(&a.lines)
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generate_function(
    c: *mut PseudocodeContext,
    i: *const PseudocodeInstruction,
    n: i32,
    start: u64,
) -> *mut PseudoFunction {
    let Some(c) = c.as_ref() else {
        return ptr::null_mut();
    };
    let ins = values(i, n);
    let Some(a) = analyze(ins, c.reconstructLoops) else {
        return ptr::null_mut();
    };
    let mut f = PseudoFunction {
        address: start,
        size: ins[n as usize - 1]
            .address
            .saturating_sub(start)
            .saturating_add(4),
        returnType: record(ctype(TYPE_UINT64, 8, "uint64_t")),
        statementCount: a.lines.len() as i32,
        statements: pack_lines(&a.lines),
        ..Default::default()
    };
    put(&mut f.name, &format!("FUN_{start:08x}"));
    record(f)
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_free_function(p: *mut PseudoFunction) {
    if let Some(f) = p.as_ref() {
        release_list(f.paramNames, f.paramCount, |p| release(p));
        release_list(f.paramTypes, f.paramCount, |p| release(p));
        release_list(f.localNames, f.localCount, |p| release(p));
        release_list(f.localTypes, f.localCount, |p| release(p));
        release(f.returnType);
        release_list(f.statements, f.statementCount, |s| {
            pseudocode_free_statement(s)
        });
        release(p);
    }
}
unsafe fn params(f: &PseudoFunction, show_types: bool) -> Vec<String> {
    let names = values(f.paramNames, f.paramCount);
    let types = values(f.paramTypes, f.paramCount);
    names
        .iter()
        .enumerate()
        .map(|(idx, &p)| {
            let name = if p.is_null() {
                String::new()
            } else {
                CStr::from_ptr(p).to_string_lossy().into_owned()
            };
            if show_types {
                let t = types
                    .get(idx)
                    .and_then(|p| p.as_ref())
                    .map(|t| field(&t.name))
                    .unwrap_or("unknown_type");
                format!("{t} {name}")
            } else {
                name
            }
        })
        .collect()
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generate_c_like(
    c: *mut PseudocodeContext,
    p: *const PseudoFunction,
) -> *mut c_char {
    let (Some(c), Some(f)) = (c.as_ref(), p.as_ref()) else {
        return ptr::null_mut();
    };
    let mut out = format!(
        "{} {}({}) {{\n",
        f.returnType
            .as_ref()
            .map(|t| field(&t.name))
            .unwrap_or("void"),
        field(&f.name),
        params(f, true).join(", ")
    );
    render(
        &mut out,
        &unpack_lines(f.statements, f.statementCount),
        c.indentSize.clamp(0, 256) as usize,
        false,
    );
    out.push_str("}\n");
    string(&out)
}
#[no_mangle]
pub unsafe extern "C" fn pseudocode_generate_python_like(
    c: *mut PseudocodeContext,
    p: *const PseudoFunction,
) -> *mut c_char {
    let (Some(c), Some(f)) = (c.as_ref(), p.as_ref()) else {
        return ptr::null_mut();
    };
    let mut out = format!("def {}({}):\n", field(&f.name), params(f, false).join(", "));
    let indent = c.indentSize.clamp(0, 256) as usize;
    for &s in values(f.statements, f.statementCount) {
        let Some(s) = s.as_ref() else { continue };
        let _ = write!(out, "{:indent$}", "");
        match s.r#type {
            STMT_ASSIGNMENT => {
                let _ = writeln!(
                    out,
                    "{} = {}",
                    field(&s.anonymous.assignment.varName),
                    unpack_expr(s.anonymous.assignment.value)
                );
            }
            STMT_RETURN if s.anonymous.returnStmt.value.is_null() => out.push_str("return\n"),
            STMT_RETURN => {
                let _ = writeln!(out, "return {}", unpack_expr(s.anonymous.returnStmt.value));
            }
            t => {
                let _ = writeln!(out, "# Statement type {t}");
            }
        }
    }
    string(&out)
}
