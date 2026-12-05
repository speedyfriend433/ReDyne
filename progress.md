# ReDyne progress

## December 5, 2026 — Core and interface optimization

### Objective-C headers

Open **Results → Export Analysis → Objective-C Headers (.h)** to share one header containing the recovered classes, categories and protocols. **Copy @interface** on a class uses the same Rust formatter and includes its ivars, properties and method signatures.

The ARM64 slice of `AllFLEXing.dylib` was checked by comparing declaration names against the class, category and protocol lists printed by `otool -arch arm64 -ov`. Category identity includes both the owner and the category name. Forward declarations are excluded from the counts.

| Declaration | Apple runtime listing | Before | Current |
| --- | ---: | ---: | ---: |
| Classes | 164 | 164 | 164 |
| Categories | 42 | 34 | 42 |
| Protocols | 51 | 51 | 51 |

All 257 names match. A second check compared the method kind, owning class and selector for each uniquely named implementation in the tool output. All 3,150 combinations appear in the header when category methods are counted under their owning class. Thirteen declaration lines still contain an unresolved `unknown_type`.

The earlier output gave 20 categories an unknown owner and merged eight entries. The exporter now reads classic dyld binds and defined symbols to recover owners. It reads non-lazy metadata lists, deduplicates repeated pointers and supplements partial metadata with section-defined symbols. Ordinary strings and undefined imports cannot create class declarations. The sample header grew from 237,422 to 247,189 bytes, including 49 additional method declarations and 106 additional property declarations.

A compiler-built fixture covers a protocol property, an optional method, a class property, an ivar and two categories with the same name on different imported classes. The fixture also passes after removing local symbols. Original header filenames, comments, macros and source absent from the binary cannot be recovered. The inventory comparison establishes declaration coverage for this slice. Member fidelity across other binaries and pointer formats remains open.

### Pseudocode and functions

The **Pseudocode** screen opens a function picker. Function details also provides a **Pseudocode** action on ARM64. The app passes instruction addresses, mnemonics and operands directly to the Rust generator. The byte-input path decodes ARM64 words directly into the generator.

Named lookup matches defined code symbols in the text section. The engine uses linker function-start records when available, which keeps instructions after an early return in the same function. Without those records, the disassembler uses boundary heuristics. Wide-immediate moves preserve the destination width, shift and retained bits. Unsupported lifts keep their assembly or raw word visible.

Regression checks change a machine-code immediate and assert that the emitted assignment changes. Two separately compiled functions return 17 and 37. Their named outputs contain only their respective constants. A two-exit fixture checks both return paths, and an undecodable word survives in the output. Signatures and call intrinsics use register-level conventions. Original parameter types, variable names and return types can require additional evidence.

### Performance

Release-mode Rust and optimized Swift were measured on an Apple M4 against commit `a4a4599`. Each result is the median of 32 warm samples per revision. Four process pairs alternated the revision order and discarded the first run of each process.

| Operation | Before | Current | Speedup |
| --- | ---: | ---: | ---: |
| Open the sample, parse its metadata and render the complete header | 4.238 ms | 3.620 ms | 1.17× |
| Generate pseudocode and highlighting from 4,096 ARM64 words | 17.628 ms | 1.846 ms | 9.55× |

The header benchmark calls `class_dump_generate_header` on sample SHA-256 `3f56615f5ac51914f22fe2bcea459ed92f36e224cb89e7fb8fade5ab5df571d0`. The pseudocode benchmark calls `PseudocodeService.generatePseudocode(fromBytes:startAddress:)` at `0x1000` with 4,095 repetitions of `add x0, x0, #1` followed by `ret`. Both revisions produced identical 143,466-byte pseudocode on that workload. These timings cover the named operations on this machine.

Small Mach-O slices now use one bounded read for header inspection. Larger slices retain paged reads. CFG construction retains each block's final instruction, eliminating a scan of the instruction list for each block. Class search sorts the inventory once per results screen.

### Interface checks

The analysis screens use UIKit in Swift. Class summary labels adapt to accessibility text sizes. Pseudocode statistics wrap and align with the code, and the function detail screen uses one scroll view. The function picker shows each row's address and instruction count. Pseudocode settings expose type display, address display and branch structuring.

Hosted Mac Catalyst tests checked the class summary and pseudocode views at 320, 390 and 1,024 points with standard and accessibility text. They check label fit, alignment and available code space. A compact pseudocode rendering was also inspected. A hosted integration check opened a compiler-built dylib through the app services, rendered the combined and per-class headers, and lifted both return paths of the selected function. Physical iPhone and iPad interaction and VoiceOver remain separate coverage items.

## Roadmap

| Priority | Planned work | Completion check |
| --- | --- | --- |
| 1 | Expand stripped and chained-fixup Objective-C coverage, including authenticated pointers and category class properties | Compare owner names, selectors, property attributes and ivars against independent tool output for each fixture and architecture. |
| 2 | Extend ARM64 lifting and distinguish inferred types from confirmed types | Add compiler-built fixtures for signed arithmetic, SIMD, memory writeback and indirect calls. Check operand changes and preserve unsupported forms. |
| 3 | Measure cold opens, peak memory and large real-world functions | Record distributions for whole-file analysis and per-function generation across multiple file sizes and device classes. |
| 4 | Expand interface coverage | Run the layout tests in CI and exercise file selection, header sharing, function selection and VoiceOver on iPhone and iPad. |
| 5 | Evaluate x86-64 pseudocode | Establish decoder and semantic fixtures before enabling the action for Intel binaries. |

## Change log

| Date | Milestone |
| --- | --- |
| December 5, 2026 | Published version 2.3.0 with a universal Mac Catalyst app and unsigned iOS IPA. Both downloaded archives matched the published SHA-256 files. [GitHub release](https://github.com/speedyfriend433/ReDyne/releases/tag/2.3.0) |
| December 5, 2026 | Verified Objective-C inventory, added header export and function selection, optimized class dumping and pseudocode generation, and added native and layout regression coverage. |
| Earlier baseline | The Rust engine powers the iOS and Mac Catalyst apps. Release 2.2.2 corrected the repeated file-access prompt on macOS. Commit `a4a4599` removed retired native sources. |

Run the engine and service regressions with `sh ReDyne/Tests/Native/run.sh` on macOS with Xcode and Rust installed. The layout checks live in `ReDyne/ReDyneTests/AnalysisLayoutTests.swift`.
