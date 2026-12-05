#include "PseudocodeGenerator.h"
#include "ClassDumpC.h"
#include "ObjCParser.h"
#include "SymbolTable.h"
#include <assert.h>
#include <stdlib.h>
#include <string.h>
#include <mach-o/loader.h>
#include <mach-o/nlist.h>
#include <mach-o/fat.h>
#include <libkern/OSByteOrder.h>
#include <unistd.h>

static void expect(char *actual, const char *expected) {
    if (!actual || strcmp(actual, expected)) {
        fprintf(stderr, "Expected <%s>, got <%s>\n", expected, actual ? actual : "NULL");
        abort();
    }
    free(actual);
}

static void test_encodings(void) {
    expect(class_dump_decode_type_encoding("v24@0:8@16"), "void");
    expect(class_dump_decode_type_encoding("@\"Service\""), "Service *");
    expect(class_dump_decode_type_encoding("@\"<NSCopying>\""), "id<NSCopying>");
    expect(class_dump_decode_type_encoding("r^^i"), "const int * *");
    expect(class_dump_decode_type_encoding("[12^{Point=dd}]"), "struct Point *[12]");
    expect(class_dump_decode_type_encoding("@?"), "id /* block */");
    expect(class_dump_generate_method_signature("setObject:count:", "v32@0:8@\"Service\"16Q24", false),
           "- (void)setObject:(Service *)arg1 count:(unsigned long long)arg2");
    expect(class_dump_generate_method_signature("take:handler:", "v@:^i@?", true),
           "+ (void)take:(int *)arg1 handler:(id /* block */)arg2");
    expect(class_dump_generate_method_signature("consume:next:", "v48@0:8{Pair=[2i]d}16@40", false),
           "- (void)consume:(struct Pair)arg1 next:(id)arg2");
    expect(class_dump_generate_property_signature("enabled", "TB,N,R,V_enabled"), "@property (nonatomic, readonly) BOOL enabled");
    expect(class_dump_generate_property_signature("title", "T@\"NSString\",C,N,GdisplayTitle,SsetDisplayTitle:,V_title"),
           "@property (copy, nonatomic, getter=displayTitle, setter=setDisplayTitle:) NSString * title");
    expect(class_dump_generate_property_signature("thing", "T@\"ClassWithNRC\",V_thing"), "@property ClassWithNRC * thing");
    expect(class_dump_generate_ivar_signature("_count", "Q"), "unsigned long long _count");
    expect(class_dump_generate_ivar_signature("_values", "[3i]"), "int _values[3]");
}

static void add(PseudocodeGenerator *g, uint64_t address, const char *mn, const char *ops) {
    PseudocodeInstruction i = {.address=address};
    snprintf(i.mnemonic,sizeof(i.mnemonic),"%s",mn);
    snprintf(i.operands,sizeof(i.operands),"%s",ops);
    pseudocode_generator_add_instruction(g,&i);
}
static void contains(const char *text, const char *part) {
    if (!strstr(text, part)) { fprintf(stderr,"Missing <%s> in:\n%s\n",part,text); abort(); }
}

