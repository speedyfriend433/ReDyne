import Foundation

public class PseudocodeService {
    
    // MARK: - Singleton
    public static let shared = PseudocodeService()
    
    // MARK: - Properties
    private var generators: [String: OpaquePointer] = [:]
    private let queue = DispatchQueue(label: "com.redyne.pseudocode", qos: .userInitiated)
    
    // MARK: - Configuration
    public struct Configuration {
        var verbosityLevel: Int32 = 2
        var showTypes: Bool = true
        var showAddresses: Bool = true
        var simplifyExpressions: Bool = true
        var inferTypes: Bool = true
        var useSimpleNames: Bool = true
        var maxInliningDepth: Int32 = 3
        var collapseConstants: Bool = true
        
        var toCConfig: PseudocodeConfig {
            return PseudocodeConfig(
                verbosity_level: verbosityLevel,
                show_types: showTypes ? 1 : 0,
                show_addresses: showAddresses ? 1 : 0,
                simplify_expressions: simplifyExpressions ? 1 : 0,
                infer_types: inferTypes ? 1 : 0,
                use_simple_names: useSimpleNames ? 1 : 0,
                max_inlining_depth: maxInliningDepth,
                collapse_constants: collapseConstants ? 1 : 0
            )
        }
    }
    
    public var configuration = Configuration()
    
    // MARK: - Initialization
    private init() {}
    
    deinit {
        cleanup()
    }
    
    // MARK: - Public API
    
    public func generatePseudocode(
        from disassembly: String,
        startAddress: UInt64,
        functionName: String? = nil
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        return queue.sync {
            let generator = pseudocode_generator_create()
            guard let generator = generator else {
                return .failure(.initializationFailed)
            }
            
            defer {
                pseudocode_generator_destroy(generator)
            }
            
            var config = configuration.toCConfig
            pseudocode_generator_set_config(generator, &config)
            
            let lines = disassembly.components(separatedBy: .newlines)
            var address = startAddress
            
            for line in lines where !line.isEmpty {
                let trimmed = line.trimmingCharacters(in: .whitespaces)
                if trimmed.isEmpty { continue }
                
                if var instruction = parseInstruction(trimmed, address: &address) {
                    pseudocode_generator_add_instruction(generator, &instruction)
                }
            }
            
            if let name = functionName {
                name.withCString { ptr in
                    var namePtr: UnsafePointer<CChar>? = ptr
                    withUnsafeMutablePointer(to: &namePtr) { ptrToPtr in
                        pseudocode_generator_set_function_name(generator, ptrToPtr)
                    }
                }
            }
            
            if pseudocode_generator_generate(generator) == 0 {
                return .failure(.generationFailed)
            }
            
            let output = pseudocode_generator_get_output(generator)
            guard let output = output else {
                return .failure(.noOutput)
            }
            
            let result = PseudocodeOutput(from: output.pointee)
            return .success(result)
        }
    }

    public func generatePseudocode(
        forSymbol symbolName: String,
        inBinary binaryPath: String
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        do {
            let instructions = try DisassemblerService.disassembleFile(
                atPath: binaryPath,
                progressBlock: nil
            )
            
            guard !instructions.isEmpty else {
                return .failure(.parsingFailed("No instructions found in binary"))
            }
            
            return generateFromInstructions(instructions, symbolName: symbolName)
        } catch {
            return .failure(.parsingFailed("Failed to disassemble binary: \(error.localizedDescription)"))
        }
    }
    
    private func generateFromInstructions(
        _ instructions: [InstructionModel],
        symbolName: String
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        
        guard let function = instructions.first(where: { instruction in
            instruction.comment?.contains(symbolName) == true ||
            instruction.fullDisassembly.contains(symbolName)
        }) else {
            return .failure(.parsingFailed("Symbol '\(symbolName)' not found in binary"))
        }

        // Extract function instructions using boundary detection
        let startIdx = instructions.firstIndex(where: { $0.address == function.address }) ?? 0
        let maxInstructions = 100000 // safety cap for very large functions
        var endIdx = startIdx + 1

        // Walk forward to find function end: look for RET, or the start of the next function
        while endIdx < instructions.count && (endIdx - startIdx) < maxInstructions {
            let inst = instructions[endIdx]

            // If this instruction is marked as a function start (and it's not our start), stop
            if inst.isFunctionStart && endIdx > startIdx {
                break
            }

            // Check if previous instruction was a RET (function boundary)
            let prev = instructions[endIdx - 1]
            let prevMnemonic = prev.mnemonic.uppercased()
            if prevMnemonic == "RET" || prevMnemonic == "RETAA" || prevMnemonic == "RETAB" {
                // Check if current instruction looks like a new function (aligned or has symbol)
                if inst.isFunctionStart || (inst.address % 16 == 0) {
                    break
                }
            }

            endIdx += 1
        }

        let functionInstructions = Array(instructions[startIdx..<endIdx])
        
        var disassembly = ""
        for inst in functionInstructions {
            disassembly += String(format: "0x%llx: %@ %@ %@\n",
                                inst.address,
                                inst.hexBytes,
                                inst.mnemonic,
                                inst.operands)
        }
        
        return generatePseudocode(
            from: disassembly,
            startAddress: function.address,
            functionName: symbolName
        )
    }
    
