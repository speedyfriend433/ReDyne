import Foundation

// UIKit models are outside this host-side test target. The text/bytes service
// paths below use the production C decoder and generator.
class InstructionModel {
    let address: UInt64
    let mnemonic: String
    let operands: String
    init(_ address: UInt64, _ mnemonic: String, _ operands: String) {
        self.address = address
        self.mnemonic = mnemonic
        self.operands = operands
    }
}

@main struct ServiceTests {
    static func main() throws {
        let service = PseudocodeService.shared
        let output = try service.generatePseudocode(from: """
        // function: sample
        sample:
        0x1000: d2800020 mov x0, #1
        0x1004: c0 03 5f d6 ret // return: no operands
        """, startAddress: 0x1000, functionName: "sample").get()
        precondition(output.statistics.instructionCount == 2)
        precondition(output.pseudocode.contains("return x0;"))
        precondition(output.functionSignature.contains("sample()"))

        let ret = try service.generatePseudocode(from: "0x2000: RET", startAddress: 0x2000).get()
        precondition(ret.statistics.instructionCount == 1)
        let plain = try service.generatePseudocode(from: "mov x0, #2\nret", startAddress: 0x3000).get()
        precondition(plain.statistics.instructionCount == 2)
        let raw = try service.generatePseudocode(from: "0x4000: .long 0xffffffff\n0x4004: ret", startAddress: 0x4000).get()
        precondition(raw.statistics.instructionCount == 2)
        precondition(raw.pseudocode.contains(".long 0xffffffff"))

        let unicode = try service.generatePseudocode(from: "mov x0, #1\nret", startAddress: 0, functionName: "예제").get()
        let text = unicode.pseudocode as NSString
        for highlight in unicode.syntaxHighlighting {
            let range = NSRange(location: highlight.start, length: highlight.length)
            precondition(NSMaxRange(range) <= text.length)
            if highlight.type == .keyword { precondition(text.substring(with: range) == "return") }
        }

        let bytes = Data([0x20, 0x00, 0x80, 0xd2, 0xc0, 0x03, 0x5f, 0xd6])
        let decoded = try service.generatePseudocode(fromBytes: bytes, startAddress: 0x5000).get()
        precondition(decoded.statistics.instructionCount == 2)
        precondition(decoded.pseudocode.contains("return x0;"))
        precondition(decoded.pseudocode.contains("x0 = 0x1;"))
        precondition(decoded.statistics.variableCount == 1)
        let changed = try service.generatePseudocode(fromBytes: Data([0x40, 0x00, 0x80, 0xd2]), startAddress: 0x5000).get()
        precondition(changed.pseudocode.contains("x0 = 0x2;"))
        let unknown = try service.generatePseudocode(fromBytes: Data(repeating: 0xff, count: 4), startAddress: 0).get()
        precondition(unknown.pseudocode.contains(".long 0xffffffff"))
        let models = [InstructionModel(0x1000, "MOVK", "X1, #0xbeef, LSL #16"), InstructionModel(0x1004, "RET", "")]
        let moved = try service.generatePseudocode(from: models, functionName: "keep").get()
        precondition(moved.pseudocode.contains("0xffffffff0000ffffULL") && moved.pseudocode.contains("0xbeef0000"))

        let path = CommandLine.arguments[1]
        let first = try service.generatePseudocode(forSymbol: "fixture_first", inBinary: path).get()
        let second = try service.generatePseudocode(forSymbol: "_fixture_second", inBinary: path).get()
        precondition(first.pseudocode.contains("w0 = 0x11;") && !first.pseudocode.contains("0x25;"))
        precondition(second.pseudocode.contains("w0 = 0x25;") && !second.pseudocode.contains("0x11;"))
        precondition(first.statistics.instructionCount == 2 && second.statistics.instructionCount == 2)
        let multi = try service.generatePseudocode(forSymbol: "fixture_multi_exit", inBinary: path).get()
        precondition(multi.pseudocode.contains("0x7;") && multi.pseudocode.contains("0x9;"))
        for name in ["fixture_firs", "fixture_literal"] {
            if case .success = service.generatePseudocode(forSymbol: name, inBinary: path) {
                preconditionFailure("Resolved an incomplete or non-code symbol")
            }
        }
        if case .success = service.generatePseudocode(fromBytes: bytes, startAddress: 0, architecture: .x86_64) { preconditionFailure("Unsupported architecture accepted") }
        if case .success = service.generatePseudocode(fromBytes: Data([0]), startAddress: 0) { preconditionFailure("Truncated instruction accepted") }
        if case .success = service.generatePseudocode(from: "// comments only", startAddress: 0) { preconditionFailure("Empty function accepted") }
        print("Pseudocode service tests passed")
    }
}
