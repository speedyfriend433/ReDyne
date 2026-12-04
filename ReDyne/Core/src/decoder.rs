//! ARM64 instruction fields and operand formatting shared by both iOS entry points.
use crate::abi::*;
use std::ffi::c_char;
use std::fmt::Write;
const OPCODES: &[&[u8]] = &[
    b"unknown\0",
    b"b\0",
    b"bl\0",
    b"br\0",
    b"blr\0",
    b"ret\0",
    b"cbz\0",
    b"cbnz\0",
    b"tbz\0",
    b"tbnz\0",
    b"b\0",
    b"ldr\0",
    b"ldrb\0",
    b"ldrh\0",
    b"ldrsb\0",
    b"ldrsh\0",
    b"ldrsw\0",
    b"str\0",
    b"strb\0",
    b"strh\0",
    b"ldp\0",
    b"stp\0",
    b"ldur\0",
    b"stur\0",
    b"add\0",
    b"adds\0",
    b"sub\0",
    b"subs\0",
    b"mul\0",
    b"madd\0",
    b"msub\0",
    b"smull\0",
    b"umull\0",
    b"sdiv\0",
    b"udiv\0",
    b"and\0",
    b"ands\0",
    b"orr\0",
    b"eor\0",
    b"bic\0",
    b"eon\0",
    b"tst\0",
    b"mov\0",
    b"movz\0",
    b"movn\0",
    b"movk\0",
    b"mvn\0",
    b"lsl\0",
    b"lsr\0",
    b"asr\0",
    b"ror\0",
    b"cmp\0",
    b"cmn\0",
    b"ubfm\0",
    b"sbfm\0",
    b"bfm\0",
    b"extr\0",
    b"nop\0",
    b"hlt\0",
    b"brk\0",
    b"svc\0",
    b"hvc\0",
    b"smc\0",
    b"adrp\0",
    b"adr\0",
    b"sxt\0",
    b"uxt\0",
];
const CONDITIONS: &[&[u8]] = &[
    b"eq\0", b"ne\0", b"cs\0", b"cc\0", b"mi\0", b"pl\0", b"vs\0", b"vc\0", b"hi\0", b"ls\0",
    b"ge\0", b"lt\0", b"gt\0", b"le\0", b"al\0", b"nv\0",
];
const REGISTERS: &[&[u8]] = &[
    b"w0\0", b"w1\0", b"w2\0", b"w3\0", b"w4\0", b"w5\0", b"w6\0", b"w7\0", b"w8\0", b"w9\0",
    b"w10\0", b"w11\0", b"w12\0", b"w13\0", b"w14\0", b"w15\0", b"w16\0", b"w17\0", b"w18\0",
    b"w19\0", b"w20\0", b"w21\0", b"w22\0", b"w23\0", b"w24\0", b"w25\0", b"w26\0", b"w27\0",
    b"w28\0", b"w29\0", b"w30\0", b"x0\0", b"x1\0", b"x2\0", b"x3\0", b"x4\0", b"x5\0", b"x6\0",
    b"x7\0", b"x8\0", b"x9\0", b"x10\0", b"x11\0", b"x12\0", b"x13\0", b"x14\0", b"x15\0",
    b"x16\0", b"x17\0", b"x18\0", b"x19\0", b"x20\0", b"x21\0", b"x22\0", b"x23\0", b"x24\0",
    b"x25\0", b"x26\0", b"x27\0", b"x28\0", b"x29\0", b"x30\0", b"wsp\0", b"sp\0", b"wzr\0",
    b"xzr\0",
];

pub fn put(dst: &mut [c_char], text: &str) {
    if dst.is_empty() {
        return;
    }
    let len = text.len().min(dst.len() - 1);
    for (slot, byte) in dst.iter_mut().zip(&text.as_bytes()[..len]) {
        *slot = *byte as c_char;
    }
    dst[len] = 0;
}