static void test_pseudocode(void) {
    PseudocodeGenerator *g = pseudocode_generator_create(); assert(g);
    add(g,0x1000,"CMP","x0, #3");
    add(g,0x1004,"B.EQ","#0x1014");
    add(g,0x1008,"CBNZ","x1, #0x1014");
    add(g,0x100c,"TBZ","x2, #63, #0x1000");
    add(g,0x1010,"b","#0x1018");
    add(g,0x1014,"mov","x0, #7");
    add(g,0x1018,"ret","");
    assert(pseudocode_generator_generate(g));
    PseudocodeGeneratorOutput *out = pseudocode_generator_get_output(g);
    contains(out->pseudocode,"nzcv = flags_CMP(x0, 3)");
    contains(out->pseudocode,"condition_EQ(nzcv)");
    contains(out->pseudocode,"if (x1 != 0)");
    contains(out->pseudocode,"1ULL << 63");
    contains(out->pseudocode,"goto LAB_00001014;");
    contains(out->pseudocode,"LAB_00001018:;");
    assert(out->conditional_count == 3 && out->complexity == 4 && out->loop_count == 1);
    assert(out->basic_block_count == 6);
    assert(pseudocode_generator_generate(g)); // output/IR ownership must survive regeneration
    pseudocode_generator_destroy(g);

    g=pseudocode_generator_create();
    add(g,0x2000,"str","w0, [x1, #-4]");
    add(g,0x2004,"ldr","w2, [x1]");
    add(g,0x2008,"bl","_work");
    add(g,0x200c,"ldp","x29, x30, [sp], #16");
    add(g,0x2010,"ret","");
    assert(pseudocode_generator_generate(g));
    out=pseudocode_generator_get_output(g);
    contains(out->pseudocode,"*(uint32_t *)((uint8_t *)x1 + (-4)) = w0;");
    contains(out->pseudocode,"w2 = *(uint32_t *)((uint8_t *)x1 + (0));");
    contains(out->pseudocode,"x0 = work(/* arguments unresolved */);");
    contains(out->pseudocode,"__asm__(\"ldp x29, x30, [sp], #16\")");
    assert(out->basic_block_count == 1);
    pseudocode_generator_destroy(g);

    g=pseudocode_generator_create();
    add(g,0x3000,"mov","x0, #0");
    add(g,0x3004,"add","x0, x0, #1");
    add(g,0x3008,"cmp","x0, #10");
    add(g,0x300c,"b.ne","#0x3004");
    add(g,0x3010,"cbz","x1, #0x3018");
    add(g,0x3014,"mov","x0, #42");
    add(g,0x3018,"ret","");
    assert(pseudocode_generator_generate(g));
    out=pseudocode_generator_get_output(g);
    contains(out->pseudocode,"do {\n");
    contains(out->pseudocode,"} while (condition_ne(nzcv));");
    contains(out->pseudocode,"if (!(x1 == 0))");
    contains(out->pseudocode,"x0 = 0x2a;");
    pseudocode_generator_destroy(g);

    g=pseudocode_generator_create();
    for (int i=0;i<10000;i++) add(g,0x4000+4*i,"add","x0, x0, #1");
    add(g,0x4000+40000,"ret","");
    assert(pseudocode_generator_generate(g));
    out=pseudocode_generator_get_output(g);
    assert(strlen(out->pseudocode)>200000);
    contains(out->pseudocode,"return x0;");
    for (int i=0;i<out->highlight_count;i++) assert(out->syntax_highlights[i].start+out->syntax_highlights[i].length <= strlen(out->pseudocode));
    pseudocode_generator_destroy(g);
}

static void put64(unsigned char *data, size_t off, uint64_t value) { memcpy(data+off,&value,8); }
static void put32(unsigned char *data, size_t off, uint32_t value) { memcpy(data+off,&value,4); }
#define VA(off) (0x100000000ULL+(off))
static void make_fixture(unsigned char data[2048], bool small, bool direct) {
    memset(data,0,2048);
    struct mach_header_64 mh={.magic=MH_MAGIC_64,.cputype=CPU_TYPE_ARM64,.filetype=MH_DYLIB,.ncmds=1,
        .sizeofcmds=sizeof(struct segment_command_64)+sizeof(struct section_64)};
    memcpy(data,&mh,sizeof(mh));
    struct segment_command_64 sc={.cmd=LC_SEGMENT_64,.cmdsize=mh.sizeofcmds,.vmaddr=VA(0),.vmsize=2048,.filesize=2048,.nsects=1};
    strcpy(sc.segname,"__DATA"); memcpy(data+sizeof(mh),&sc,sizeof(sc));
    struct section_64 sec={.addr=VA(0x200),.size=8,.offset=0x200};
    strcpy(sec.segname,"__DATA"); memcpy(sec.sectname,"__objc_classlist",16);
    memcpy(data+sizeof(mh)+sizeof(sc),&sec,sizeof(sec));
    put64(data,0x200,VA(0x240)); // class list
    put64(data,0x240+32,VA(0x280)); // class data pointer
    put64(data,0x280+24,VA(0x500)); // class name
    put64(data,0x280+32,VA(0x300)); // methods
    put64(data,0x280+48,VA(0x440)); // ivars
    put64(data,0x280+64,VA(0x400)); // properties
    strcpy((char*)data+0x500,"Fixture");
    strcpy((char*)data+0x380,"setCount:"); strcpy((char*)data+0x3c0,"v24@0:8Q16");
    put32(data,0x300,(small ? 0x8000000c : 24) | (direct ? 0x40000000 : 0)); put32(data,0x304,1);
    if (small) {
        put32(data,0x308,(uint32_t)((direct ? 0x380 : 0x340)-0x308));
        put32(data,0x30c,0x3c0-0x30c); put32(data,0x310,0x600-0x310);
        put64(data,0x340,VA(0x380));
    } else { put64(data,0x308,VA(0x380)); put64(data,0x310,VA(0x3c0)); put64(data,0x318,VA(0x600)); }
    put32(data,0x400,16); put32(data,0x404,1);
    put64(data,0x408,VA(0x520)); put64(data,0x410,VA(0x530));
    strcpy((char*)data+0x520,"count"); strcpy((char*)data+0x530,"TQ,N,V_count");
    put32(data,0x440,32); put32(data,0x444,1);
    put64(data,0x448,VA(0x570)); put64(data,0x450,VA(0x550)); put64(data,0x458,VA(0x560));
    strcpy((char*)data+0x550,"_count"); strcpy((char*)data+0x560,"Q");
}

