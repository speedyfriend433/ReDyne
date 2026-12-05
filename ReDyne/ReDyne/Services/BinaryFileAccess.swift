import Foundation

/// Keeps picker access alive while the analysis and its result screens use the file.
final class BinaryFileAccess {
    let url: URL
    private let startedScope: Bool

    init(_ url: URL) {
        self.url = url
        startedScope = url.startAccessingSecurityScopedResource()
    }

    deinit {
        if startedScope { url.stopAccessingSecurityScopedResource() }
    }

    func readableSize() throws -> Int64 {
        // Imported copies and URLs already authorized by the Mac open panel can be
        // readable even when starting an additional security scope returns false.
        let values = try url.resolvingSymlinksInPath().resourceValues(forKeys: [.isRegularFileKey])
        guard values.isRegularFile == true else { throw CocoaError(.fileReadUnknown) }
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        return Int64(clamping: try handle.seekToEnd())
    }

    func bookmark() throws -> Data {
        #if targetEnvironment(macCatalyst) || os(macOS)
        let options: URL.BookmarkCreationOptions = .withSecurityScope
        #else
        let options: URL.BookmarkCreationOptions = .minimalBookmark
        #endif
        return try url.bookmarkData(options: options, includingResourceValuesForKeys: nil, relativeTo: nil)
    }

    static func resolveBookmark(_ data: Data) throws -> URL {
        var stale = false
        #if targetEnvironment(macCatalyst) || os(macOS)
        if let url = try? URL(resolvingBookmarkData: data, options: [.withSecurityScope, .withoutUI],
                              relativeTo: nil, bookmarkDataIsStale: &stale) {
            return url
        }
        #endif
        // Earlier releases stored minimal bookmarks on both platforms.
        return try URL(resolvingBookmarkData: data, options: .withoutUI, relativeTo: nil, bookmarkDataIsStale: &stale)
    }
}