/// Write formatted text directly to a NUL-terminated C array.
pub struct TextField<'a> {
    dst: &'a mut [c_char],
    position: usize,
}
impl<'a> TextField<'a> {
    pub fn new(dst: &'a mut [c_char]) -> Self {
        if let Some(first) = dst.first_mut() {
            *first = 0;
        }
        Self { dst, position: 0 }
    }
}
impl Write for TextField<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        let count = s
            .len()
            .min(self.dst.len().saturating_sub(self.position + 1));
        if count != 0 {
            unsafe {
                std::ptr::copy_nonoverlapping(
                    s.as_ptr(),
                    self.dst.as_mut_ptr().add(self.position).cast(),
                    count,
                );
            }
            self.position += count;
            self.dst[self.position] = 0;
        }
        Ok(())
    }
}
/// FFI output buffers may point to uninitialized C storage.
pub unsafe fn write_c_buffer(out: *mut c_char, len: usize, s: &str) {
    if !out.is_null() && len != 0 {
        let n = s.len().min(len - 1);
        std::ptr::copy_nonoverlapping(s.as_ptr(), out.cast(), n);
        out.add(n).write(0);
    }
}
pub fn field(raw: &[c_char]) -> &str {
    let n = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
    // c_char and u8 have identical size and alignment.
    std::str::from_utf8(unsafe { std::slice::from_raw_parts(raw.as_ptr().cast(), n) }).unwrap_or("")
}

fn name(bytes: &'static [u8]) -> &'static str {
    std::str::from_utf8(&bytes[..bytes.len() - 1]).unwrap_or("?")
}
fn opcode_name(op: ARM64Opcode) -> &'static [u8] {
    OPCODES.get(op as usize).copied().unwrap_or(b"unknown\0")
}
fn reg_name(reg: ARM64Register) -> &'static [u8] {
    let i = match reg.num {
        0..=30 => reg.num as usize + usize::from(reg.is_64bit) * 31,
        31 => 62 + usize::from(!reg.is_sp) * 2 + usize::from(reg.is_64bit),
        _ => return b"?\0",
    };
    REGISTERS[i]
}
#[no_mangle]
pub extern "C" fn arm64dec_opcode_mnemonic(op: ARM64Opcode) -> *const c_char {
    opcode_name(op).as_ptr().cast()
}
#[no_mangle]
pub extern "C" fn arm64dec_condition_name(cond: ARM64Condition) -> *const c_char {
    CONDITIONS[(cond & 15) as usize].as_ptr().cast()
}
#[no_mangle]
pub extern "C" fn arm64dec_register_name(reg: ARM64Register) -> *const c_char {
    reg_name(reg).as_ptr().cast()
}

fn register(n: u32, wide: bool, sp: bool) -> ARM64Register {
    ARM64Register {
        num: n as u8,
        is_64bit: wide,
        is_sp: n == 31 && sp,
        is_zero: n == 31 && !sp,
    }
}
fn reg(n: u32, wide: bool, sp: bool) -> ARM64Operand {
    let mut op = ARM64Operand::default();
    op.r#type = ARM64_OPERAND_REG;
    op.anonymous.reg = register(n, wide, sp);
    op
}
fn imm(value: i64, label: bool) -> ARM64Operand {
    let mut op = ARM64Operand::default();
    op.r#type = if label {
        ARM64_OPERAND_LABEL
    } else {
        ARM64_OPERAND_IMM
    };
    op.anonymous.imm = value;
    op
}
fn memory(base: u32, offset: i64, mode: ARM64AddressingMode) -> ARM64Operand {
    let mut op = ARM64Operand::default();
    op.r#type = ARM64_OPERAND_MEM;
    op.anonymous.mem = ARM64MemoryOperand {
        base: register(base, true, true),
        offset_imm: offset,
        mode,
        ..Default::default()
    };
    op
}
fn signed(value: u32, width: u32) -> i64 {
    ((value << (32 - width)) as i32 >> (32 - width)) as i64
}
fn bitmask(word: u32, wide: bool) -> Option<u64> {
    let n = (word >> 22) & 1;
    let s = (word >> 10) & 63;
    let r = (word >> 16) & 63;
    let encoding = (n << 6) | (!s & 63);
    if encoding < 2 || (!wide && n != 0) {
        return None;
    }
    let size = 1 << (31 - encoding.leading_zeros());
    let ones = (s & (size - 1)) + 1;
    if ones == size {
        return None;
    }
    let rotation = r & (size - 1);
    let mask = u64::MAX >> (64 - size);
    let mut elem = (1u64 << ones) - 1;
    if rotation != 0 {
        elem = ((elem >> rotation) | (elem << (size - rotation))) & mask;
    }
    let mut value = elem;
    let mut span = size;
    while span < if wide { 64 } else { 32 } {
        value |= value << span;
        span *= 2;
    }
    Some(value)
}
fn emit(d: &mut ARM64DecodedInstruction, op: ARM64Opcode, operands: &[ARM64Operand]) {
    d.opcode = op;
    d.operands[..operands.len()].copy_from_slice(operands);
    d.operand_count = operands.len() as u8;
    if op == ARM64_OP_B_COND {
        put(
            &mut d.mnemonic,
            &format!("b.{}", name(CONDITIONS[d.condition as usize])),
        );
    } else {
        put(&mut d.mnemonic, name(opcode_name(op)));
    }
}

