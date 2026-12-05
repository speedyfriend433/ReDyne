#import "DisassemblerService.h"
#import "MachOHeader.h"
#import "DisassemblyEngine.h"

static NSString * const ReDyneDisassemblerErrorDomain = @"com.jian.ReDyne.Disassembler";

typedef NS_ENUM(NSInteger, ReDyneDisassemblerError) {
    ReDyneDisassemblerErrorInvalidFile = 2001,
    ReDyneDisassemblerErrorNoCodeSection = 2002,
    ReDyneDisassemblerErrorDisassemblyFailed = 2003
};

@implementation DisassemblerService

#pragma mark - Public Methods

+ (NSArray<InstructionModel *> *)disassembleFileAtPath:(NSString *)filePath
                                         progressBlock:(DisassemblyProgressBlock)progressBlock
                                                 error:(NSError **)error {
    
    if (progressBlock) {
        progressBlock(@"Opening binary...", 0.0);
    }
    
    MachOContext *macho_ctx = macho_open([filePath UTF8String], NULL);
    if (!macho_ctx || !macho_parse_header(macho_ctx) || !macho_parse_load_commands(macho_ctx)) {
        if (macho_ctx) macho_close(macho_ctx);
        if (error) {
            *error = [NSError errorWithDomain:ReDyneDisassemblerErrorDomain
                                         code:ReDyneDisassemblerErrorInvalidFile
                                     userInfo:@{NSLocalizedDescriptionKey: @"Invalid Mach-O file"}];
        }
        return nil;
    }
    
    macho_extract_segments(macho_ctx);
    macho_extract_sections(macho_ctx);
    
    if (progressBlock) {
        progressBlock(@"Loading code section...", 0.2);
    }
    
    DisassemblyContext *disasm_ctx = disasm_create(macho_ctx);
    if (!disasm_ctx) {
        macho_close(macho_ctx);
        if (error) {
            *error = [NSError errorWithDomain:ReDyneDisassemblerErrorDomain
                                         code:ReDyneDisassemblerErrorDisassemblyFailed
                                     userInfo:@{NSLocalizedDescriptionKey: @"Failed to create disassembly context"}];
        }
        return nil;
    }
    
    if (!disasm_load_section(disasm_ctx, "__text")) {
        disasm_free(disasm_ctx);
        macho_close(macho_ctx);
        if (error) {
            *error = [NSError errorWithDomain:ReDyneDisassemblerErrorDomain
                                         code:ReDyneDisassemblerErrorNoCodeSection
                                     userInfo:@{NSLocalizedDescriptionKey: @"No __text section found"}];
        }
        return nil;
    }
    
    if (progressBlock) {
        progressBlock(@"Disassembling instructions...", 0.4);
    }
    
    uint32_t count = disasm_all(disasm_ctx);

    if (count == 0) {
        disasm_free(disasm_ctx);
        macho_close(macho_ctx);
        return @[];
    }
    
    if (progressBlock) {
        progressBlock(@"Building instruction models...", 0.8);
    }
    
    NSMutableArray<InstructionModel *> *instructions = [NSMutableArray arrayWithCapacity:count];
    for (uint32_t i = 0; i < count; i++) {
        InstructionModel *model = [self createInstructionModelFromDisasm:&disasm_ctx->instructions[i]];
        [instructions addObject:model];
    }
    
    if (progressBlock) {
        progressBlock(@"Complete!", 1.0);
    }
    
    disasm_free(disasm_ctx);
    macho_close(macho_ctx);
    
    return instructions;
}

