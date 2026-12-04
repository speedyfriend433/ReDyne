//! C-compatible types shared with the iOS bridging headers.
#![allow(dead_code, non_snake_case, non_camel_case_types)]
use std::ffi::{c_char, c_void};

pub type ARM64InstructionCategory = u32;
pub const ARM64_INS_UNKNOWN: ARM64InstructionCategory = 0;
pub const ARM64_INS_DATA_PROCESSING_IMM: ARM64InstructionCategory = 1;
pub const ARM64_INS_BRANCH: ARM64InstructionCategory = 2;
pub const ARM64_INS_LOAD_STORE: ARM64InstructionCategory = 3;
pub const ARM64_INS_DATA_PROCESSING_REG: ARM64InstructionCategory = 4;
pub const ARM64_INS_DATA_PROCESSING_SIMD: ARM64InstructionCategory = 5;

pub type ARM64Opcode = u32;
pub const ARM64_OP_UNKNOWN: ARM64Opcode = 0;
pub const ARM64_OP_B: ARM64Opcode = 1;
pub const ARM64_OP_BL: ARM64Opcode = 2;
pub const ARM64_OP_BR: ARM64Opcode = 3;
pub const ARM64_OP_BLR: ARM64Opcode = 4;
pub const ARM64_OP_RET: ARM64Opcode = 5;
pub const ARM64_OP_CBZ: ARM64Opcode = 6;
pub const ARM64_OP_CBNZ: ARM64Opcode = 7;
pub const ARM64_OP_TBZ: ARM64Opcode = 8;
pub const ARM64_OP_TBNZ: ARM64Opcode = 9;
pub const ARM64_OP_B_COND: ARM64Opcode = 10;
pub const ARM64_OP_LDR: ARM64Opcode = 11;
pub const ARM64_OP_LDRB: ARM64Opcode = 12;
pub const ARM64_OP_LDRH: ARM64Opcode = 13;
pub const ARM64_OP_LDRSB: ARM64Opcode = 14;
pub const ARM64_OP_LDRSH: ARM64Opcode = 15;
pub const ARM64_OP_LDRSW: ARM64Opcode = 16;
pub const ARM64_OP_STR: ARM64Opcode = 17;
pub const ARM64_OP_STRB: ARM64Opcode = 18;
pub const ARM64_OP_STRH: ARM64Opcode = 19;
pub const ARM64_OP_LDP: ARM64Opcode = 20;
pub const ARM64_OP_STP: ARM64Opcode = 21;
pub const ARM64_OP_LDUR: ARM64Opcode = 22;
pub const ARM64_OP_STUR: ARM64Opcode = 23;
pub const ARM64_OP_ADD: ARM64Opcode = 24;
pub const ARM64_OP_ADDS: ARM64Opcode = 25;
pub const ARM64_OP_SUB: ARM64Opcode = 26;
pub const ARM64_OP_SUBS: ARM64Opcode = 27;
pub const ARM64_OP_MUL: ARM64Opcode = 28;
pub const ARM64_OP_MADD: ARM64Opcode = 29;
pub const ARM64_OP_MSUB: ARM64Opcode = 30;
pub const ARM64_OP_SMULL: ARM64Opcode = 31;
pub const ARM64_OP_UMULL: ARM64Opcode = 32;
pub const ARM64_OP_SDIV: ARM64Opcode = 33;
pub const ARM64_OP_UDIV: ARM64Opcode = 34;
pub const ARM64_OP_AND: ARM64Opcode = 35;
pub const ARM64_OP_ANDS: ARM64Opcode = 36;
pub const ARM64_OP_ORR: ARM64Opcode = 37;
pub const ARM64_OP_EOR: ARM64Opcode = 38;
pub const ARM64_OP_BIC: ARM64Opcode = 39;
pub const ARM64_OP_EON: ARM64Opcode = 40;
pub const ARM64_OP_TST: ARM64Opcode = 41;
pub const ARM64_OP_MOV: ARM64Opcode = 42;
pub const ARM64_OP_MOVZ: ARM64Opcode = 43;
pub const ARM64_OP_MOVN: ARM64Opcode = 44;
pub const ARM64_OP_MOVK: ARM64Opcode = 45;
pub const ARM64_OP_MVN: ARM64Opcode = 46;
pub const ARM64_OP_LSL: ARM64Opcode = 47;
pub const ARM64_OP_LSR: ARM64Opcode = 48;
pub const ARM64_OP_ASR: ARM64Opcode = 49;
pub const ARM64_OP_ROR: ARM64Opcode = 50;
pub const ARM64_OP_CMP: ARM64Opcode = 51;
pub const ARM64_OP_CMN: ARM64Opcode = 52;
pub const ARM64_OP_UBFM: ARM64Opcode = 53;
pub const ARM64_OP_SBFM: ARM64Opcode = 54;
pub const ARM64_OP_BFM: ARM64Opcode = 55;
pub const ARM64_OP_EXTR: ARM64Opcode = 56;
pub const ARM64_OP_NOP: ARM64Opcode = 57;
pub const ARM64_OP_HLT: ARM64Opcode = 58;
pub const ARM64_OP_BRK: ARM64Opcode = 59;
pub const ARM64_OP_SVC: ARM64Opcode = 60;
pub const ARM64_OP_HVC: ARM64Opcode = 61;
pub const ARM64_OP_SMC: ARM64Opcode = 62;
pub const ARM64_OP_ADRP: ARM64Opcode = 63;
pub const ARM64_OP_ADR: ARM64Opcode = 64;
pub const ARM64_OP_SXT: ARM64Opcode = 65;
pub const ARM64_OP_UXT: ARM64Opcode = 66;

