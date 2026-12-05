import Foundation

public class PseudocodeService {
    
    // MARK: - Singleton
    public static let shared = PseudocodeService()
    
    // MARK: - Properties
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
    
    private var settings = Configuration()
    public var configuration: Configuration {
        get { queue.sync { settings } }
        set { queue.sync { settings = newValue } }
    }
    
    // MARK: - Initialization
    private init() {}
    
    // MARK: - Public API
    
    public func generatePseudocode(
        from disassembly: String,
        startAddress: UInt64,
        functionName: String? = nil
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        generate(functionName: functionName) { generator in
            var address = startAddress
            disassembly.enumerateLines { line, _ in
                if var instruction = self.parseInstruction(line, address: &address) {
                    pseudocode_generator_add_instruction(generator, &instruction)
                }
            }
            return nil
        }
    }

    func generatePseudocode(from instructions: [InstructionModel], functionName: String?) -> Result<PseudocodeOutput, PseudocodeError> {
        generate(functionName: functionName) { generator in
            for model in instructions {
                var inst = PseudocodeInstruction()
                inst.address = model.address
                _ = model.mnemonic.withCString { strncpy(&inst.mnemonic.0, $0, 31) }
                _ = model.operands.withCString { strncpy(&inst.operands.0, $0, 127) }
                pseudocode_generator_add_instruction(generator, &inst)
            }
            return nil
        }
    }

    private func generate(functionName: String?, addInstructions: (OpaquePointer) -> PseudocodeError?) -> Result<PseudocodeOutput, PseudocodeError> {
        queue.sync {
            guard let generator = pseudocode_generator_create() else { return .failure(.initializationFailed) }
            defer { pseudocode_generator_destroy(generator) }
            var config = settings.toCConfig
            pseudocode_generator_set_config(generator, &config)
            if let error = addInstructions(generator) { return .failure(error) }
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
        generate(functionName: symbolName) { generator in
            pseudocode_generator_add_named_arm64_function(generator, binaryPath, symbolName)
                ? nil : .parsingFailed("Could not resolve ARM64 code for '\(symbolName)'")
        }
    }

    public func generatePseudocode(
        fromBytes bytes: Data,
        startAddress: UInt64,
        architecture: Architecture = .arm64
    ) -> Result<PseudocodeOutput, PseudocodeError> {
        guard architecture == .arm64 else { return .failure(.notImplemented) }
        return generate(functionName: nil) { generator in
            bytes.withUnsafeBytes { buffer in
                pseudocode_generator_add_arm64_bytes(generator, buffer.bindMemory(to: UInt8.self).baseAddress, bytes.count, startAddress)
                    ? nil : .invalidInput
            }
        }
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