    public func generatePseudocode(
        fromBytes bytes: Data,
        startAddress: UInt64,
        architecture: Architecture = .arm64
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        guard architecture == .arm64 else { return .failure(.notImplemented) }
        guard !bytes.isEmpty, bytes.count.isMultiple(of: 4) else { return .failure(.invalidInput) }
        var disassembly = ""
        disassembly.reserveCapacity(bytes.count * 12)
        var currentAddr = startAddress
        
        for i in stride(from: 0, to: bytes.count, by: 4) {
            guard i + 4 <= bytes.count else { break }
            
            let rawInstruction = bytes.withUnsafeBytes { ptr in
                UInt32(littleEndian: ptr.loadUnaligned(fromByteOffset: i, as: UInt32.self))
            }
            
            var decoded = ARM64DecodedInstruction()
            let success = arm64dec_decode_instruction(rawInstruction, currentAddr, &decoded)
            
            if success {
                var buffer = [CChar](repeating: 0, count: 512)
                let _ = arm64dec_format_instruction(&decoded, &buffer, 512)
                let assembly = String(cString: buffer)
                
                disassembly += String(format: "0x%llx: %@\n", currentAddr, assembly)
            } else {
                disassembly += String(format: "0x%llx: .long 0x%08X\n", currentAddr, rawInstruction)
            }
            
            currentAddr += 4
        }
        
        if disassembly.isEmpty {
            return .failure(.invalidInput)
        }
        
        return generatePseudocode(
            from: disassembly,
            startAddress: startAddress,
            functionName: "FUN_\(String(format: "%08llx", startAddress))"
        )
    }
    
    // MARK: - Helper Methods
    
    private func parseInstruction(_ line: String, address: inout UInt64) -> PseudocodeInstruction? {
        var body = line.trimmingCharacters(in: .whitespaces)
        if body.isEmpty || body.hasPrefix("//") || body.hasPrefix(";") || body.hasSuffix(":") { return nil }
        var instruction = PseudocodeInstruction()
        instruction.address = address
        if let colon = body.firstIndex(of: ":") {
            let prefix = body[..<colon].trimmingCharacters(in: .whitespaces)
            let digits = prefix.lowercased().hasPrefix("0x") ? String(prefix.dropFirst(2)) : prefix
            if let parsed = UInt64(digits, radix: 16) {
                instruction.address = parsed
                body = String(body[body.index(after: colon)...]).trimmingCharacters(in: .whitespaces)
            }
        }
        if let comment = body.range(of: "//") { body = String(body[..<comment.lowerBound]) }
        if let comment = body.firstIndex(of: ";") { body = String(body[..<comment]) }
        var tokens = body.split(whereSeparator: { $0.isWhitespace })
        guard !tokens.isEmpty else { return nil }
        func isHex(_ token: Substring, count: Int) -> Bool {
            token.count == count && token.allSatisfy { $0.isHexDigit }
        }
        if tokens.count >= 2 && isHex(tokens[0], count: 8) {
            instruction.raw_bytes = UInt32(tokens.removeFirst(), radix: 16) ?? 0
        } else if tokens.count >= 5 && tokens.prefix(4).allSatisfy({ isHex($0, count: 2) }) {
            for (offset, byte) in tokens.prefix(4).enumerated() {
                instruction.raw_bytes |= (UInt32(byte, radix: 16) ?? 0) << (offset * 8)
            }
            tokens.removeFirst(4)
        }
        guard let mnemonic = tokens.first else { return nil }
        let directives = [".word", ".long", ".inst"]
        guard mnemonic.first?.isLetter == true || directives.contains(String(mnemonic)) else { return nil }
        let operands = tokens.dropFirst().joined(separator: " ")
        _ = String(mnemonic).withCString { strncpy(&instruction.mnemonic.0, $0, 31) }
        _ = operands.withCString { strncpy(&instruction.operands.0, $0, 127) }
        address = instruction.address &+ 4
        return instruction
    }

    private func cleanup() {
        queue.sync {
            for (_, generator) in generators {
                pseudocode_generator_destroy(generator)
            }
            generators.removeAll()
        }
    }
}

// MARK: - Supporting Types