+ (NSArray<InstructionModel *> *)disassembleFileAtPath:(NSString *)filePath
                                           startAddress:(uint64_t)startAddress
                                             endAddress:(uint64_t)endAddress
                                                  error:(NSError **)error {
    
    MachOContext *macho_ctx = macho_open([filePath UTF8String], NULL);
    if (!macho_ctx || !macho_parse_header(macho_ctx) || !macho_parse_load_commands(macho_ctx)) {
        if (macho_ctx) macho_close(macho_ctx);
        if (error) {
            *error = [NSError errorWithDomain:ReDyneDisassemblerErrorDomain
                                         code:ReDyneDisassemblerErrorInvalidFile
                                     userInfo:@{NSLocalizedDescriptionKey: @"Invalid Mach-O file"}];
        }
        return nil;
    }
    
    macho_extract_segments(macho_ctx);
    macho_extract_sections(macho_ctx);
    
    DisassemblyContext *disasm_ctx = disasm_create(macho_ctx);
    if (!disasm_ctx || !disasm_load_section(disasm_ctx, "__text")) {
        if (disasm_ctx) disasm_free(disasm_ctx);
        macho_close(macho_ctx);
        if (error) {
            *error = [NSError errorWithDomain:ReDyneDisassemblerErrorDomain
                                         code:ReDyneDisassemblerErrorNoCodeSection
                                     userInfo:@{NSLocalizedDescriptionKey: @"No __text section found"}];
        }
        return nil;
    }
    
    uint32_t count = disasm_range(disasm_ctx, startAddress, endAddress);
    
    if (count == 0) {
        disasm_free(disasm_ctx);
        macho_close(macho_ctx);
        return @[];
    }
    
    NSMutableArray<InstructionModel *> *instructions = [NSMutableArray arrayWithCapacity:count];
    for (uint32_t i = 0; i < count; i++) {
        InstructionModel *model = [self createInstructionModelFromDisasm:&disasm_ctx->instructions[i]];
        [instructions addObject:model];
    }
    
    disasm_free(disasm_ctx);
    macho_close(macho_ctx);
    
    return instructions;
}

+ (NSArray<FunctionModel *> *)extractFunctionsFromInstructions:(NSArray<InstructionModel *> *)instructions
                                                        symbols:(NSArray<SymbolModel *> *)symbols {
    
    NSMutableArray<FunctionModel *> *functions = [NSMutableArray array];
    
    NSMutableDictionary<NSNumber *, SymbolModel *> *symbolsByAddress = [NSMutableDictionary dictionary];
    for (SymbolModel *sym in symbols) {
        if (sym.isFunction) {
            symbolsByAddress[@(sym.address)] = sym;
        }
    }
    
    FunctionModel *currentFunction = nil;
    NSMutableArray<InstructionModel *> *currentInstructions = nil;
    
    for (InstructionModel *inst in instructions) {
        if (inst.isFunctionStart || symbolsByAddress[@(inst.address)]) {
            if (currentFunction) {
                currentFunction.instructions = [currentInstructions copy];
                currentFunction.instructionCount = (uint32_t)currentInstructions.count;
                [functions addObject:currentFunction];
            }
            
            currentFunction = [[FunctionModel alloc] init];
            currentFunction.startAddress = inst.address;
            
            SymbolModel *sym = symbolsByAddress[@(inst.address)];
            currentFunction.name = sym ? sym.name : [NSString stringWithFormat:@"sub_%llx", inst.address];
            
            currentInstructions = [NSMutableArray array];
        }
        
        if (currentFunction) {
            [currentInstructions addObject:inst];
            currentFunction.endAddress = inst.address + 4;
            
            if (inst.isFunctionEnd) {
                currentFunction.instructions = [currentInstructions copy];
                currentFunction.instructionCount = (uint32_t)currentInstructions.count;
                [functions addObject:currentFunction];
                
                currentFunction = nil;
                currentInstructions = nil;
            }
        }
    }
    
    if (currentFunction && currentInstructions.count > 0) {
        currentFunction.endAddress = [currentInstructions lastObject].address + 4;
        currentFunction.instructions = [currentInstructions copy];
        currentFunction.instructionCount = (uint32_t)currentInstructions.count;
        [functions addObject:currentFunction];
    }
    
    return functions;
}

#pragma mark - Private Helpers

+ (InstructionModel *)createInstructionModelFromDisasm:(DisassembledInstruction *)disasm {
    InstructionModel *model = [[InstructionModel alloc] init];
    
    model.address = disasm->address;
    model.hexBytes = [NSString stringWithFormat:@"%08X", disasm->raw_bytes];
    model.mnemonic = [NSString stringWithUTF8String:disasm->mnemonic];
    model.operands = [NSString stringWithUTF8String:disasm->operands];
    model.fullDisassembly = [NSString stringWithUTF8String:disasm->full_disasm];
    
    if (disasm->comment[0] != '\0') {
        model.comment = [NSString stringWithUTF8String:disasm->comment];
    }
    
    model.category = [NSString stringWithUTF8String:disasm_category_string(disasm->category)];
    
    if (disasm->branch_type != BRANCH_NONE) {
        model.branchType = [NSString stringWithUTF8String:disasm_branch_type_string(disasm->branch_type)];
    }
    
    model.hasBranch = disasm->has_branch;
    model.hasBranchTarget = disasm->has_branch_target;
    model.branchTarget = disasm->branch_target;
    model.isFunctionStart = disasm->is_function_start;
    model.isFunctionEnd = disasm->is_function_end;
    
    return model;
}

@end