pub type ARM64Condition = u32;
pub const ARM64_COND_EQ: ARM64Condition = 0;
pub const ARM64_COND_NE: ARM64Condition = 1;
pub const ARM64_COND_CS: ARM64Condition = 2;
pub const ARM64_COND_CC: ARM64Condition = 3;
pub const ARM64_COND_MI: ARM64Condition = 4;
pub const ARM64_COND_PL: ARM64Condition = 5;
pub const ARM64_COND_VS: ARM64Condition = 6;
pub const ARM64_COND_VC: ARM64Condition = 7;
pub const ARM64_COND_HI: ARM64Condition = 8;
pub const ARM64_COND_LS: ARM64Condition = 9;
pub const ARM64_COND_GE: ARM64Condition = 10;
pub const ARM64_COND_LT: ARM64Condition = 11;
pub const ARM64_COND_GT: ARM64Condition = 12;
pub const ARM64_COND_LE: ARM64Condition = 13;
pub const ARM64_COND_AL: ARM64Condition = 14;
pub const ARM64_COND_NV: ARM64Condition = 15;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ARM64Register {
    pub num: u8,
    pub is_64bit: bool,
    pub is_sp: bool,
    pub is_zero: bool,
}

pub type ARM64OperandType = u32;
pub const ARM64_OPERAND_NONE: ARM64OperandType = 0;
pub const ARM64_OPERAND_REG: ARM64OperandType = 1;
pub const ARM64_OPERAND_IMM: ARM64OperandType = 2;
pub const ARM64_OPERAND_MEM: ARM64OperandType = 3;
pub const ARM64_OPERAND_LABEL: ARM64OperandType = 4;