/// Addressing and register variants without a structured operand in the original ABI
/// use its formatted operand field. A consumer can always display the full spelling.
fn spelling(d: &mut ARM64DecodedInstruction, mn: &str, ops: &str) {
    put(&mut d.mnemonic, mn);
    put(&mut d.operand_str, ops);
}
fn scalar_or_vector(word: u32, d: &mut ARM64DecodedInstruction) -> bool {
    let rd = word & 31;
    let rn = (word >> 5) & 31;
    let rm = (word >> 16) & 31;
    let base = name(reg_name(register(rn, true, true)));
    if word & 0x3f000000 == 0x3d000000 {
        let opc = (word >> 22) & 3;
        let size = word >> 30;
        if opc >= 2 && size != 0 {
            return false;
        }
        let scale = if opc >= 2 { 4 } else { size };
        let bank = ["b", "h", "s", "d", "q"][scale as usize];
        let load = opc & 1 != 0;
        d.opcode = if load { ARM64_OP_LDR } else { ARM64_OP_STR };
        let off = ((word >> 10) & 4095) << scale;
        spelling(
            d,
            if load { "ldr" } else { "str" },
            &format!("{bank}{rd}, [{base}, #{off}]"),
        );
        return true;
    }
    if word & 0x3e000000 == 0x2c000000 {
        let size = word >> 30;
        if size > 2 {
            return false;
        }
        let bank = ["s", "d", "q"][size as usize];
        let load = word & (1 << 22) != 0;
        let mode = (word >> 23) & 3;
        let off = signed((word >> 15) & 127, 7) << (2 + size);
        let rt2 = (word >> 10) & 31;
        let addr = match mode {
            1 => format!("[{base}], #{off}"),
            3 => format!("[{base}, #{off}]!"),
            _ => format!("[{base}, #{off}]"),
        };
        d.opcode = if load { ARM64_OP_LDP } else { ARM64_OP_STP };
        let mn = match (mode, load) {
            (0, true) => "ldnp",
            (0, false) => "stnp",
            (_, true) => "ldp",
            _ => "stp",
        };
        spelling(d, mn, &format!("{bank}{rd}, {bank}{rt2}, {addr}"));
        return true;
    }
    if word & 0xff20fc00 == 0x1e202800 {
        let bank = match (word >> 22) & 3 {
            0 => "s",
            1 => "d",
            3 => "h",
            _ => return false,
        };
        spelling(d, "fadd", &format!("{bank}{rd}, {bank}{rn}, {bank}{rm}"));
        return true;
    }
    if word & 0xbf20fc00 == 0x0e208400 {
        let lanes = match ((word >> 30) & 1, (word >> 22) & 3) {
            (0, 0) => "8b",
            (0, 1) => "4h",
            (0, 2) => "2s",
            (1, 0) => "16b",
            (1, 1) => "8h",
            (1, 2) => "4s",
            (1, 3) => "2d",
            _ => return false,
        };
        spelling(
            d,
            "add",
            &format!("v{rd}.{lanes}, v{rn}.{lanes}, v{rm}.{lanes}"),
        );
        return true;
    }
    false
}
pub fn decode(word: u32, address: u64) -> (ARM64DecodedInstruction, bool) {
    let mut d = ARM64DecodedInstruction {
        raw: word,
        address,
        condition: ARM64_COND_AL,
        ..Default::default()
    };
    let group = (word >> 25) & 15;
    d.category = match group {
        8 | 9 => ARM64_INS_DATA_PROCESSING_IMM,
        10 | 11 => ARM64_INS_BRANCH,
        4 | 6 | 12 | 14 => ARM64_INS_LOAD_STORE,
        5 | 13 => ARM64_INS_DATA_PROCESSING_REG,
        7 | 15 => ARM64_INS_DATA_PROCESSING_SIMD,
        _ => ARM64_INS_UNKNOWN,
    };
    let wide = word >> 31 != 0;
    let rd = word & 31;
    let rn = (word >> 5) & 31;
    let rm = (word >> 16) & 31;
    let rr = |n| reg(n, wide, false);
    let num = |v| imm(v, false);
    let target = |bits, width| {
        imm(
            address.wrapping_add_signed(signed(bits, width) * 4) as i64,
            true,
        )
    };
    let opc = ((word >> 29) & 3) as usize;
    if word & 0x7c000000 == 0x14000000 {
        emit(
            &mut d,
            if wide { ARM64_OP_BL } else { ARM64_OP_B },
            &[target(word & 0x3ffffff, 26)],
        );
    } else if word & 0xff000010 == 0x54000000 {
        d.condition = (word & 15) as _;
        emit(
            &mut d,
            ARM64_OP_B_COND,
            &[target((word >> 5) & 0x7ffff, 19)],
        );
    } else if word & 0x7e000000 == 0x34000000 {
        emit(
            &mut d,
            if word & (1 << 24) == 0 {
                ARM64_OP_CBZ
            } else {
                ARM64_OP_CBNZ
            },
            &[rr(rd), target((word >> 5) & 0x7ffff, 19)],
        );
    } else if word & 0x7e000000 == 0x36000000 {
        let bit = ((word >> 26) & 32) | ((word >> 19) & 31);
        emit(
            &mut d,
            if word & (1 << 24) == 0 {
                ARM64_OP_TBZ
            } else {
                ARM64_OP_TBNZ
            },
            &[rr(rd), num(bit as i64), target((word >> 5) & 0x3fff, 14)],
        );
    } else if matches!(word & 0xfffffc1f, 0xd61f0000 | 0xd63f0000 | 0xd65f0000) {
        let op = match (word >> 21) & 3 {
            0 => ARM64_OP_BR,
            1 => ARM64_OP_BLR,
            _ => ARM64_OP_RET,
        };
        if rn == 30 && op == ARM64_OP_RET {
            emit(&mut d, op, &[]);
        } else {
            emit(&mut d, op, &[reg(rn, true, false)]);
        }
    } else if word == 0xd503201f {
        emit(&mut d, ARM64_OP_NOP, &[]);
    } else if word & 0xfffff01f == 0xd503201f {
        let hint = (word >> 5) & 127;
        let mnemonic = match hint {
            1 => "yield",
            2 => "wfe",
            3 => "wfi",
            4 => "sev",
            5 => "sevl",
            _ => "hint",
        };
        let arg = if mnemonic == "hint" {
            format!("#{hint}")
        } else {
            String::new()
        };
        spelling(&mut d, mnemonic, &arg);
    } else if word & 0xfffff09f == 0xd503309f {
        let mnemonic = match (word >> 5) & 7 {
            4 => "dsb",
            5 => "dmb",
            6 => "isb",
            _ => return (d, false),
        };
        let option = (word >> 8) & 15;
        let option = match option {
            15 => "sy".into(),
            14 => "st".into(),
            13 => "ld".into(),
            11 => "ish".into(),
            10 => "ishst".into(),
            9 => "ishld".into(),
            7 => "nsh".into(),
            6 => "nshst".into(),
            5 => "nshld".into(),
            3 => "osh".into(),
            2 => "oshst".into(),
            1 => "oshld".into(),
            n => format!("#{n}"),
        };
        spelling(&mut d, mnemonic, &option);
    } else if matches!(
        word & 0xffe0001f,
        0xd4000001 | 0xd4000002 | 0xd4000003 | 0xd4200000 | 0xd4400000
    ) {
        let op = match word & 0xffe0001f {
            0xd4000001 => ARM64_OP_SVC,
            0xd4000002 => ARM64_OP_HVC,
            0xd4000003 => ARM64_OP_SMC,
            0xd4200000 => ARM64_OP_BRK,
            _ => ARM64_OP_HLT,
        };
        emit(&mut d, op, &[num(((word >> 5) & 65535) as i64)]);
    } else if word & 0x1f000000 == 0x10000000 {
        let off = signed(((word >> 5) & 0x7ffff) * 4 + ((word >> 29) & 3), 21);
        let value = if wide {
            (address & !4095).wrapping_add_signed(off * 4096)
        } else {
            address.wrapping_add_signed(off)
        };
        emit(
            &mut d,
            if wide { ARM64_OP_ADRP } else { ARM64_OP_ADR },
            &[reg(rd, true, false), num(value as i64)],
        );
    } else if word & 0x1f800000 == 0x11000000 || word & 0x1f200000 == 0x0b000000 {
        let immediate = group == 8;
        let rhs = if immediate {
            num((((word >> 10) & 4095) << if word & (1 << 22) != 0 { 12 } else { 0 }) as i64)
        } else {
            rr(rm)
        };
        let op = [ARM64_OP_ADD, ARM64_OP_ADDS, ARM64_OP_SUB, ARM64_OP_SUBS][opc];
        if rd == 31 && opc & 1 != 0 {
            emit(
                &mut d,
                if opc == 3 { ARM64_OP_CMP } else { ARM64_OP_CMN },
                &[reg(rn, wide, immediate), rhs],
            );
        } else {
            emit(
                &mut d,
                op,
                &[
                    reg(rd, wide, immediate && opc & 1 == 0),
                    reg(rn, wide, immediate),
                    rhs,
                ],
            );
        }
    } else if word & 0x1f800000 == 0x12800000 && opc != 1 {
        let op = [
            ARM64_OP_MOVN,
            ARM64_OP_UNKNOWN,
            ARM64_OP_MOVZ,
            ARM64_OP_MOVK,
        ][opc];
        let shift = ((word >> 21) & 3) * 16;
        let ops = [
            rr(rd),
            num(((word >> 5) & 0xffff) as i64),
            num(shift as i64),
        ];
        emit(&mut d, op, &ops[..if shift == 0 { 2 } else { 3 }]);
    } else if word & 0x1f800000 == 0x13000000 && opc != 3 {
        emit(
            &mut d,
            [ARM64_OP_SBFM, ARM64_OP_BFM, ARM64_OP_UBFM][opc],
            &[
                rr(rd),
                rr(rn),
                num(((word >> 16) & 63) as i64),
                num(((word >> 10) & 63) as i64),
            ],
        );
    } else if word & 0x1f800000 == 0x12000000 || word & 0x1f000000 == 0x0a000000 {
        let immediate = group == 9;
        let op = [ARM64_OP_AND, ARM64_OP_ORR, ARM64_OP_EOR, ARM64_OP_ANDS][opc];
        let rhs = if immediate {
            match bitmask(word, wide) {
                Some(value) => num(value as i64),
                None => return (d, false),
            }
        } else {
            rr(rm)
        };
        if rd == 31 && opc == 3 && (immediate || word & (1 << 21) == 0) {
            emit(&mut d, ARM64_OP_TST, &[rr(rn), rhs]);
        } else if !immediate && rn == 31 && opc == 1 && word & 0x00e0fc00 == 0 {
            emit(&mut d, ARM64_OP_MOV, &[rr(rd), rhs]);
        } else {
            let op = if !immediate && word & (1 << 21) != 0 {
                match opc {
                    0 => ARM64_OP_BIC,
                    2 => ARM64_OP_EON,
                    _ => ARM64_OP_UNKNOWN,
                }
            } else {
                op
            };
            emit(&mut d, op, &[rr(rd), rr(rn), rhs]);
            if op == ARM64_OP_UNKNOWN {
                put(&mut d.mnemonic, if opc == 1 { "orn" } else { "bics" });
            }
        }
    } else if word & 0x1fe00000 == 0x1a800000 {
        let op = ((word >> 29) & 2) | ((word >> 10) & 1);
        let mn = ["csel", "csinc", "csinv", "csneg"][op as usize];
        emit(&mut d, ARM64_OP_UNKNOWN, &[rr(rd), rr(rn), rr(rm)]);
        let cond = name(CONDITIONS[((word >> 12) & 15) as usize]);
        let ops = format!("{}, {cond}", operands(&d));
        spelling(&mut d, mn, &ops);
    } else if word & 0x3fe00c10 == 0x3a400000 || word & 0x3fe00c10 == 0x3a400800 {
        let rhs = if word & (1 << 11) != 0 {
            num(rm as i64)
        } else {
            rr(rm)
        };
        emit(
            &mut d,
            ARM64_OP_UNKNOWN,
            &[rr(rn), rhs, num((word & 15) as i64)],
        );
        let cond = name(CONDITIONS[((word >> 12) & 15) as usize]);
        let ops = format!("{}, {cond}", operands(&d));
        spelling(
            &mut d,
            if word & (1 << 30) != 0 {
                "ccmp"
            } else {
                "ccmn"
            },
            &ops,
        );
    } else if word & 0x7fe00000 == 0x1ac00000 {
        let op = match (word >> 10) & 63 {
            2 => ARM64_OP_UDIV,
            3 => ARM64_OP_SDIV,
            8 => ARM64_OP_LSL,
            9 => ARM64_OP_LSR,
            10 => ARM64_OP_ASR,
            11 => ARM64_OP_ROR,
            _ => return (d, false),
        };
        emit(&mut d, op, &[rr(rd), rr(rn), rr(rm)]);
    } else if word & 0x7fe00000 == 0x1b000000 {
        let ra = (word >> 10) & 31;
        let sub = word & (1 << 15) != 0;
        if ra == 31 && !sub {
            emit(&mut d, ARM64_OP_MUL, &[rr(rd), rr(rn), rr(rm)]);
        } else {
            emit(
                &mut d,
                if sub { ARM64_OP_MSUB } else { ARM64_OP_MADD },
                &[rr(rd), rr(rn), rr(rm), rr(ra)],
            );
        }
    } else if word & 0x3e000000 == 0x28000000 {
        let mode = match (word >> 23) & 3 {
            1 => ARM64_ADDR_POST_INDEX,
            3 => ARM64_ADDR_PRE_INDEX,
            _ => ARM64_ADDR_OFFSET,
        };
        let offset = signed((word >> 15) & 127, 7) * if wide { 8 } else { 4 };
        emit(
            &mut d,
            if word & (1 << 22) != 0 {
                ARM64_OP_LDP
            } else {
                ARM64_OP_STP
            },
            &[rr(rd), rr((word >> 10) & 31), memory(rn, offset, mode)],
        );
    } else if word & 0x3f000000 == 0x39000000 || word & 0x3f000000 == 0x38000000 {
        let size = word >> 30;
        let load = word & (1 << 22) != 0;
        let mut op = match (size, load) {
            (0, true) => ARM64_OP_LDRB,
            (0, false) => ARM64_OP_STRB,
            (1, true) => ARM64_OP_LDRH,
            (1, false) => ARM64_OP_STRH,
            (_, true) => ARM64_OP_LDR,
            _ => ARM64_OP_STR,
        };
        if word & (1 << 23) != 0 {
            return (d, false);
        }
        let mem = if word & (1 << 24) != 0 {
            memory(
                rn,
                (((word >> 10) & 4095) << size) as i64,
                ARM64_ADDR_OFFSET,
            )
        } else if word & (1 << 21) != 0 {
            let mut m = memory(rn, 0, ARM64_ADDR_REG_EXTENDED);
            m.anonymous.mem.offset_reg = register(rm, (word >> 13) & 1 != 0, false);
            m.anonymous.mem.extend_type = ((word >> 13) & 7) as u8;
            m.anonymous.mem.shift_amount = if word & (1 << 12) != 0 { size as u8 } else { 0 };
            m
        } else {
            let mode = match (word >> 10) & 3 {
                0 => {
                    if size >= 2 {
                        op = if load { ARM64_OP_LDUR } else { ARM64_OP_STUR };
                    }
                    ARM64_ADDR_OFFSET
                }
                1 => ARM64_ADDR_POST_INDEX,
                3 => ARM64_ADDR_PRE_INDEX,
                _ => return (d, false),
            };
            memory(rn, signed((word >> 12) & 511, 9), mode)
        };
        emit(&mut d, op, &[reg(rd, size == 3, false), mem]);
    } else if word & 0x3f000000 == 0x18000000 && word >> 30 <= 2 {
        let addr = address.wrapping_add_signed(signed((word >> 5) & 0x7ffff, 19) * 4);
        emit(
            &mut d,
            if word >> 30 == 2 {
                ARM64_OP_LDRSW
            } else {
                ARM64_OP_LDR
            },
            &[
                reg(rd, word >> 30 != 0, false),
                memory(0, addr as i64, ARM64_ADDR_LITERAL),
            ],
        );
    } else if !scalar_or_vector(word, &mut d) {
        put(&mut d.mnemonic, ".long");
        put(&mut d.operand_str, &format!("0x{word:08x}"));
        return (d, false);
    }
    if (word & 0x1f200000 == 0x0b000000 || word & 0x1f000000 == 0x0a000000)
        && (word >> 10) & 63 != 0
    {
        let shift = ["lsl", "lsr", "asr", "ror"][((word >> 22) & 3) as usize];
        let text = format!("{}, {shift} #{}", operands(&d), (word >> 10) & 63);
        put(&mut d.operand_str, &text);
    }
    (d, true)
}

