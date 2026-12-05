// Compare rebuilding the same three indexes over already parsed SymbolInfo rows.
// Both implementations replace their previous results on every measured call.
import Darwin
import Dispatch
import Foundation

struct Indexes {
    var defined = [UInt32]()
    var undefined = [UInt32]()
    var external = [UInt32]()
}

@inline(never)
func swiftIndexes(_ symbols: UnsafeBufferPointer<SymbolInfo>) -> Indexes {
    var result = Indexes()
    for (i, symbol) in symbols.enumerated() {
        let index = UInt32(i)
        if symbol.is_defined { result.defined.append(index) }
        else { result.undefined.append(index) }
        if symbol.is_external { result.external.append(index) }
    }
    return result
}

func elapsed(_ operation: () -> Void) -> Double {
    let before = DispatchTime.now().uptimeNanoseconds
    operation()
    return Double(DispatchTime.now().uptimeNanoseconds - before) / 1_000
}

func median(_ values: [Double]) -> Double { values.sorted()[values.count / 2] }

func run(_ path: String, showing selected: String?) {
    guard let image = macho_open(path, nil) else { fatalError("Could not open input") }
    defer { macho_close(image) }
    precondition(macho_parse_header(image) && macho_parse_load_commands(image))
    guard let table = symbol_table_create(image) else { fatalError("No symbol table") }
    defer { symbol_table_free(table) }
    precondition(symbol_table_parse(table))
    let rows = UnsafeBufferPointer(start: table.pointee.symbols, count: Int(table.pointee.symbol_count))
    var swift = Indexes()
    var swiftMedians = [Double]()
    var rustMedians = [Double]()
    for round in 0..<5 {
        var swiftTimes = [Double]()
        var rustTimes = [Double]()
        for iteration in -10..<101 {
            var s = 0.0
            var r = 0.0
            let measureSwift = { s = elapsed { swift = swiftIndexes(rows) } }
            let measureRust = { r = elapsed { precondition(symbol_table_categorize(table)) } }
            if (round + iteration).isMultiple(of: 2) { measureSwift(); measureRust() }
            else { measureRust(); measureSwift() }
            let result = table.pointee
            precondition(swift.defined.elementsEqual(UnsafeBufferPointer(start: result.defined_indices, count: Int(result.defined_count))))
            precondition(swift.undefined.elementsEqual(UnsafeBufferPointer(start: result.undefined_indices, count: Int(result.undefined_count))))
            precondition(swift.external.elementsEqual(UnsafeBufferPointer(start: result.external_indices, count: Int(result.external_count))))
            if iteration >= 0 { swiftTimes.append(s); rustTimes.append(r) }
        }
        swiftMedians.append(median(swiftTimes))
        rustMedians.append(median(rustTimes))
    }
    if let selected {
        let times = selected == "--swift" ? swiftMedians : rustMedians
        let architecture = String(cString: macho_cpu_type_string(image.pointee.header.cputype))
        print("slice      ", architecture.lowercased())
        print("symbols    ", rows.count)
        print("indexes     3 of 3 matched")
        print(String(format: "median      %.2f µs", locale: Locale(identifier: "en_US_POSIX"), median(times)))
    } else {
        print("Symbols", rows.count, "defined", swift.defined.count, "undefined", swift.undefined.count, "external", swift.external.count)
        print("Swift round medians (µs)", swiftMedians, "median", median(swiftMedians))
        print("Rust round medians (µs)", rustMedians, "median", median(rustMedians))
    }
}

let args = Array(CommandLine.arguments.dropFirst())
switch args.count {
case 1:
    run(args[0], showing: nil)
case 2 where ["--swift", "--rust"].contains(args[0]):
    run(args[1], showing: args[0])
default:
    fatalError("Usage: symbol-indexes [--swift|--rust] path-to-Mach-O")
}
