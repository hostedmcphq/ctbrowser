import UIKit
import UniformTypeIdentifiers

/// Settings › Backup and restore (docs/09 §11.5; Android `BackupRestore`): what the person set up,
/// in one file of their own locked with a password. The core makes and opens it
/// (`rust/src/app/backup.rs`).
@MainActor
final class BackupRestore: NSObject, UIDocumentPickerDelegate {
    private weak var screen: ListScreen?
    private weak var host: ScreenHost?
    private var restoring = false

    init(on screen: ListScreen, host: ScreenHost?) {
        self.screen = screen
        self.host = host
    }

    func show() {
        let sheet = Sheet()
        sheet.heading(L("backup_and_restore"))
        sheet.message(L("backup_summary"))
        sheet.row("archivebox", L("back_up")) { [weak self] in self?.backUp() }
        sheet.row("arrow.counterclockwise", L("restore_a_backup")) { [weak self] in self?.pick() }
        screen?.present(sheet, animated: true)
    }

    /// The file's text; off the main thread, since stretching the password takes a moment.
    nonisolated static func create(password: String) async -> String? {
        try? CtCore.call("backup.create", ["password": password]) as? String
    }

    /// False, with nothing changed, for another password or file.
    static func restore(_ file: String, password: String, adblock: AdblockService?) async -> Bool {
        let before = AppSettings.all as NSDictionary
        guard await open(file, password: password) else { return false }
        let now = AppSettings.all
        for (key, value) in now where !(value as AnyObject).isEqual(before[key]) {
            NotificationCenter.default.post(name: .ctSettingsChanged, object: nil, userInfo: ["key": key])
        }
        await adblock?.listsChanged()
        return true
    }

    nonisolated private static func open(_ file: String, password: String) async -> Bool {
        // The core answers nothing when it went well, so only a thrown error is a no.
        do { _ = try CtCore.call("backup.restore", ["file": file, "password": password]) } catch { return false }
        return true
    }

    private func password(_ action: String, _ message: String?, _ done: @escaping (String) -> Void) {
        guard let screen else { return }
        promptSheet(on: screen, title: action, placeholder: L("password"), action: action, password: true, message: message, onDone: done)
    }

    private func backUp() {
        password(L("back_up"), L("backup_password_note")) { [weak self] password in
            Task { await self?.save(password) }
        }
    }

    private func save(_ password: String) async {
        let day = Date.now.formatted(.iso8601.year().month().day())
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("ctbrowser-\(day).ctbackup")
        guard let text = await Self.create(password: password),
              (try? Data(text.utf8).write(to: file, options: .atomic)) != nil
        else { screen?.showSnack(L("backup_could_not_be_saved")); return }
        restoring = false
        present(UIDocumentPickerViewController(forExporting: [file], asCopy: true))
    }

    private func pick() {
        restoring = true
        present(UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true))
    }

    private func present(_ picker: UIDocumentPickerViewController) {
        picker.delegate = self
        screen?.present(picker, animated: true)
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard restoring else { screen?.showSnack(L("backup_saved")); return }
        // Scripts are at most 1 MB each and bookmarks some MB: anything larger is not a backup.
        guard let url = urls.first, let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= 64 << 20,
              let file = try? String(contentsOf: url, encoding: .utf8)
        else { screen?.showSnack(L("this_file_could_not_be_read")); return }
        password(L("restore"), nil) { [weak self] password in
            Task {
                guard let self else { return }
                let done = await Self.restore(file, password: password, adblock: self.host?.adblock)
                self.screen?.reload()
                self.screen?.showSnack(L(done ? "backup_restored" : "backup_wrong"))
            }
        }
    }
}