static void test_runtime(void) {
    unsigned char data[2048];
    for (int variant=0;variant<3;variant++) {
        make_fixture(data,variant>0,variant==2);
        class_dump_result_t *result=calloc(1,sizeof(*result));
        analyze_objc_runtime_sections((char*)data,sizeof(data),result);
        assert(result->classCount==1);
        class_dump_info_t *c=&result->classes[0];
        assert(c->instanceMethodCount==1 && c->ivarCount==1 && c->propertyCount==1);
        char *header=class_dump_generate_class_header(c);
        contains(header,"- (void)setCount:(unsigned long long)arg1;");
        contains(header,"@property (nonatomic) unsigned long long count;");
        contains(header,"unsigned long long _count;"); free(header);
        class_dump_free_result(result);

        // Exercise the FILE-backed parser used by the UI against the same ABI fixtures.
        FILE *f=tmpfile(); assert(f); assert(fwrite(data,1,sizeof(data),f)==sizeof(data));
        SegmentInfo seg={.vmaddr=VA(0),.vmsize=sizeof(data),.filesize=sizeof(data)};
        SectionInfo sec={.addr=VA(0x200),.offset=0x200,.size=8};
        strcpy(sec.segname,"__DATA"); memcpy(sec.sectname,"__objc_classlist",16);
        MachOContext ctx={.file=f,.file_size=sizeof(data),.segments=&seg,.segment_count=1,.sections=&sec,.section_count=1};
        ctx.header.is_64bit=true;
        ObjCRuntimeInfo *info=objc_parse_runtime(&ctx); assert(info && info->class_count==1);
        assert(info->classes[0].instance_method_count==1);
        ObjCMethodInfo method=info->classes[0].instance_methods[0];
        assert(!strcmp(method.name,"setCount:") && !strcmp(method.types,"v24@0:8Q16") && method.implementation==VA(0x600));
        objc_free_runtime_info(info); fclose(f);
    }
    // Protocol-only images should be discoverable even without a class list.
    make_fixture(data,true,true);
    struct section_64 protocolSection={.addr=VA(0x200),.size=8,.offset=0x200};
    strcpy(protocolSection.segname,"__AUTH_CONST");
    memcpy(protocolSection.sectname,"__objc_protolist",16);
    memcpy(data+sizeof(struct mach_header_64)+sizeof(struct segment_command_64),&protocolSection,sizeof(protocolSection));
    memset(data+0x240,0,80);
    put64(data,0x200,VA(0x240)); put64(data,0x248,VA(0x500));
    put64(data,0x258,VA(0x300)); // required instance methods
    put64(data,0x270,VA(0x300)); // optional class methods
    put32(data,0x280,80); // protocol size after eight pointer fields
    class_dump_result_t *protocolResult=calloc(1,sizeof(*protocolResult));
    analyze_objc_runtime_sections((char*)data,sizeof(data),protocolResult);
    assert(protocolResult->classCount==0 && protocolResult->protocolCount==1);
    char *protocolHeader=class_dump_generate_protocol_header(&protocolResult->protocols[0]);
    contains(protocolHeader,"- (void)setCount:(unsigned long long)arg1;");
    contains(protocolHeader,"@optional\n+ (void)setCount:(unsigned long long)arg1;");
    free(protocolHeader); class_dump_free_result(protocolResult);
    FILE *protocolFile=tmpfile(); assert(protocolFile); fwrite(data,1,sizeof(data),protocolFile);
    SegmentInfo protocolSegment={.vmaddr=VA(0),.vmsize=sizeof(data),.filesize=sizeof(data)};
    SectionInfo protocolInfo={.addr=VA(0x200),.offset=0x200,.size=8};
    strcpy(protocolInfo.segname,"__AUTH_CONST"); memcpy(protocolInfo.sectname,"__objc_protolist",16);
    MachOContext protocolContext={.file=protocolFile,.file_size=sizeof(data),.segments=&protocolSegment,.segment_count=1,.sections=&protocolInfo,.section_count=1};
    assert(objc_has_runtime_data(&protocolContext));
    ObjCRuntimeInfo *protocolRuntime=objc_parse_runtime(&protocolContext);
    assert(protocolRuntime && protocolRuntime->class_count==0 && protocolRuntime->protocol_count==1);
    assert(protocolRuntime->protocols[0].method_count==2);
    assert(protocolRuntime->protocols[0].methods[1].is_class_method);
    objc_free_runtime_info(protocolRuntime); fclose(protocolFile);
    make_fixture(data,true,true);
    // Fat slice-relative offsets must resolve within the selected slice.
    unsigned char fat[6144]={0};
    struct fat_header fh={OSSwapHostToBigInt32(FAT_MAGIC),OSSwapHostToBigInt32(1)};
    struct fat_arch fa={.cputype=OSSwapHostToBigInt32(CPU_TYPE_ARM64),.offset=OSSwapHostToBigInt32(4096),.size=OSSwapHostToBigInt32(2048)};
    memcpy(fat,&fh,sizeof(fh)); memcpy(fat+sizeof(fh),&fa,sizeof(fa)); memcpy(fat+4096,data,sizeof(data));
    class_dump_result_t *result=calloc(1,sizeof(*result));
    analyze_objc_runtime_sections((char*)fat,sizeof(fat),result); assert(result->classCount==1); class_dump_free_result(result);

    char path[]="/private/tmp/redyne-fixture-XXXXXX"; int fd=mkstemp(path); assert(fd>=0);
    assert(write(fd,data,sizeof(data))==sizeof(data)); close(fd);
    char *header=class_dump_generate_header(path); assert(header);
    contains(header,"@interface Fixture"); contains(header,"setCount:(unsigned long long)arg1"); free(header); unlink(path);

    // Previously a fixed 4096-byte allocation overflowed on large method lists.
    class_dump_info_t c={.className="Large",.instanceMethodCount=5000};
    c.instanceMethods=calloc(c.instanceMethodCount,sizeof(char*));
    for (unsigned i=0;i<c.instanceMethodCount;i++) c.instanceMethods[i]="- (void)method";
    header=class_dump_generate_class_header(&c); assert(header && strlen(header)>80000); free(header); free(c.instanceMethods);

    put32(fat, sizeof(struct fat_header)+8, 0); // self-referencing fat slice must be rejected
    result=calloc(1,sizeof(*result)); analyze_objc_runtime_sections((char*)fat,sizeof(fat),result);
    assert(result->classCount==0); class_dump_free_result(result);

    // Truncated inputs and load commands must never escape the mapped bytes.
    for (size_t n=0;n<sizeof(data);n++) {
        result=calloc(1,sizeof(*result)); analyze_objc_runtime_sections((char*)data,n,result); class_dump_free_result(result);
    }
}

