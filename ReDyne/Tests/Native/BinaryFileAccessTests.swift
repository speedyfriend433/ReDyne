import Foundation

@main
struct BinaryFileAccessTests {
    static func main() throws {
        let files = FileManager.default
        let directory = files.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try files.createDirectory(at: directory, withIntermediateDirectories: false)
        defer { try? files.removeItem(at: directory) }

        // Import-mode document pickers return ordinary readable URLs like this one.
        let copy = directory.appendingPathComponent("copied.dylib")
        try Data([1, 2, 3, 4]).write(to: copy)
        precondition(!copy.startAccessingSecurityScopedResource())
        let size = try BinaryFileAccess(copy).readableSize()
        precondition(size == 4)

        let legacy = try copy.bookmarkData(options: .minimalBookmark)
        let reopened = try BinaryFileAccess.resolveBookmark(legacy)
        let reopenedSize = try BinaryFileAccess(reopened).readableSize()
        precondition(reopenedSize == size)

        try files.setAttributes([.posixPermissions: 0], ofItemAtPath: copy.path)
        do {
            _ = try BinaryFileAccess(copy).readableSize()
            fatalError("An unreadable file must be rejected")
        } catch let error as CocoaError where error.code == .fileReadNoPermission || error.code == .fileWriteNoPermission {}

        try files.setAttributes([.posixPermissions: 0o600], ofItemAtPath: copy.path)
        try files.removeItem(at: copy)
        do {
            _ = try BinaryFileAccess(copy).readableSize()
            fatalError("A missing recent file must be rejected")
        } catch let error as CocoaError where error.code == .fileReadNoSuchFile || error.code == .fileNoSuchFile {}

        print("Binary file access tests passed")
    }
}
