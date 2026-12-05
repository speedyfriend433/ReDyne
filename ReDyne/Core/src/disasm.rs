//! Decode a bounded Mach-O section and retain its instruction listing for the iOS bridge.
use crate::abi::*;
use crate::decoder::TextField;
use crate::decoder::{self, field, put};
use std::ffi::{c_char, CStr};
use std::fmt::Write;
use std::mem::MaybeUninit;
use std::{ptr, slice};
#[repr(C)]
struct Session {
    header: DisassemblyContext,
    code: Vec<u8>,
    instructions: Vec<DisassembledInstruction>,
}
#[no_mangle]
pub unsafe extern "C" fn disasm_create(macho: *mut MachOContext) -> *mut DisassemblyContext {
    let Some(m) = macho.as_ref() else {
        return ptr::null_mut();
    };
    let arch = match m.header.cputype {
        0x0100000c => ARCH_ARM64,
        0x01000007 => ARCH_X86_64,
        _ => ARCH_UNKNOWN,
    };
    Box::into_raw(Box::new(Session {
        header: DisassemblyContext {
            macho_ctx: macho,
            arch,
            ..Default::default()
        },
        code: Vec::new(),
        instructions: Vec::new(),
    }))
    .cast()
}
#[no_mangle]
pub unsafe extern "C" fn disasm_free(ctx: *mut DisassemblyContext) {
    if !ctx.is_null() {
        drop(Box::from_raw(ctx.cast::<Session>()));
    }
}
#[no_mangle]
pub unsafe extern "C" fn disasm_load_section(
    ctx: *mut DisassemblyContext,
    name: *const c_char,
) -> bool {
    let Some(s) = ctx.cast::<Session>().as_mut() else {
        return false;
    };
    let Some(m) = s.header.macho_ctx.as_ref() else {
        return false;
    };
    if name.is_null() || m.sections.is_null() || m.file.is_null() {
        return false;
    }
    let name = CStr::from_ptr(name).to_bytes();
    let sect = slice::from_raw_parts(m.sections, m.section_count as usize)
        .iter()
        .find(|v| field(&v.sectname).as_bytes() == name);
    let Some(sect) = sect else { return false };
    if sect.size == 0 {
        return false;
    }
    let Some(code) = crate::macho::read_at(m, sect.offset as u64, sect.size as usize) else {
        return false;
    };
    s.code = code;
    s.header.code_data = s.code.as_mut_ptr();
    s.header.code_size = sect.size;
    s.header.code_base_addr = sect.addr;
    s.header.current_offset = 0;
    s.instructions.clear();
    s.header.instructions = ptr::null_mut();
    s.header.instruction_count = 0;
    s.header.instruction_capacity = 0;
    true
}
fn literal(table: &[&'static [u8]], index: u32, default: &'static [u8]) -> *const c_char {
    table
        .get(index as usize)
        .copied()
        .unwrap_or(default)
        .as_ptr()
        .cast()
}
#[no_mangle]
pub extern "C" fn disasm_category_string(v: InstructionCategory) -> *const c_char {
    literal(
        &[
            b"Data Processing\0",
            b"Load/Store\0",
            b"Branch\0",
            b"System\0",
            b"SIMD\0",
        ],
        v,
        b"Unknown\0",
    )
}
#[no_mangle]
pub extern "C" fn disasm_branch_type_string(v: BranchType) -> *const c_char {
    literal(
        &[
            b"None\0",
            b"Call\0",
            b"Unconditional\0",
            b"Conditional\0",
            b"Return\0",
        ],
        v,
        b"None\0",
    )
}
#[no_mangle]
pub extern "C" fn arm64_condition_string(v: u8) -> *const c_char {
    literal(
        &[
            b"EQ\0", b"NE\0", b"CS\0", b"CC\0", b"MI\0", b"PL\0", b"VS\0", b"VC\0", b"HI\0",
            b"LS\0", b"GE\0", b"LT\0", b"GT\0", b"LE\0", b"AL\0", b"NV\0",
        ],
        v as _,
        b"??\0",
    )
}
#[no_mangle]
pub extern "C" fn arm64_register_name(v: u8, wide: bool) -> *const c_char {
    const X:&[u8]=b"X0\0 X1\0 X2\0 X3\0 X4\0 X5\0 X6\0 X7\0 X8\0 X9\0 X10\0X11\0X12\0X13\0X14\0X15\0X16\0X17\0X18\0X19\0X20\0X21\0X22\0X23\0X24\0X25\0X26\0X27\0X28\0X29\0X30\0SP\0";
    const W:&[u8]=b"W0\0 W1\0 W2\0 W3\0 W4\0 W5\0 W6\0 W7\0 W8\0 W9\0 W10\0W11\0W12\0W13\0W14\0W15\0W16\0W17\0W18\0W19\0W20\0W21\0W22\0W23\0W24\0W25\0W26\0W27\0W28\0W29\0W30\0WSP\0";
    if v > 31 {
        return b"???\0".as_ptr().cast();
    }
    (if wide { X } else { W })[v as usize * 4..].as_ptr().cast()
}
#[no_mangle]
pub unsafe extern "C" fn arm64_is_prologue(i: *const DisassembledInstruction) -> bool {
    i.as_ref().is_some_and(|i| {
        field(&i.mnemonic) == "STP" && field(&i.operands).starts_with("X29, X30, [SP, #-")
    })
}
#[no_mangle]
pub unsafe extern "C" fn arm64_is_epilogue(i: *const DisassembledInstruction) -> bool {
    i.as_ref().is_some_and(|i| {
        field(&i.mnemonic) == "RET"
            || (field(&i.mnemonic) == "LDP" && field(&i.operands).starts_with("X29, X30,"))
    })
}
fn finish(i: &mut DisassembledInstruction) {
    let _ = write!(
        TextField::new(&mut i.full_disasm),
        "0x{:x}: {} {}",
        i.address,
        field(&i.mnemonic),
        field(&i.operands)
    );
    i.is_valid = true;
}
fn arm64_into(word: u32, address: u64, out: &mut MaybeUninit<DisassembledInstruction>) {
    let (d, known) = decoder::decode(word, address);
    let i = out.write(DisassembledInstruction {
        address,
        raw_bytes: word,
        length: 4,
        ..Default::default()
    });
    if known {
        for (to, from) in i
            .mnemonic
            .iter_mut()
            .zip(&d.mnemonic)
            .take_while(|(_, b)| **b != 0)
        {
            *to = (*from as u8).to_ascii_uppercase() as c_char;
        }
        decoder::write_operands(&d, &mut TextField::new(&mut i.operands));
        let mut prev = 0;
        for byte in i.operands.iter_mut().take_while(|b| **b != 0) {
            let value = *byte as u8;
            if !(prev == b'0' && value == b'x') {
                *byte = value.to_ascii_uppercase() as c_char;
            }
            prev = value;
        }
        i.category = match d.category {
            ARM64_INS_BRANCH
                if matches!(
                    d.opcode,
                    ARM64_OP_B
                        | ARM64_OP_BL
                        | ARM64_OP_BR
                        | ARM64_OP_BLR
                        | ARM64_OP_RET
                        | ARM64_OP_CBZ
                        | ARM64_OP_CBNZ
                        | ARM64_OP_TBZ
                        | ARM64_OP_TBNZ
                        | ARM64_OP_B_COND
                ) =>
            {
                INST_CATEGORY_BRANCH
            }
            ARM64_INS_DATA_PROCESSING_SIMD => INST_CATEGORY_SIMD,
            ARM64_INS_LOAD_STORE => INST_CATEGORY_LOAD_STORE,
            ARM64_INS_BRANCH => INST_CATEGORY_SYSTEM,
            _ => INST_CATEGORY_DATA_PROCESSING,
        };
        i.branch_type = match d.opcode {
            ARM64_OP_RET => BRANCH_RETURN,
            ARM64_OP_B | ARM64_OP_BR => BRANCH_UNCONDITIONAL,
            ARM64_OP_BL | ARM64_OP_BLR => BRANCH_CALL,
            ARM64_OP_CBZ | ARM64_OP_CBNZ | ARM64_OP_TBZ | ARM64_OP_TBNZ | ARM64_OP_B_COND => {
                BRANCH_CONDITIONAL
            }
            _ => BRANCH_NONE,
        };
        i.has_branch = i.branch_type != BRANCH_NONE;
        i.updates_pc = i.has_branch;
        i.has_branch_target =
            unsafe { decoder::arm64dec_get_branch_target(&d, &mut i.branch_target) };
        if i.has_branch_target {
            i.branch_offset = i.branch_target.wrapping_sub(address) as i64;
        }
        let store = matches!(
            d.opcode,
            ARM64_OP_STR | ARM64_OP_STRB | ARM64_OP_STRH | ARM64_OP_STP | ARM64_OP_STUR
        );
        let compare = matches!(d.opcode, ARM64_OP_CMP | ARM64_OP_CMN | ARM64_OP_TST);
        for (idx, op) in d.operands.iter().take(d.operand_count as usize).enumerate() {
            unsafe {
                if op.r#type == ARM64_OPERAND_REG {
                    let reg = op.anonymous.reg;
                    if !reg.is_zero {
                        let mask = 1 << reg.num;
                        if !store
                            && !compare
                            && !i.has_branch
                            && (idx == 0 || (idx == 1 && d.opcode == ARM64_OP_LDP))
                        {
                            i.regs_written |= mask;
                        } else {
                            i.regs_read |= mask;
                        }
                    }
                } else if op.r#type == ARM64_OPERAND_MEM {
                    let m = op.anonymous.mem;
                    if m.mode != ARM64_ADDR_LITERAL {
                        i.regs_read |= 1 << m.base.num;
                    }
                    if matches!(m.mode, ARM64_ADDR_POST_INDEX | ARM64_ADDR_PRE_INDEX) {
                        i.regs_written |= 1 << m.base.num;
                    }
                    if matches!(m.mode, ARM64_ADDR_REG_OFFSET | ARM64_ADDR_REG_EXTENDED) {
                        i.regs_read |= 1 << m.offset_reg.num;
                    }
                }
            }
        }
        if i.branch_type == BRANCH_CALL {
            i.regs_written |= 1 << 30;
        }
        if d.opcode == ARM64_OP_RET && d.operand_count == 0 {
            i.regs_read |= 1 << 30;
        }
        if d.opcode == ARM64_OP_MOVK {
            i.regs_read |= i.regs_written;
        }
    } else {
        put(
            &mut i.mnemonic,
            if d.category == ARM64_INS_DATA_PROCESSING_SIMD {
                "SIMD"
            } else {
                ".word"
            },
        );
        put(&mut i.operands, &format!("0x{word:08X}"));
        i.category = if d.category == ARM64_INS_DATA_PROCESSING_SIMD {
            INST_CATEGORY_SIMD
        } else {
            INST_CATEGORY_UNKNOWN
        };
    }
    let frame_pair = (word & 31) == 29 && ((word >> 10) & 31) == 30 && word & (1 << 26) == 0;
    i.is_function_start =
        d.opcode == ARM64_OP_STP && frame_pair && (word >> 5) & 31 == 31 && word & (1 << 21) != 0;
    i.is_function_end = d.opcode == ARM64_OP_RET || (d.opcode == ARM64_OP_LDP && frame_pair);
    finish(i);
}
fn arm64(word: u32, addr: u64) -> DisassembledInstruction {
    let mut slot = MaybeUninit::uninit();
    arm64_into(word, addr, &mut slot);
    // arm64_into initializes every field before returning.
    unsafe { slot.assume_init() }
}
#[no_mangle]
pub unsafe extern "C" fn disasm_arm64(
    word: u32,
    addr: u64,
    out: *mut DisassembledInstruction,
) -> bool {
    let Some(slot) = out.cast::<MaybeUninit<DisassembledInstruction>>().as_mut() else {
        return false;
    };
    arm64_into(word, addr, slot);
    true
}
const JUMPS: [&str; 16] = [
    "JO", "JNO", "JB", "JAE", "JE", "JNE", "JBE", "JA", "JS", "JNS", "JP", "JNP", "JL", "JGE",
    "JLE", "JG",
];
const REGS: [&str; 16] = [
    "rax", "rcx", "rdx", "rbx", "rsp", "rbp", "rsi", "rdi", "r8", "r9", "r10", "r11", "r12", "r13",
    "r14", "r15",
];
const REGS32: [&str; 16] = [
    "eax", "ecx", "edx", "ebx", "esp", "ebp", "esi", "edi", "r8d", "r9d", "r10d", "r11d", "r12d",
    "r13d", "r14d", "r15d",
];
fn decode_x86(
    mut byte: impl FnMut(usize) -> Option<u8>,
    address: u64,
) -> Option<DisassembledInstruction> {
    let first = byte(0)?;
    let rex = if (0x40..=0x4f).contains(&first) {
        first
    } else {
        0
    };
    let mut pos = usize::from(rex != 0);
    let op = byte(pos)?;
    pos += 1;
    let second = if op == 0x0f {
        let b = byte(pos)?;
        pos += 1;
        b
    } else {
        0
    };
    let mut value = |size: usize| {
        let mut v = 0u64;
        for shift in 0..size {
            v |= (byte(pos)? as u64) << (8 * shift);
            pos += 1;
        }
        Some(v)
    };
    let mut i = DisassembledInstruction {
        address,
        category: INST_CATEGORY_DATA_PROCESSING,
        ..Default::default()
    };
    let mut args = String::new();
    let mut relative = None;
    let mnemonic = match (op, second) {
        (0xc2 | 0xc3 | 0xcb, _) => {
            if op == 0xc2 {
                args = format!("0x{:x}", value(2)?);
            }
            i.branch_type = BRANCH_RETURN;
            i.is_function_end = true;
            if op == 0xcb {
                "RETF"
            } else {
                "RET"
            }
        }
        (0x90, _) => "NOP",
        (0xcc, _) => {
            i.category = INST_CATEGORY_SYSTEM;
            "INT3"
        }
        (0xf4, _) => {
            i.category = INST_CATEGORY_SYSTEM;
            "HLT"
        }
        (0xc9, _) => "LEAVE",
        (0x9c, _) => {
            if rex != 0 {
                "PUSHFQ"
            } else {
                "PUSHF"
            }
        }
        (0x9d, _) => {
            if rex != 0 {
                "POPFQ"
            } else {
                "POPF"
            }
        }
        (0x99, _) => {
            if rex & 8 != 0 {
                "CQO"
            } else {
                "CDQ"
            }
        }
        (0xf5, _) => "CMC",
        (0xf8, _) => "CLC",
        (0xf9, _) => "STC",
        (0x50..=0x5f, _) => {
            let n = ((op & 7) | ((rex & 1) << 3)) as usize;
            args = REGS[n].to_owned();
            if op & 8 == 0 {
                i.regs_read = 1 << n;
                "PUSH"
            } else {
                i.regs_written = 1 << n;
                "POP"
            }
        }
        (0xe8 | 0xe9 | 0xeb | 0x70..=0x7f, _) | (0x0f, 0x80..=0x8f) => {
            let short = op == 0xeb || (0x70..=0x7f).contains(&op);
            relative = Some(if short {
                value(1)? as i8 as i64
            } else {
                value(4)? as i32 as i64
            });
            i.branch_type = match op {
                0xe8 => BRANCH_CALL,
                0xe9 | 0xeb => BRANCH_UNCONDITIONAL,
                _ => BRANCH_CONDITIONAL,
            };
            match op {
                0xe8 => "CALL",
                0xe9 | 0xeb => "JMP",
                _ => JUMPS[((if op == 0x0f { second } else { op }) & 15) as usize],
            }
        }
        (0x0f, 0x90..=0x9f) => {
            let modrm = value(1)? as u8;
            let mode = modrm >> 6;
            let rm = modrm & 7;
            let sib = if mode != 3 && rm == 4 {
                Some(value(1)? as u8)
            } else {
                None
            };
            if mode == 1 {
                value(1)?;
            } else if mode == 2 || (mode == 0 && (rm == 5 || sib.is_some_and(|v| v & 7 == 5))) {
                value(4)?;
            }
            args = "r/m8".to_string();
            [
                "SETO", "SETNO", "SETB", "SETNB", "SETZ", "SETNZ", "SETBE", "SETNBE", "SETS",
                "SETNS", "SETP", "SETNP", "SETL", "SETNL", "SETLE", "SETNLE",
            ][(second & 15) as usize]
        }
        (0x0f, 0x0b) => {
            i.category = INST_CATEGORY_SYSTEM;
            "UD2"
        }
        (0xb8..=0xbf, _) => {
            let r = ((op & 7) | ((rex & 1) << 3)) as usize;
            args = if rex & 8 != 0 {
                format!("{}, 0x{:016X}", REGS[r], value(8)?)
            } else {
                format!("{}, 0x{:08X}", REGS32[r], value(4)?)
            };
            "MOV"
        }
        (0xcd, _) => {
            args = format!("0x{:02X}", value(1)?);
            i.category = INST_CATEGORY_SYSTEM;
            "INT"
        }
        _ => {
            args = if op == 0x0f {
                format!("0x0F 0x{second:02X}")
            } else {
                format!("0x{first:02X}")
            };
            if op != 0x0f {
                pos = 1;
            }
            i.category = INST_CATEGORY_UNKNOWN;
            ".byte"
        }
    };
    if i.branch_type != BRANCH_NONE {
        i.category = INST_CATEGORY_BRANCH;
        i.has_branch = true;
        i.updates_pc = true;
    }
    if let Some(off) = relative {
        i.has_branch_target = true;
        i.branch_offset = off;
        i.branch_target = address.wrapping_add(pos as u64).wrapping_add_signed(off);
        args = format!("0x{:x}", i.branch_target);
    }
    i.length = pos as u8;
    for n in 0..pos.min(4) {
        i.raw_bytes |= (byte(n)? as u32) << (8 * n);
    }
    put(&mut i.mnemonic, mnemonic);
    put(&mut i.operands, &args);
    finish(&mut i);
    Some(i)
}
/// The legacy pointer-only entry point requires one complete instruction.
/// Section-based callers always take the length-checked path below.
#[no_mangle]
pub unsafe extern "C" fn disasm_x86_64(
    bytes: *const u8,
    address: u64,
    out: *mut DisassembledInstruction,
) -> bool {
    if bytes.is_null() || out.is_null() {
        return false;
    }
    let Some(i) = decode_x86(|n| (n < 15).then(|| *bytes.add(n)), address) else {
        return false;
    };
    out.write(i);
    true
}
fn next(
    ctx: &mut DisassemblyContext,
    code: &[u8],
    swapped: bool,
) -> Option<DisassembledInstruction> {
    let addr = ctx.code_base_addr.checked_add(ctx.current_offset)?;
    let bytes = code.get(ctx.current_offset as usize..)?;
    let i = match ctx.arch {
        ARCH_ARM64 => {
            let b = bytes.get(..4)?.try_into().ok()?;
            arm64(
                if swapped {
                    u32::from_be_bytes(b)
                } else {
                    u32::from_le_bytes(b)
                },
                addr,
            )
        }
        ARCH_X86_64 => decode_x86(|n| bytes.get(n).copied(), addr)?,
        _ => return None,
    };
    ctx.current_offset += i.length as u64;
    Some(i)
}
#[no_mangle]
pub unsafe extern "C" fn disasm_instruction(
    ctx: *mut DisassemblyContext,
    out: *mut DisassembledInstruction,
) -> bool {
    let Some(c) = ctx.as_mut() else { return false };
    if out.is_null() || c.code_data.is_null() {
        return false;
    }
    let bytes = slice::from_raw_parts(c.code_data, c.code_size as usize);
    let swapped = c.macho_ctx.as_ref().is_some_and(|m| m.header.is_swapped);
    let Some(i) = next(c, bytes, swapped) else {
        return false;
    };
    out.write(i);
    true
}
#[no_mangle]
pub unsafe extern "C" fn disasm_range(ctx: *mut DisassemblyContext, start: u64, end: u64) -> u32 {
    let Some(s) = ctx.cast::<Session>().as_mut() else {
        return 0;
    };
    let c = &mut s.header;
    let Some(start) = start.checked_sub(c.code_base_addr) else {
        return 0;
    };
    let end = end.saturating_sub(c.code_base_addr).min(c.code_size);
    s.instructions.clear();
    c.current_offset = start;
    let swapped = c.macho_ctx.as_ref().is_some_and(|m| m.header.is_swapped);
    if c.arch == ARCH_ARM64 {
        let expected = (end.saturating_sub(start) / 4) as usize;
        if s.instructions.try_reserve_exact(expected).is_err() {
            c.instruction_count = 0;
            return 0;
        }
        if let Some(code) = s.code.get(start as usize..end as usize) {
            let mut count = 0;
            for (chunk, slot) in code
                .chunks_exact(4)
                .zip(s.instructions.spare_capacity_mut())
            {
                let Some(address) = c.code_base_addr.checked_add(c.current_offset) else {
                    break;
                };
                let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
                arm64_into(
                    if swapped {
                        u32::from_be_bytes(bytes)
                    } else {
                        u32::from_le_bytes(bytes)
                    },
                    address,
                    slot,
                );
                count += 1;
                c.current_offset += 4;
            }
            // Each counted slot was initialized by arm64_into in the reserved allocation.
            s.instructions.set_len(count);
        }
    } else if let Some(bytes) = s.code.get(..end as usize) {
        while c.current_offset < end && s.instructions.len() < i32::MAX as usize {
            if s.instructions.try_reserve(1).is_err() {
                break;
            }
            let Some(i) = next(c, bytes, swapped) else {
                break;
            };
            s.instructions.push(i);
        }
    }
    c.instructions = s.instructions.as_mut_ptr();
    c.instruction_count = s.instructions.len() as u32;
    c.instruction_capacity = s.instructions.capacity().min(u32::MAX as usize) as u32;
    c.instruction_count
}
#[no_mangle]
pub unsafe extern "C" fn disasm_all(ctx: *mut DisassemblyContext) -> u32 {
    let Some(c) = ctx.as_ref() else { return 0 };
    let base = c.code_base_addr;
    let end = base.saturating_add(c.code_size);
    let count = disasm_range(ctx, base, end);
    let session = &mut *ctx.cast::<Session>();
    if session.header.arch == ARCH_ARM64 && count > 0 {
        if let Some(starts) = session
            .header
            .macho_ctx
            .as_ref()
            .and_then(crate::macho::function_starts)
        {
            let first = starts.partition_point(|&a| a < base);
            let last = starts.partition_point(|&a| a < end);
            let starts = &starts[first..last];
            if !starts.is_empty() && starts.iter().all(|&a| (a - base) % 4 == 0) {
                let mut next = starts.iter().copied().peekable();
                let mut in_function = false;
                for (index, inst) in session.instructions.iter_mut().enumerate() {
                    inst.is_function_start = next.peek() == Some(&inst.address);
                    if inst.is_function_start {
                        next.next();
                        in_function = true;
                    }
                    inst.is_function_end = in_function
                        && (index + 1 == count as usize
                            || next.peek().copied() == inst.address.checked_add(4));
                }
            }
        }
    }
    count
}
pub unsafe fn instructions<'a>(ctx: *const DisassemblyContext) -> &'a [DisassembledInstruction] {
    let Some(c) = ctx.as_ref() else { return &[] };
    if c.instructions.is_null() {
        return &[];
    }
    slice::from_raw_parts(c.instructions, c.instruction_count as usize)
}
#[no_mangle]
pub unsafe extern "C" fn disasm_detect_functions(ctx: *mut DisassemblyContext) -> u32 {
    instructions(ctx)
        .iter()
        .filter(|i| i.is_function_start)
        .count() as u32
}
#[no_mangle]
pub unsafe extern "C" fn disasm_find_by_address(ctx: *mut DisassemblyContext, addr: u64) -> i32 {
    instructions(ctx)
        .binary_search_by_key(&addr, |i| i.address)
        .map(|n| n as i32)
        .unwrap_or(-1)
}
#[no_mangle]
pub unsafe extern "C" fn disasm_format_instruction(
    inst: *const DisassembledInstruction,
    buf: *mut c_char,
    len: usize,
) {
    let Some(i) = inst.as_ref() else { return };
    if buf.is_null() || len == 0 {
        return;
    }
    let (mn, op, comment) = (field(&i.mnemonic), field(&i.operands), field(&i.comment));
    let mut text = format!("0x{:x}: {:08X}  {mn:<8} ", i.address, i.raw_bytes);
    if comment.is_empty() {
        text.push_str(op);
    } else {
        text.push_str(&format!("{op:<32} ; {comment}"));
    }
    decoder::write_c_buffer(buf, len, &text);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn x86_rex_immediates_and_tail_are_length_checked() {
        let bytes = [0x49, 0xb8, 1, 2, 3, 4, 5, 6, 7, 8];
        let instruction = decode_x86(|n| bytes.get(n).copied(), 0x1000).unwrap();
        assert_eq!(instruction.length, 10);
        assert_eq!(field(&instruction.operands), "r8, 0x0807060504030201");
        for end in 0..bytes.len() {
            assert!(decode_x86(|n| bytes[..end].get(n).copied(), 0x1000).is_none());
        }
        let bytes = [0x75, 0xfe];
        let jump = decode_x86(|n| bytes.get(n).copied(), 0x1000).unwrap();
        assert_eq!(jump.branch_type, BRANCH_CONDITIONAL);
        assert_eq!(jump.branch_target, 0x1000);
    }
}