static void test_partial_metadata_and_symbols(void) {
    unsigned char data[2048];
    make_fixture(data, false, false);
    struct mach_header_64 mh;
    memcpy(&mh, data, sizeof(mh));
    size_t table = sizeof(mh) + mh.sizeofcmds;
    struct symtab_command cmd = { .cmd = LC_SYMTAB, .cmdsize = sizeof(cmd), .symoff = 0x660,
        .nsyms = 2, .stroff = 0x700, .strsize = 100 };
    memcpy(data + table, &cmd, sizeof(cmd));
    mh.ncmds++;
    mh.sizeofcmds += sizeof(cmd);
    memcpy(data, &mh, sizeof(mh));

    const char names[] = "\0_OBJC_CLASS_$_DefinedOnly\0_OBJC_CLASS_$_Imported";
    memcpy(data + cmd.stroff, names, sizeof(names));
    struct nlist_64 entries[2] = {
        { .n_un.n_strx = 1, .n_type = N_SECT | N_EXT, .n_sect = 1, .n_value = VA(0x200) },
        { .n_un.n_strx = sizeof("_OBJC_CLASS_$_DefinedOnly") + 1, .n_type = N_UNDF | N_EXT }
    };
    memcpy(data + cmd.symoff, entries, sizeof(entries));
    // Exercise non-lazy metadata and a repeated pointer to the same class.
    struct section_64 sec;
    size_t sectionOffset = sizeof(mh) + sizeof(struct segment_command_64);
    memcpy(&sec, data + sectionOffset, sizeof(sec));
    memcpy(sec.sectname, "__objc_nlclslist", 16);
    sec.size = 16;
    memcpy(data + sectionOffset, &sec, sizeof(sec));
    put64(data, 0x208, VA(0x240));

    char path[] = "/private/tmp/redyne-partial-XXXXXX";
    int fd = mkstemp(path);
    assert(fd >= 0 && write(fd, data, sizeof(data)) == sizeof(data));
    close(fd);
    class_dump_result_t *result = class_dump_binary(path);
    assert(result && result->classCount == 2);
    char *header = class_dump_render_header(result);
    contains(header, "@interface Fixture");
    contains(header, "@interface DefinedOnly");
    assert(!strstr(header, "Imported"));
    free(header);
    class_dump_free_result(result);
    unlink(path);
}

