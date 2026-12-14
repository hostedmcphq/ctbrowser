import Foundation

/// What kind of file a download is, for the downloads screen's tabs (Android `DownloadKind`,
/// docs/decisions/2026-12-06-halaman-unduhan.md): the MIME type decides, then the file name's
/// extension when the server sent none or a generic one.
enum DownloadKind: CaseIterable {
    case image, video, audio, document, apk, archive, page, other

    private static let generic: Set<String> = ["", "application/octet-stream", "binary/octet-stream", "application/force-download", "application/unknown"]
    private static let documents: Set<String> = ["application/pdf", "application/msword", "application/rtf", "application/epub+zip", "text/csv", "text/plain"]
    private static let archives: Set<String> = ["application/zip", "application/x-zip-compressed", "application/x-rar-compressed", "application/vnd.rar",
                                                "application/x-7z-compressed", "application/x-tar", "application/gzip", "application/x-gzip",
                                                "application/x-bzip2", "application/x-xz"]
    private static let pages: Set<String> = ["multipart/related", "message/rfc822", "application/x-mimearchive", "application/x-webarchive"]
    private static let byExtension: [String: DownloadKind] = {
        var m: [String: DownloadKind] = [:]
        for e in ["jpg", "jpeg", "png", "gif", "webp", "heic", "heif", "bmp", "svg", "avif"] { m[e] = .image }
        for e in ["mp4", "m4v", "mkv", "webm", "mov", "avi", "3gp", "ts"] { m[e] = .video }
        for e in ["mp3", "m4a", "aac", "ogg", "oga", "opus", "wav", "flac", "amr"] { m[e] = .audio }
        for e in ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "txt", "csv", "rtf", "epub"] { m[e] = .document }
        for e in ["apk", "xapk", "apks", "apkm"] { m[e] = .apk }
        for e in ["zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz"] { m[e] = .archive }
        for e in ["mht", "mhtml", "webarchive"] { m[e] = .page }
        return m
    }()

    static func of(mime: String?, fileName: String) -> DownloadKind {
        let m = (mime ?? "").split(separator: ";").first.map { $0.trimmingCharacters(in: .whitespaces).lowercased() } ?? ""
        if !generic.contains(m) {
            if m.hasPrefix("image/") { return .image }
            if m.hasPrefix("video/") { return .video }
            if m.hasPrefix("audio/") { return .audio }
            if m == "application/vnd.android.package-archive" { return .apk }
            if documents.contains(m) || m.hasPrefix("application/vnd.openxmlformats-officedocument")
                || m.hasPrefix("application/vnd.ms-") || m.hasPrefix("application/vnd.oasis.opendocument") { return .document }
            if archives.contains(m) { return .archive }
            if pages.contains(m) { return .page }
        }
        let ext = fileName.contains(".") ? String(fileName.split(separator: ".").last ?? "").lowercased() : ""
        return byExtension[ext] ?? .other
    }

    /// The day as a heading: "4 Des 2026" in Indonesian, "Dec 4, 2026" in English.
    static func dayLabel(_ date: Date, locale: Locale) -> String {
        let f = DateFormatter()
        f.locale = locale
        f.dateStyle = .medium
        f.timeStyle = .none
        return f.string(from: date)
    }

    /// The tab's title.
    var title: String {
        switch self {
        case .image: L("images")
        case .video: L("videos")
        case .audio: L("audio")
        case .document: L("documents")
        case .apk: L("apk")
        case .archive: L("archives")
        case .page: L("pages")
        case .other: L("other")
        }
    }

    /// The SF Symbol of a row and a tab.
    var symbol: String {
        switch self {
        case .image: "photo"
        case .video: "film"
        case .audio: "music.note"
        case .document: "doc.text"
        case .apk: "shippingbox"
        case .archive: "doc.zipper"
        case .page: "doc.richtext"
        case .other: "doc"
        }
    }
}
