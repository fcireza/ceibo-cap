import Foundation

/// Where recordings go: ~/Movies/Grabaciones (macOS Movies is the system Videos folder).
func defaultRecordingsDirectory() -> URL {
    let movies = FileManager.default.urls(for: .moviesDirectory, in: .userDomainMask)[0]
    return movies.appendingPathComponent("Grabaciones", isDirectory: true)
}

/// Picks the folder recordings are written to.
enum RecordingsFolder {
    struct Resolution: Equatable {
        let url: URL
        /// True when a custom folder was chosen but is unusable, so the default one is used instead.
        let fellBack: Bool
    }

    /// The custom folder when it is (or can be created as) a writable directory; otherwise the default one.
    static func resolve(custom: String, default defaultURL: URL, fileManager: FileManager = .default) -> Resolution {
        guard !custom.isEmpty else { return Resolution(url: defaultURL, fellBack: false) }
        let url = URL(fileURLWithPath: custom, isDirectory: true)
        var isDir: ObjCBool = false
        if !fileManager.fileExists(atPath: url.path, isDirectory: &isDir) {
            try? fileManager.createDirectory(at: url, withIntermediateDirectories: true)
        }
        if fileManager.fileExists(atPath: url.path, isDirectory: &isDir), isDir.boolValue, fileManager.isWritableFile(atPath: url.path) {
            return Resolution(url: url, fellBack: false)
        }
        return Resolution(url: defaultURL, fellBack: true)
    }
}