static void test_compiled_headers(const char *path) {
    char *header = class_dump_generate_header(path);
    assert(header);
    contains(header, "@interface FixtureOwner : NSObject");
    contains(header, "@protocol FixtureProtocol");
    contains(header, "int _value;");
    contains(header, "@property (class, readonly, nonatomic) int capacity;");
    contains(header, "@property (readonly, nonatomic) int value;");
    contains(header, "@optional\n- (void)resetValue;");
    contains(header, "@interface NSString (FixtureExtras)");
    contains(header, "@interface NSArray (FixtureExtras)");
    contains(header, "- (int)fixtureLength;");
    contains(header, "- (int)fixtureCount;");
    assert(!strstr(header, "@interface FabricatedFromLiteral"));
    assert(!strstr(header, "@interface NSObject\n"));
    free(header);

    MachOContext *file = macho_open(path, NULL);
    assert(file && macho_parse_header(file) && macho_parse_load_commands(file));
    assert(macho_extract_segments(file) && macho_extract_sections(file));
    SymbolTableContext *symbols = symbol_table_create(file);
    assert(symbols && symbol_table_parse(symbols));
    int32_t index = symbol_table_find_by_name(symbols, "_fixture_multi_exit");
    assert(index >= 0);
    uint64_t start = symbols->symbols[index].address;
    DisassemblyContext *disasm = disasm_create(file);
    assert(disasm && disasm_load_section(disasm, "__text") && disasm_all(disasm));
    int32_t first = disasm_find_by_address(disasm, start);
    assert(first >= 0 && (uint32_t)first + 4 < disasm->instruction_count);
    assert(disasm->instructions[first].is_function_start);
    assert(!disasm->instructions[first + 2].is_function_end); // early RET
    assert(disasm->instructions[first + 4].is_function_end); // final RET
    disasm_free(disasm);
    symbol_table_free(symbols);
    macho_close(file);
}

int main(int argc, char **argv) {
    assert(argc == 2);
    test_encodings();
    test_pseudocode();
    test_runtime();
    test_partial_metadata_and_symbols();
    test_compiled_headers(argv[1]);
    puts("Analysis engine tests passed");
}