fn operands(d: &ARM64DecodedInstruction) -> String {
    let mut text = String::new();
    write_operands(d, &mut text);
    text
}
pub fn write_operands(d: &ARM64DecodedInstruction, s: &mut impl Write) {
    let specified = field(&d.operand_str);
    if !specified.is_empty() {
        let _ = s.write_str(specified);
        return;
    }

    for (i, op) in d.operands.iter().take(d.operand_count as usize).enumerate() {
        if i > 0 {
            let _ = s.write_str(", ");
        }
        unsafe {
            match op.r#type {
                ARM64_OPERAND_REG => {
                    let _ = s.write_str(name(reg_name(op.anonymous.reg)));
                }
                ARM64_OPERAND_IMM => {
                    if i == 2 && matches!(d.opcode, ARM64_OP_MOVK | ARM64_OP_MOVN | ARM64_OP_MOVZ) {
                        let _ = write!(s, "lsl #{}", op.anonymous.imm);
                    } else {
                        let _ = write!(s, "#0x{:x}", op.anonymous.imm as u64);
                    }
                }
                ARM64_OPERAND_LABEL => {
                    let _ = write!(s, "0x{:x}", op.anonymous.imm as u64);
                }
                ARM64_OPERAND_MEM => {
                    let m = op.anonymous.mem;
                    let base = name(reg_name(m.base));
                    let off = m.offset_imm;
                    match m.mode {
                        ARM64_ADDR_LITERAL => {
                            let _ = write!(s, "0x{:x}", off as u64);
                        }
                        ARM64_ADDR_REG_OFFSET | ARM64_ADDR_REG_EXTENDED => {
                            let _ = write!(s, "[{base}, {}", name(reg_name(m.offset_reg)));
                            let extend = match m.extend_type {
                                2 => "uxtw",
                                6 => "sxtw",
                                7 => "sxtx",
                                _ => "lsl",
                            };
                            if m.shift_amount != 0 {
                                let _ = write!(s, ", {extend} #{}", m.shift_amount);
                            } else if extend != "lsl" {
                                let _ = write!(s, ", {extend}");
                            }
                            let _ = s.write_char(']');
                        }
                        ARM64_ADDR_POST_INDEX => {
                            let _ = write!(s, "[{base}], #{off}");
                        }
                        _ => {
                            let _ = write!(s, "[{base}");
                            if off != 0 {
                                let _ = write!(s, ", #{off}");
                            }
                            let _ = s.write_char(']');
                            if m.mode == ARM64_ADDR_PRE_INDEX {
                                let _ = s.write_char('!');
                            }
                        }
                    }
                }
                _ => (),
            }
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_decode_instruction(
    word: u32,
    address: u64,
    d: *mut ARM64DecodedInstruction,
) -> bool {
    if d.is_null() {
        return false;
    }
    let (instruction, ok) = decode(word, address);
    d.write(instruction);
    ok
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_format_instruction(
    d: *const ARM64DecodedInstruction,
    out: *mut c_char,
    len: usize,
) -> usize {
    let Some(d) = d.as_ref() else { return 0 };
    if out.is_null() || len == 0 {
        return 0;
    }
    let s = format!("{:<8} {}", field(&d.mnemonic), operands(d));
    write_c_buffer(out, len, &s);
    s.len()
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_get_branch_target(
    d: *const ARM64DecodedInstruction,
    out: *mut u64,
) -> bool {
    let Some(d) = d.as_ref() else {
        return false;
    };
    if out.is_null() {
        return false;
    }
    if let Some(op) = d
        .operands
        .iter()
        .take(d.operand_count as usize)
        .find(|op| op.r#type == ARM64_OPERAND_LABEL)
    {
        out.write(op.anonymous.imm as u64);
        true
    } else {
        false
    }
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_is_call(d: *const ARM64DecodedInstruction) -> bool {
    d.as_ref()
        .is_some_and(|d| matches!(d.opcode, ARM64_OP_BL | ARM64_OP_BLR))
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_is_return(d: *const ARM64DecodedInstruction) -> bool {
    d.as_ref().is_some_and(|d| d.opcode == ARM64_OP_RET)
}
#[no_mangle]
pub unsafe extern "C" fn arm64dec_is_conditional_branch(d: *const ARM64DecodedInstruction) -> bool {
    d.as_ref().is_some_and(|d| {
        matches!(
            d.opcode,
            ARM64_OP_B_COND | ARM64_OP_CBZ | ARM64_OP_CBNZ | ARM64_OP_TBZ | ARM64_OP_TBNZ
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_width_offsets_and_shifts_survive_both_apis() {
        // Encodings from clang's ARM64 assembler, covering forms with overlapping fields.
        for (word, mnemonic, args) in [
            (0x8b031041, "add", "x1, x2, x3, lsl #4"),
            (0x92400c41, "and", "x1, x2, #0xf"),
            (0x9ac30841, "udiv", "x1, x2, x3"),
            (0x9b037c41, "mul", "x1, x2, x3"),
            (0xa9bf7bfd, "stp", "x29, x30, [sp, #-16]!"),
            (0xa8c17bfd, "ldp", "x29, x30, [sp], #16"),
            (0xf862d820, "ldr", "x0, [x1, w2, sxtw #3]"),
            (0x4ea28420, "add", "v0.4s, v1.4s, v2.4s"),
            (0xd5033bbf, "dmb", "ish"),
        ] {
            let (d, ok) = decode(word, 0x1000);
            assert!(ok, "{word:08x}");
            assert_eq!(field(&d.mnemonic), mnemonic);
            assert_eq!(operands(&d), args);
            let mut listing = DisassembledInstruction::default();
            assert!(unsafe { crate::disasm::disasm_arm64(word, 0x1000, &mut listing) });
            assert!(field(&listing.mnemonic).eq_ignore_ascii_case(mnemonic));
            assert!(field(&listing.operands).eq_ignore_ascii_case(args));
        }
    }

    #[test]
    fn formatting_small_c_buffers_always_terminates() {
        let (d, ok) = decode(0x97ffffff, 0x1000);
        assert!(ok);
        let mut address = 0;
        assert!(unsafe { arm64dec_get_branch_target(&d, &mut address) });
        assert_eq!(address, 0xffc);
        let mut buffer = [42; 4];
        let required = unsafe { arm64dec_format_instruction(&d, buffer.as_mut_ptr(), 2) };
        assert!(required > buffer.len());
        assert_eq!(buffer, [b'b' as c_char, 0, 42, 42]);
    }
}