public enum Architecture {
    case arm64
    case x86_64
    case arm
    
    var description: String {
        switch self {
        case .arm64: return "ARM64"
        case .x86_64: return "x86_64"
        case .arm: return "ARM"
        }
    }
}

public enum PseudocodeError: Error, LocalizedError {
    case initializationFailed
    case generationFailed
    case noOutput
    case invalidInput
    case notImplemented
    case parsingFailed(String)
    
    public var errorDescription: String? {
        switch self {
        case .initializationFailed:
            return "Failed to initialize pseudocode generator"
        case .generationFailed:
            return "Failed to generate pseudocode"
        case .noOutput:
            return "No pseudocode output generated"
        case .invalidInput:
            return "Invalid input data"
        case .notImplemented:
            return "Feature not yet implemented"
        case .parsingFailed(let detail):
            return "Failed to parse input: \(detail)"
        }
    }
}

public struct PseudocodeOutput {
    public let functionSignature: String
    public let pseudocode: String
    public let statistics: Statistics
    public let syntaxHighlighting: [HighlightRange]
    
    public struct Statistics {
        public let instructionCount: Int
        public let basicBlockCount: Int
        public let variableCount: Int
        public let complexity: Int
        public let loopCount: Int
        public let conditionalCount: Int
    }
    
    public struct HighlightRange {
        public let start: Int
        public let length: Int
        public let type: HighlightType
    }
    
    public enum HighlightType {
        case keyword
        case type
        case variable
        case constant
        case comment
        case function
        case operator_
        case register
        case address
    }
    
    init(from output: PseudocodeGeneratorOutput) {
        self.functionSignature = withUnsafePointer(to: output.function_signature) {
            $0.withMemoryRebound(to: CChar.self, capacity: 256) { String(cString: $0) }
        }

        if let codePtr = output.pseudocode {
            self.pseudocode = String(cString: codePtr)
        } else {
            self.pseudocode = ""
        }
        
        self.statistics = Statistics(
            instructionCount: Int(output.instruction_count),
            basicBlockCount: Int(output.basic_block_count),
            variableCount: Int(output.variable_count),
            complexity: Int(output.complexity),
            loopCount: Int(output.loop_count),
            conditionalCount: Int(output.conditional_count)
        )
        
        // The C tokenizer reports UTF-8 byte offsets; UIKit uses UTF-16 ranges.
        // Build the conversion once so Unicode symbols do not shift every highlight.
        let byteCount = pseudocode.utf8.count
        var utf16Offsets: [Int]? = nil
        if byteCount != pseudocode.utf16.count {
            var offsets = [Int](repeating: -1, count: byteCount + 1)
            var byteOffset = 0, utf16Offset = 0
            offsets[0] = 0
            for scalar in pseudocode.unicodeScalars {
                byteOffset += scalar.utf8.count
                utf16Offset += scalar.utf16.count
                offsets[byteOffset] = utf16Offset
            }
            utf16Offsets = offsets
        }

        var highlights: [HighlightRange] = []
        if let highlightPtr = output.syntax_highlights {
            for i in 0..<Int(output.highlight_count) {
                let highlight = highlightPtr[i]
                if let type = HighlightType(from: highlight.type) {
                    let start = Int(highlight.start)
                    let length = Int(highlight.length)
                    guard start >= 0, length >= 0, start <= byteCount, length <= byteCount - start else { continue }
                    let convertedStart = utf16Offsets?[start] ?? start
                    let convertedEnd = utf16Offsets?[start + length] ?? (start + length)
                    guard convertedStart >= 0, convertedEnd >= convertedStart else { continue }
                    highlights.append(HighlightRange(
                        start: convertedStart,
                        length: convertedEnd - convertedStart,
                        type: type
                    ))
                }
            }
        }
        self.syntaxHighlighting = highlights
    }
}

extension PseudocodeOutput.HighlightType {
    init?(from type: SyntaxHighlightType) {
        switch type {
        case HIGHLIGHT_KEYWORD: self = .keyword
        case HIGHLIGHT_TYPE: self = .type
        case HIGHLIGHT_VARIABLE: self = .variable
        case HIGHLIGHT_CONSTANT: self = .constant
        case HIGHLIGHT_COMMENT: self = .comment
        case HIGHLIGHT_FUNCTION: self = .function
        case HIGHLIGHT_OPERATOR: self = .operator_
        case HIGHLIGHT_REGISTER: self = .register
        case HIGHLIGHT_ADDRESS: self = .address
        default: return nil
        }
    }
}

// MARK: - String Extensions

extension Character {
    var isHexDigit: Bool {
        return ("0"..."9").contains(self) || ("a"..."f").contains(self) || ("A"..."F").contains(self)
    }
}