pub type ARM64AddressingMode = u32;
pub const ARM64_ADDR_NONE: ARM64AddressingMode = 0;
pub const ARM64_ADDR_OFFSET: ARM64AddressingMode = 1;
pub const ARM64_ADDR_PRE_INDEX: ARM64AddressingMode = 2;
pub const ARM64_ADDR_POST_INDEX: ARM64AddressingMode = 3;
pub const ARM64_ADDR_REG_OFFSET: ARM64AddressingMode = 4;
pub const ARM64_ADDR_REG_EXTENDED: ARM64AddressingMode = 5;
pub const ARM64_ADDR_LITERAL: ARM64AddressingMode = 6;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ARM64MemoryOperand {
    pub base: ARM64Register,
    pub offset_reg: ARM64Register,
    pub offset_imm: i64,
    pub mode: ARM64AddressingMode,
    pub extend_type: u8,
    pub shift_amount: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union ARM64Operand_anonymous {
    pub reg: ARM64Register,
    pub imm: i64,
    pub mem: ARM64MemoryOperand,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ARM64Operand {
    pub r#type: ARM64OperandType,
    pub anonymous: ARM64Operand_anonymous,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ARM64DecodedInstruction {
    pub raw: u32,
    pub address: u64,
    pub category: ARM64InstructionCategory,
    pub opcode: ARM64Opcode,
    pub condition: ARM64Condition,
    pub operands: [ARM64Operand; 4],
    pub operand_count: u8,
    pub mnemonic: [c_char; 32],
    pub operand_str: [c_char; 256],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParseWarning {
    pub message: [c_char; 256],
    pub offset: u32,
    pub severity: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MachOHeaderInfo {
    pub magic: u32,
    pub cputype: u32,
    pub cpusubtype: u32,
    pub filetype: u32,
    pub ncmds: u32,
    pub sizeofcmds: u32,
    pub flags: u32,
    pub reserved: u64,
    pub is_64bit: bool,
    pub is_swapped: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SegmentInfo {
    pub segname: [c_char; 17],
    pub vmaddr: u64,
    pub vmsize: u64,
    pub fileoff: u64,
    pub filesize: u64,
    pub maxprot: u32,
    pub initprot: u32,
    pub nsects: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SectionInfo {
    pub sectname: [c_char; 17],
    pub segname: [c_char; 17],
    pub addr: u64,
    pub size: u64,
    pub offset: u32,
    pub align: u32,
    pub reloff: u32,
    pub nreloc: u32,
    pub flags: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LoadCommandInfo {
    pub cmd: u32,
    pub cmdsize: u32,
    pub data: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct MachOContext {
    pub file: *mut c_void,
    pub file_size: std::ffi::c_long,
    pub header: MachOHeaderInfo,
    pub load_command_count: u32,
    pub load_commands: *mut LoadCommandInfo,
    pub segment_count: u32,
    pub segments: *mut SegmentInfo,
    pub section_count: u32,
    pub sections: *mut SectionInfo,
    pub symtab_offset: u64,
    pub nsyms: u32,
    pub stroff: u64,
    pub strsize: u32,
    pub dysymtab_offset: u64,
    pub has_dyld_info: bool,
    pub rebase_off: u64,
    pub rebase_size: u32,
    pub bind_off: u64,
    pub bind_size: u32,
    pub weak_bind_off: u64,
    pub weak_bind_size: u32,
    pub lazy_bind_off: u64,
    pub lazy_bind_size: u32,
    pub export_off: u64,
    pub export_size: u32,
    pub is_encrypted: bool,
    pub cryptoff: u64,
    pub cryptsize: u32,
    pub cryptid: u32,
    pub uuid: [u8; 16],
    pub has_uuid: bool,
    pub min_version: u32,
    pub sdk_version: u32,
    pub warnings: [ParseWarning; 64],
    pub warning_count: u32,
    pub has_entry_point: bool,
    pub entry_point_offset: u64,
    pub entry_point_address: u64,
    pub has_function_starts: bool,
    pub function_starts_offset: u64,
    pub function_starts_size: u32,
    pub has_data_in_code: bool,
    pub data_in_code_offset: u64,
    pub data_in_code_size: u32,
    pub has_chained_fixups: bool,
    pub chained_fixups_offset: u64,
    pub chained_fixups_size: u32,
    pub has_exports_trie: bool,
    pub exports_trie_offset: u64,
    pub exports_trie_size: u32,
    pub platform: u32,
    pub minos: u32,
    pub sdk: u32,
    pub build_tool_count: u32,
    pub source_version: u64,
    pub has_source_version: bool,
    pub base_offset: u64,
    pub is_pie: bool,
    pub has_restrict_segment: bool,
    pub allows_stack_execution: bool,
    pub no_heap_execution: bool,
    pub rpaths: [*mut c_char; 64],
    pub rpath_count: u32,
    pub linker_option_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct dyld_chained_fixups_header_t {
    pub fixups_version: u32,
    pub starts_offset: u32,
    pub imports_offset: u32,
    pub symbols_offset: u32,
    pub imports_count: u32,
    pub imports_format: u32,
    pub symbols_format: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct dyld_chained_starts_in_image_t {
    pub seg_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct dyld_chained_starts_in_segment_t {
    pub size: u32,
    pub page_size: u16,
    pub pointer_format: u16,
    pub segment_offset: u64,
    pub max_valid_pointer: u32,
    pub page_count: u16,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChainedImportInfo {
    pub name: [c_char; 256],
    pub lib_ordinal: i32,
    pub is_weak: bool,
    pub addend: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChainedFixupEntry {
    pub address: u64,
    pub is_bind: bool,
    pub bind_ordinal: u32,
    pub symbol_name: [c_char; 256],
    pub lib_ordinal: i32,
    pub is_weak: bool,
    pub addend: i64,
    pub rebase_target: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ChainedFixupsResult {
    pub fixups_version: u32,
    pub imports_format: u32,
    pub symbols_format: u32,
    pub imports: *mut ChainedImportInfo,
    pub import_count: u32,
    pub fixups: *mut ChainedFixupEntry,
    pub fixup_count: u32,
    pub fixup_capacity: u32,
    pub bind_count: u32,
    pub rebase_count: u32,
    pub segment_count: u32,
    pub pointer_format: u16,
    pub warnings: [[c_char; 256]; 16],
    pub warning_count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct class_dump_info_t {
    pub className: *mut c_char,
    pub superclassName: *mut c_char,
    pub protocols: *mut *mut c_char,
    pub protocolCount: u32,
    pub instanceMethods: *mut *mut c_char,
    pub instanceMethodCount: u32,
    pub classMethods: *mut *mut c_char,
    pub classMethodCount: u32,
    pub properties: *mut *mut c_char,
    pub propertyCount: u32,
    pub ivars: *mut *mut c_char,
    pub ivarCount: u32,
    pub isSwift: bool,
    pub isMetaClass: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct category_dump_info_t {
    pub categoryName: *mut c_char,
    pub className: *mut c_char,
    pub protocols: *mut *mut c_char,
    pub protocolCount: u32,
    pub instanceMethods: *mut *mut c_char,
    pub instanceMethodCount: u32,
    pub classMethods: *mut *mut c_char,
    pub classMethodCount: u32,
    pub properties: *mut *mut c_char,
    pub propertyCount: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct protocol_dump_info_t {
    pub protocolName: *mut c_char,
    pub protocols: *mut *mut c_char,
    pub protocolCount: u32,
    pub methods: *mut *mut c_char,
    pub methodCount: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct class_dump_result_t {
    pub classes: *mut class_dump_info_t,
    pub classCount: u32,
    pub classCapacity: u32,
    pub categories: *mut category_dump_info_t,
    pub categoryCount: u32,
    pub categoryCapacity: u32,
    pub protocols: *mut protocol_dump_info_t,
    pub protocolCount: u32,
    pub protocolCapacity: u32,
    pub generatedHeader: *mut c_char,
    pub headerSize: usize,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CodeSignatureInfo {
    pub team_id: [c_char; 128],
    pub bundle_id: [c_char; 256],
    pub is_signed: bool,
    pub is_adhoc_signed: bool,
    pub has_entitlements: bool,
    pub signature_size: u32,
    pub code_directory_offset: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EntitlementsInfo {
    pub entitlement_keys: *mut *mut c_char,
    pub entitlement_values: *mut *mut c_char,
    pub entitlement_count: i32,
    pub entitlements_xml: *mut c_char,
    pub xml_length: usize,
}

pub type Architecture = u32;
pub const ARCH_ARM64: Architecture = 0;
pub const ARCH_X86_64: Architecture = 1;
pub const ARCH_UNKNOWN: Architecture = 2;

pub type InstructionCategory = u32;
pub const INST_CATEGORY_DATA_PROCESSING: InstructionCategory = 0;
pub const INST_CATEGORY_LOAD_STORE: InstructionCategory = 1;
pub const INST_CATEGORY_BRANCH: InstructionCategory = 2;
pub const INST_CATEGORY_SYSTEM: InstructionCategory = 3;
pub const INST_CATEGORY_SIMD: InstructionCategory = 4;
pub const INST_CATEGORY_UNKNOWN: InstructionCategory = 5;

pub type BranchType = u32;
pub const BRANCH_NONE: BranchType = 0;
pub const BRANCH_CALL: BranchType = 1;
pub const BRANCH_UNCONDITIONAL: BranchType = 2;
pub const BRANCH_CONDITIONAL: BranchType = 3;
pub const BRANCH_RETURN: BranchType = 4;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DisassembledInstruction {
    pub address: u64,
    pub raw_bytes: u32,
    pub length: u8,
    pub mnemonic: [c_char; 32],
    pub operands: [c_char; 128],
    pub full_disasm: [c_char; 256],
    pub comment: [c_char; 128],
    pub category: InstructionCategory,
    pub branch_type: BranchType,
    pub has_branch_target: bool,
    pub branch_target: u64,
    pub branch_offset: i64,
    pub regs_read: u32,
    pub regs_written: u32,
    pub is_valid: bool,
    pub is_function_start: bool,
    pub is_function_end: bool,
    pub updates_pc: bool,
    pub has_branch: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DisassemblyContext {
    pub macho_ctx: *mut MachOContext,
    pub arch: Architecture,
    pub code_data: *mut u8,
    pub code_size: u64,
    pub code_base_addr: u64,
    pub current_offset: u64,
    pub instructions: *mut DisassembledInstruction,
    pub instruction_count: u32,
    pub instruction_capacity: u32,
}

pub type EdgeType = u32;
pub const EDGE_UNCONDITIONAL: EdgeType = 0;
pub const EDGE_CONDITIONAL_TRUE: EdgeType = 1;
pub const EDGE_CONDITIONAL_FALSE: EdgeType = 2;
pub const EDGE_CALL: EdgeType = 3;
pub const EDGE_RETURN: EdgeType = 4;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BasicBlock {
    pub start_address: u64,
    pub end_address: u64,
    pub instruction_start: u32,
    pub instruction_count: u32,
    pub successors: *mut *mut BasicBlock,
    pub successor_count: u32,
    pub successor_edge_types: *mut EdgeType,
    pub predecessors: *mut *mut BasicBlock,
    pub predecessor_count: u32,
    pub is_entry: bool,
    pub is_exit: bool,
    pub is_loop_header: bool,
    pub visited: bool,
    pub immediate_dominator: *mut BasicBlock,
    pub dom_level: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct CFGContext {
    pub disasm_ctx: *mut DisassemblyContext,
    pub blocks: *mut BasicBlock,
    pub block_count: u32,
    pub block_capacity: u32,
    pub entry_block: *mut BasicBlock,
    pub exit_blocks: *mut *mut BasicBlock,
    pub exit_block_count: u32,
    pub function_start: u64,
    pub function_end: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImportInfo {
    pub name: [c_char; 256],
    pub library_name: [c_char; 256],
    pub library_ordinal: i32,
    pub address: u64,
    pub bind_type: i32,
    pub is_weak: bool,
    pub addend: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ImportList {
    pub imports: *mut ImportInfo,
    pub import_count: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExportInfo {
    pub name: [c_char; 256],
    pub address: u64,
    pub flags: u64,
    pub is_reexport: bool,
    pub reexport_lib: [c_char; 256],
    pub reexport_name: [c_char; 256],
    pub is_weak_def: bool,
    pub is_thread_local: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExportList {
    pub exports: *mut ExportInfo,
    pub export_count: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct LibraryList {
    pub library_names: *mut *mut c_char,
    pub timestamps: *mut u32,
    pub current_versions: *mut u32,
    pub compatibility_versions: *mut u32,
    pub library_count: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_method_64_t {
    pub name_ptr: u64,
    pub types_ptr: u64,
    pub imp: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_method_list_t {
    pub entsize: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_property_64_t {
    pub name_ptr: u64,
    pub attributes_ptr: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_property_list_t {
    pub entsize: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_ivar_64_t {
    pub offset_ptr: u64,
    pub name_ptr: u64,
    pub type_ptr: u64,
    pub alignment: u32,
    pub size: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_ivar_list_t {
    pub entsize: u32,
    pub count: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_class_ro_64_t {
    pub flags: u32,
    pub instanceStart: u32,
    pub instanceSize: u32,
    pub reserved: u32,
    pub ivarLayout_ptr: u64,
    pub name_ptr: u64,
    pub baseMethods_ptr: u64,
    pub baseProtocols_ptr: u64,
    pub ivars_ptr: u64,
    pub weakIvarLayout_ptr: u64,
    pub baseProperties_ptr: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_class_64_t {
    pub isa: u64,
    pub superclass: u64,
    pub cache: u64,
    pub vtable: u64,
    pub data_ptr: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct objc_category_64_t {
    pub name_ptr: u64,
    pub class_ptr: u64,
    pub instanceMethods_ptr: u64,
    pub classMethods_ptr: u64,
    pub protocols_ptr: u64,
    pub instanceProperties_ptr: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCMethodInfo {
    pub name: [c_char; 256],
    pub types: [c_char; 128],
    pub implementation: u64,
    pub is_class_method: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCPropertyInfo {
    pub name: [c_char; 128],
    pub attributes: [c_char; 256],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCIvarInfo {
    pub name: [c_char; 128],
    pub r#type: [c_char; 128],
    pub offset: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCProtocolInfo {
    pub name: [c_char; 128],
    pub protocol_count: u32,
    pub protocols: *mut *mut c_char,
    pub method_count: i32,
    pub methods: *mut ObjCMethodInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCClassInfo {
    pub name: [c_char; 256],
    pub superclass_name: [c_char; 256],
    pub address: u64,
    pub instance_method_count: i32,
    pub instance_methods: *mut ObjCMethodInfo,
    pub class_method_count: i32,
    pub class_methods: *mut ObjCMethodInfo,
    pub property_count: i32,
    pub properties: *mut ObjCPropertyInfo,
    pub ivar_count: i32,
    pub ivars: *mut ObjCIvarInfo,
    pub protocol_count: i32,
    pub protocols: *mut *mut c_char,
    pub is_swift: bool,
    pub is_meta_class: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCCategoryInfo {
    pub name: [c_char; 256],
    pub class_name: [c_char; 256],
    pub instance_method_count: i32,
    pub instance_methods: *mut ObjCMethodInfo,
    pub class_method_count: i32,
    pub class_methods: *mut ObjCMethodInfo,
    pub property_count: i32,
    pub properties: *mut ObjCPropertyInfo,
    pub protocol_count: i32,
    pub protocols: *mut *mut c_char,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ObjCRuntimeInfo {
    pub class_count: i32,
    pub classes: *mut ObjCClassInfo,
    pub category_count: i32,
    pub categories: *mut ObjCCategoryInfo,
    pub protocol_count: i32,
    pub protocols: *mut ObjCProtocolInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudocodeInstruction {
    pub address: u64,
    pub raw_bytes: u32,
    pub mnemonic: [c_char; 32],
    pub operands: [c_char; 128],
}

pub type PseudoType = u32;
pub const TYPE_UNKNOWN: PseudoType = 0;
pub const TYPE_VOID: PseudoType = 1;
pub const TYPE_INT8: PseudoType = 2;
pub const TYPE_INT16: PseudoType = 3;
pub const TYPE_INT32: PseudoType = 4;
pub const TYPE_INT64: PseudoType = 5;
pub const TYPE_UINT8: PseudoType = 6;
pub const TYPE_UINT16: PseudoType = 7;
pub const TYPE_UINT32: PseudoType = 8;
pub const TYPE_UINT64: PseudoType = 9;
pub const TYPE_FLOAT32: PseudoType = 10;
pub const TYPE_FLOAT64: PseudoType = 11;
pub const TYPE_POINTER: PseudoType = 12;
pub const TYPE_STRUCT: PseudoType = 13;
pub const TYPE_ARRAY: PseudoType = 14;
pub const TYPE_FUNCTION: PseudoType = 15;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudoTypeInfo {
    pub r#type: PseudoType,
    pub size: i32,
    pub pointerLevel: i32,
    pub name: [c_char; 64],
    pub elementType: *mut PseudoTypeInfo,
}

pub type ExpressionType = u32;
pub const EXPR_CONSTANT: ExpressionType = 0;
pub const EXPR_VARIABLE: ExpressionType = 1;
pub const EXPR_BINARY_OP: ExpressionType = 2;
pub const EXPR_UNARY_OP: ExpressionType = 3;
pub const EXPR_MEMORY_ACCESS: ExpressionType = 4;
pub const EXPR_FUNCTION_CALL: ExpressionType = 5;
pub const EXPR_CAST: ExpressionType = 6;
pub const EXPR_TERNARY: ExpressionType = 7;

pub type Operator = u32;
pub const OP_ADD: Operator = 0;
pub const OP_SUB: Operator = 1;
pub const OP_MUL: Operator = 2;
pub const OP_DIV: Operator = 3;
pub const OP_MOD: Operator = 4;
pub const OP_SHL: Operator = 5;
pub const OP_SHR: Operator = 6;
pub const OP_AND: Operator = 7;
pub const OP_OR: Operator = 8;
pub const OP_XOR: Operator = 9;
pub const OP_EQ: Operator = 10;
pub const OP_NE: Operator = 11;
pub const OP_LT: Operator = 12;
pub const OP_LE: Operator = 13;
pub const OP_GT: Operator = 14;
pub const OP_GE: Operator = 15;
pub const OP_LAND: Operator = 16;
pub const OP_LOR: Operator = 17;
pub const OP_NEG: Operator = 18;
pub const OP_NOT: Operator = 19;
pub const OP_LNOT: Operator = 20;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_constant {
    pub value: u64,
    pub isFloat: bool,
    pub floatValue: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_variable {
    pub name: [c_char; 256],
    pub version: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_binaryOp {
    pub op: Operator,
    pub left: *mut Expression,
    pub right: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_unaryOp {
    pub op: Operator,
    pub operand: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_memAccess {
    pub base: *mut Expression,
    pub offset: *mut Expression,
    pub size: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_call {
    pub name: [c_char; 64],
    pub args: *mut *mut Expression,
    pub argCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_cast {
    pub expr: *mut Expression,
    pub targetType: *mut PseudoTypeInfo,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression_anonymous_ternary {
    pub condition: *mut Expression,
    pub trueExpr: *mut Expression,
    pub falseExpr: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union Expression_anonymous {
    pub constant: Expression_anonymous_constant,
    pub variable: Expression_anonymous_variable,
    pub binaryOp: Expression_anonymous_binaryOp,
    pub unaryOp: Expression_anonymous_unaryOp,
    pub memAccess: Expression_anonymous_memAccess,
    pub call: Expression_anonymous_call,
    pub cast: Expression_anonymous_cast,
    pub ternary: Expression_anonymous_ternary,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Expression {
    pub r#type: ExpressionType,
    pub dataType: *mut PseudoTypeInfo,
    pub anonymous: Expression_anonymous,
}

pub type StatementType = u32;
pub const STMT_ASSIGNMENT: StatementType = 0;
pub const STMT_IF: StatementType = 1;
pub const STMT_WHILE: StatementType = 2;
pub const STMT_DO_WHILE: StatementType = 3;
pub const STMT_FOR: StatementType = 4;
pub const STMT_RETURN: StatementType = 5;
pub const STMT_CALL: StatementType = 6;
pub const STMT_GOTO: StatementType = 7;
pub const STMT_LABEL: StatementType = 8;
pub const STMT_BREAK: StatementType = 9;
pub const STMT_CONTINUE: StatementType = 10;
pub const STMT_SWITCH: StatementType = 11;
pub const STMT_CASE: StatementType = 12;
pub const STMT_BLOCK: StatementType = 13;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_assignment {
    pub varName: [c_char; 256],
    pub value: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_ifStmt {
    pub condition: *mut Expression,
    pub thenBlock: *mut *mut Statement,
    pub thenCount: i32,
    pub elseBlock: *mut *mut Statement,
    pub elseCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_whileStmt {
    pub condition: *mut Expression,
    pub body: *mut *mut Statement,
    pub bodyCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_forStmt {
    pub init: *mut Statement,
    pub condition: *mut Expression,
    pub update: *mut Statement,
    pub body: *mut *mut Statement,
    pub bodyCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_returnStmt {
    pub value: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_callStmt {
    pub call: *mut Expression,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_gotoLabel {
    pub label: [c_char; 32],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_switchStmt {
    pub expr: *mut Expression,
    pub cases: *mut *mut Statement,
    pub caseCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_caseStmt {
    pub value: i64,
    pub body: *mut *mut Statement,
    pub bodyCount: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement_anonymous_block {
    pub statements: *mut *mut Statement,
    pub count: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union Statement_anonymous {
    pub assignment: Statement_anonymous_assignment,
    pub ifStmt: Statement_anonymous_ifStmt,
    pub whileStmt: Statement_anonymous_whileStmt,
    pub forStmt: Statement_anonymous_forStmt,
    pub returnStmt: Statement_anonymous_returnStmt,
    pub callStmt: Statement_anonymous_callStmt,
    pub gotoLabel: Statement_anonymous_gotoLabel,
    pub switchStmt: Statement_anonymous_switchStmt,
    pub caseStmt: Statement_anonymous_caseStmt,
    pub block: Statement_anonymous_block,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Statement {
    pub r#type: StatementType,
    pub address: u64,
    pub lineNumber: i32,
    pub anonymous: Statement_anonymous,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudoFunction {
    pub name: [c_char; 128],
    pub address: u64,
    pub size: u64,
    pub paramNames: *mut *mut c_char,
    pub paramTypes: *mut *mut PseudoTypeInfo,
    pub paramCount: i32,
    pub returnType: *mut PseudoTypeInfo,
    pub localNames: *mut *mut c_char,
    pub localTypes: *mut *mut PseudoTypeInfo,
    pub localCount: i32,
    pub statements: *mut *mut Statement,
    pub statementCount: i32,
    pub isExported: bool,
    pub isVariadic: bool,
    pub stackSize: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudocodeContext {
    pub functions: *mut *mut PseudoFunction,
    pub functionCount: i32,
    pub typeCache: *mut *mut PseudoTypeInfo,
    pub typeCacheSize: i32,
    pub symbolNames: *mut *mut c_char,
    pub symbolAddresses: *mut u64,
    pub symbolCount: i32,
    pub generateComments: bool,
    pub simplifyExpressions: bool,
    pub reconstructLoops: bool,
    pub useTypeCasting: bool,
    pub indentSize: i32,
    pub last_cmp_left: [c_char; 64],
    pub last_cmp_right: [c_char; 64],
    pub has_pending_cmp: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudocodeConfig {
    pub verbosity_level: i32,
    pub show_types: i32,
    pub show_addresses: i32,
    pub simplify_expressions: i32,
    pub infer_types: i32,
    pub use_simple_names: i32,
    pub max_inlining_depth: i32,
    pub collapse_constants: i32,
}

pub type SyntaxHighlightType = u32;
pub const HIGHLIGHT_KEYWORD: SyntaxHighlightType = 0;
pub const HIGHLIGHT_TYPE: SyntaxHighlightType = 1;
pub const HIGHLIGHT_VARIABLE: SyntaxHighlightType = 2;
pub const HIGHLIGHT_CONSTANT: SyntaxHighlightType = 3;
pub const HIGHLIGHT_COMMENT: SyntaxHighlightType = 4;
pub const HIGHLIGHT_FUNCTION: SyntaxHighlightType = 5;
pub const HIGHLIGHT_OPERATOR: SyntaxHighlightType = 6;
pub const HIGHLIGHT_REGISTER: SyntaxHighlightType = 7;
pub const HIGHLIGHT_ADDRESS: SyntaxHighlightType = 8;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SyntaxHighlight {
    pub start: i32,
    pub length: i32,
    pub r#type: SyntaxHighlightType,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PseudocodeGeneratorOutput {
    pub function_signature: [c_char; 256],
    pub pseudocode: *mut c_char,
    pub instruction_count: i32,
    pub basic_block_count: i32,
    pub variable_count: i32,
    pub complexity: i32,
    pub loop_count: i32,
    pub conditional_count: i32,
    pub syntax_highlights: *mut SyntaxHighlight,
    pub highlight_count: i32,
}

pub type RebaseType = u32;
pub const REDYNE_REBASE_TYPE_POINTER: RebaseType = 1;
pub const REDYNE_REBASE_TYPE_TEXT_ABSOLUTE32: RebaseType = 2;
pub const REDYNE_REBASE_TYPE_TEXT_PCREL32: RebaseType = 3;

pub type BindType = u32;
pub const REDYNE_BIND_TYPE_POINTER: BindType = 1;
pub const REDYNE_BIND_TYPE_TEXT_ABSOLUTE32: BindType = 2;
pub const REDYNE_BIND_TYPE_TEXT_PCREL32: BindType = 3;

pub type BindSpecialDylib = i32;
pub const REDYNE_BIND_SPECIAL_DYLIB_SELF: BindSpecialDylib = 0;
pub const REDYNE_BIND_SPECIAL_DYLIB_MAIN_EXECUTABLE: BindSpecialDylib = -1;
pub const REDYNE_BIND_SPECIAL_DYLIB_FLAT_LOOKUP: BindSpecialDylib = -2;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RebaseEntry {
    pub address: u64,
    pub r#type: RebaseType,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct BindEntry {
    pub address: u64,
    pub r#type: BindType,
    pub library_ordinal: i32,
    pub addend: i64,
    pub symbol_name: *mut c_char,
    pub symbol_flags: u8,
    pub is_weak: bool,
    pub is_lazy: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ExportEntry {
    pub address: u64,
    pub symbol_name: *mut c_char,
    pub flags: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RelocationContext {
    pub macho_ctx: *mut MachOContext,
    pub rebases: *mut RebaseEntry,
    pub rebase_count: u32,
    pub binds: *mut BindEntry,
    pub bind_count: u32,
    pub lazy_binds: *mut BindEntry,
    pub lazy_bind_count: u32,
    pub weak_binds: *mut BindEntry,
    pub weak_bind_count: u32,
    pub exports: *mut ExportEntry,
    pub export_count: u32,
    pub slide: i64,
}

pub type SymbolType = u32;
pub const SYMBOL_TYPE_UNDEFINED: SymbolType = 0;
pub const SYMBOL_TYPE_ABSOLUTE: SymbolType = 1;
pub const SYMBOL_TYPE_SECTION: SymbolType = 2;
pub const SYMBOL_TYPE_PREBOUND: SymbolType = 3;
pub const SYMBOL_TYPE_INDIRECT: SymbolType = 4;

pub type SymbolScope = u32;
pub const SYMBOL_SCOPE_LOCAL: SymbolScope = 0;
pub const SYMBOL_SCOPE_GLOBAL: SymbolScope = 1;
pub const SYMBOL_SCOPE_WEAK: SymbolScope = 2;
pub const SYMBOL_SCOPE_EXTERNAL: SymbolScope = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SymbolInfo {
    pub name: *mut c_char,
    pub address: u64,
    pub size: u64,
    pub r#type: SymbolType,
    pub scope: SymbolScope,
    pub section: u8,
    pub desc: u16,
    pub n_type: u8,
    pub is_defined: bool,
    pub is_external: bool,
    pub is_debug: bool,
    pub is_thumb: bool,
    pub is_weak: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SymbolTableContext {
    pub macho_ctx: *mut MachOContext,
    pub symbols: *mut SymbolInfo,
    pub symbol_count: u32,
    pub string_table: *mut c_char,
    pub string_table_size: u32,
    pub defined_indices: *mut u32,
    pub defined_count: u32,
    pub undefined_indices: *mut u32,
    pub undefined_count: u32,
    pub external_indices: *mut u32,
    pub external_count: u32,
    pub function_indices: *mut u32,
    pub function_count: u32,
}

pub type SecurityStatus = u32;
pub const SECURITY_STATUS_PRESENT: SecurityStatus = 0;
pub const SECURITY_STATUS_ABSENT: SecurityStatus = 1;
pub const SECURITY_STATUS_UNCERTAIN: SecurityStatus = 2;
pub const SECURITY_STATUS_NOT_APPLICABLE: SecurityStatus = 3;

pub type SecuritySeverity = u32;
pub const SECURITY_SEVERITY_INFO: SecuritySeverity = 0;
pub const SECURITY_SEVERITY_LOW: SecuritySeverity = 1;
pub const SECURITY_SEVERITY_MEDIUM: SecuritySeverity = 2;
pub const SECURITY_SEVERITY_HIGH: SecuritySeverity = 3;
pub const SECURITY_SEVERITY_CRITICAL: SecuritySeverity = 4;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SecurityFinding {
    pub name: [c_char; 64],
    pub description: [c_char; 256],
    pub status: SecurityStatus,
    pub severity: SecuritySeverity,
    pub detail: [c_char; 512],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct DangerousAPIEntry {
    pub function_name: [c_char; 128],
    pub risk_description: [c_char; 256],
    pub severity: SecuritySeverity,
    pub is_imported: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SecurityAnalysisResult {
    pub pie: SecurityFinding,
    pub arc: SecurityFinding,
    pub stack_canaries: SecurityFinding,
    pub nx_heap: SecurityFinding,
    pub nx_stack: SecurityFinding,
    pub code_signing: SecurityFinding,
    pub encryption: SecurityFinding,
    pub restrict_segment: SecurityFinding,
    pub has_dangerous_entitlements: bool,
    pub dangerous_entitlement_count: i32,
    pub dangerous_entitlements: [[c_char; 256]; 20],
    pub dangerous_apis: *mut DangerousAPIEntry,
    pub dangerous_api_count: i32,
    pub insecure_functions: *mut DangerousAPIEntry,
    pub insecure_function_count: i32,
    pub total_findings: i32,
    pub critical_count: i32,
    pub high_count: i32,
    pub medium_count: i32,
    pub low_count: i32,
    pub info_count: i32,
    pub posture_summary: [c_char; 128],
    pub posture_detail: [c_char; 1024],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StringInfo {
    pub address: u64,
    pub offset: u64,
    pub content: *mut c_char,
    pub length: u32,
    pub section: [c_char; 64],
    pub is_cstring: bool,
    pub is_unicode: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct StringContext {
    pub strings: *mut StringInfo,
    pub count: u32,
    pub capacity: u32,
}

pub type SwiftTypeKind = u32;
pub const SWIFT_TYPE_CLASS: SwiftTypeKind = 0;
pub const SWIFT_TYPE_STRUCT: SwiftTypeKind = 1;
pub const SWIFT_TYPE_ENUM: SwiftTypeKind = 2;
pub const SWIFT_TYPE_PROTOCOL: SwiftTypeKind = 3;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwiftTypeDescriptor {
    pub name: *mut c_char,
    pub mangledName: *mut c_char,
    pub kind: SwiftTypeKind,
    pub address: u64,
    pub fieldCount: u32,
    pub flags: u32,
    pub isGeneric: bool,
    pub hasVTable: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwiftProtocolConformance {
    pub typeName: *mut c_char,
    pub protocolName: *mut c_char,
    pub address: u64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwiftFieldDescriptor {
    pub name: *mut c_char,
    pub typeName: *mut c_char,
    pub ownerName: *mut c_char,
    pub isMutable: bool,
    pub isIndirect: bool,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SwiftMetadataResult {
    pub types: *mut SwiftTypeDescriptor,
    pub typeCount: u32,
    pub conformances: *mut SwiftProtocolConformance,
    pub conformanceCount: u32,
    pub fields: *mut SwiftFieldDescriptor,
    pub fieldCount: u32,
    pub totalClasses: u32,
    pub totalStructs: u32,
    pub totalEnums: u32,
    pub totalProtocols: u32,
    pub hasSwiftMetadata: bool,
}

// Each layout contains only integers, C booleans, raw pointers and aggregates
// of these types. The all-zero representation is valid for every field.
macro_rules! zero_default {
    ($($t:ty),* $(,)?) => {$(impl Default for $t {
        fn default() -> Self { unsafe { std::mem::zeroed() } }
    })*};
}
zero_default!(
    ARM64Register,
    ARM64MemoryOperand,
    ARM64Operand_anonymous,
    ARM64Operand,
    ARM64DecodedInstruction,
    ParseWarning,
    MachOHeaderInfo,
    SegmentInfo,
    SectionInfo,
    LoadCommandInfo,
    MachOContext,
    dyld_chained_fixups_header_t,
    dyld_chained_starts_in_image_t,
    dyld_chained_starts_in_segment_t,
    ChainedImportInfo,
    ChainedFixupEntry,
    ChainedFixupsResult,
    class_dump_info_t,
    category_dump_info_t,
    protocol_dump_info_t,
    class_dump_result_t,
    CodeSignatureInfo,
    EntitlementsInfo,
    DisassembledInstruction,
    DisassemblyContext,
    BasicBlock,
    CFGContext,
    ImportInfo,
    ImportList,
    ExportInfo,
    ExportList,
    LibraryList,
    objc_method_64_t,
    objc_method_list_t,
    objc_property_64_t,
    objc_property_list_t,
    objc_ivar_64_t,
    objc_ivar_list_t,
    objc_class_ro_64_t,
    objc_class_64_t,
    objc_category_64_t,
    ObjCMethodInfo,
    ObjCPropertyInfo,
    ObjCIvarInfo,
    ObjCProtocolInfo,
    ObjCClassInfo,
    ObjCCategoryInfo,
    ObjCRuntimeInfo,
    PseudocodeInstruction,
    PseudoTypeInfo,
    Expression_anonymous_constant,
    Expression_anonymous_variable,
    Expression_anonymous_binaryOp,
    Expression_anonymous_unaryOp,
    Expression_anonymous_memAccess,
    Expression_anonymous_call,
    Expression_anonymous_cast,
    Expression_anonymous_ternary,
    Expression_anonymous,
    Expression,
    Statement_anonymous_assignment,
    Statement_anonymous_ifStmt,
    Statement_anonymous_whileStmt,
    Statement_anonymous_forStmt,
    Statement_anonymous_returnStmt,
    Statement_anonymous_callStmt,
    Statement_anonymous_gotoLabel,
    Statement_anonymous_switchStmt,
    Statement_anonymous_caseStmt,
    Statement_anonymous_block,
    Statement_anonymous,
    Statement,
    PseudoFunction,
    PseudocodeContext,
    PseudocodeConfig,
    SyntaxHighlight,
    PseudocodeGeneratorOutput,
    RebaseEntry,
    BindEntry,
    ExportEntry,
    RelocationContext,
    SymbolInfo,
    SymbolTableContext,
    SecurityFinding,
    DangerousAPIEntry,
    SecurityAnalysisResult,
    StringInfo,
    StringContext,
    SwiftTypeDescriptor,
    SwiftProtocolConformance,
    SwiftFieldDescriptor,
    SwiftMetadataResult,
);
