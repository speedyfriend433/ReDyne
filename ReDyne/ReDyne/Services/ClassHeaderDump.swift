import Foundation

enum ClassHeaderDump {
    enum Failure: LocalizedError {
        case unreadable, noDeclarations, classUnavailable
        var errorDescription: String? {
            switch self {
            case .unreadable: return "Could not read Objective-C metadata from this file."
            case .noDeclarations: return "No Objective-C declarations were recovered."
            case .classUnavailable: return "The selected class could not be recovered."
            }
        }
    }

    static func render(path: String, className: String? = nil) throws -> String {
        guard let dump = class_dump_binary(path) else { throw Failure.unreadable }
        defer { class_dump_free_result(dump) }
        let result = dump.pointee
        let header: UnsafeMutablePointer<CChar>?
        if let className {
            let classes = UnsafeMutableBufferPointer(start: result.classes, count: Int(result.classCount))
            guard let index = classes.firstIndex(where: { String(cString: $0.className) == className }),
                  let base = classes.baseAddress else { throw Failure.classUnavailable }
            header = class_dump_generate_class_header(base + index)
        } else {
            guard result.classCount > 0 || result.categoryCount > 0 || result.protocolCount > 0 else {
                throw Failure.noDeclarations
            }
            header = class_dump_render_header(dump)
        }
        guard let header else { throw Failure.unreadable }
        defer { free(header) }
        return String(cString: header)
    }
}
