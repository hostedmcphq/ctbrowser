import UIKit
import UniformTypeIdentifiers

/// One of My scripts as the core lists it (`scripts.list`).
struct UserScriptRow: Equatable {
    let id: Int
    let name: String
    let matches: [String]
    let enabled: Bool
    let source: String

    static func list() -> [UserScriptRow] {
        let raw = (try? CtCore.call("scripts.list")) as? [[String: Any]] ?? []
        return raw.compactMap { s in
            guard let id = s["id"] as? Int else { return nil }
            return UserScriptRow(id: id, name: s["name"] as? String ?? "", matches: s["matches"] as? [String] ?? [],
                                 enabled: s["enabled"] as? Bool ?? true, source: s["source"] as? String ?? "")
        }
    }
}

enum MyScripts {
    /// The core's limit (`user_scripts::MAX_SOURCE`).
    static let maxBytes = 1_048_576
    static let template = "// ==UserScript==\n// @name        New script\n// @match       https://example.com/*\n// @run-at      document-end\n// ==/UserScript==\n\n"
}

/// Settings › Ad blocking › My scripts (Android `MyScriptsScreen`, docs/superpowers/specs/2026-12-19-five-features-design.md §5):
/// the user's own scripts, each on the sites its header names and never in incognito tabs.
@MainActor
final class MyScriptsScreen: ListScreen, UIDocumentPickerDelegate {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("my_scripts"))
        let add = UIBarButtonItem(image: UIImage(systemName: "plus"), primaryAction: UIAction { [weak self] _ in self?.add() })
        add.accessibilityLabel = L("add_script")
        let file = UIBarButtonItem(image: UIImage(systemName: "doc.badge.plus"), primaryAction: UIAction { [weak self] _ in
            self?.importFile()
        })
        file.accessibilityLabel = L("import_user_js")
        navigationItem.rightBarButtonItems = [add, file]
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        if isViewLoaded { reload() }
    }

    override func build() {
        note(L("scripts_note"))
        let scripts = UserScriptRow.list()
        if scripts.isEmpty { note(L("no_scripts_yet")) }
        for script in scripts {
            let id = script.id
            add(Tile(icon: "curlybraces", title: script.name, subtitle: script.matches.joined(separator: ", "), isOn: script.enabled,
                     onTap: { [weak self] in self?.open(ScriptEditorScreen(id: id, source: script.source, enabled: script.enabled)) },
                     onSwitch: { on in _ = try? CtCore.call("scripts.setEnabled", ["id": id, "enabled": on]) }))
        }
    }

    /// A new script from the template.
    func add() {
        open(ScriptEditorScreen(id: nil, source: MyScripts.template))
    }

    private func open(_ editor: ScriptEditorScreen) {
        navigationController?.pushViewController(editor, animated: view.window != nil)
    }

    private func importFile() {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.javaScript, .plainText], asCopy: true)
        picker.delegate = self
        present(picker, animated: true)
    }

    /// A `.user.js` file opens in the editor; nothing is stored until Save.
    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard let url = urls.first, let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize else {
            return showSnack(L("could_not_read_the_file"))
        }
        guard size <= MyScripts.maxBytes else { return showSnack(L("script_too_large")) }
        guard let data = try? Data(contentsOf: url), let text = String(data: data, encoding: .utf8) else {
            return showSnack(L("could_not_read_the_file"))
        }
        open(ScriptEditorScreen(id: nil, source: text))
    }
}

/// One script's text (Android `ScriptEditorScreen`): Save checks the header in the core; Delete
/// offers Undo on the list.
@MainActor
final class ScriptEditorScreen: ListScreen {
    let text = UITextView()
    private let id: Int?
    private let source: String
    /// The stored switch, so Undo after Delete puts it back as it was.
    private let enabled: Bool
    /// The last refusal shown, for tests; nil after a save went through.
    private(set) var lastError: String?

    init(id: Int?, source: String, enabled: Bool = true) {
        self.id = id
        self.source = source
        self.enabled = enabled
        super.init(title: L(id == nil ? "add_script" : "edit_script"))
        text.text = source
        let save = UIBarButtonItem(title: L("save"), primaryAction: UIAction { [weak self] _ in self?.save() })
        var items = [save]
        if id != nil {
            let delete = UIBarButtonItem(image: UIImage(systemName: "trash"), primaryAction: UIAction { [weak self] _ in self?.delete() })
            delete.accessibilityLabel = L("delete")
            delete.tintColor = Theme.color(.alert)
            items.append(delete)
        }
        navigationItem.rightBarButtonItems = items
    }

    override func build() {
        add(box())
    }

    func save() {
        var args: [String: Any] = ["source": text.text ?? ""]
        if let id { args["id"] = id }
        do {
            _ = try CtCore.call("scripts.save", args)
        } catch {
            let message = (error as? CtError)?.message ?? ""
            let shown = message.contains("1 MB") ? L("script_too_large")
                : message.contains("not a valid pattern") ? L("script_bad_match") : L("script_needs_match")
            lastError = shown
            return showSnack(shown)
        }
        lastError = nil
        let list = navigationController?.viewControllers.dropLast().last as? ListScreen
        navigationController?.popViewController(animated: view.window != nil)
        list?.reload()
        list?.showSnack(L("saved"))
    }

    func delete() {
        guard let id else { return }
        _ = try? CtCore.call("scripts.delete", ["id": id])
        let restore: [String: Any] = ["source": source, "enabled": enabled]
        let list = navigationController?.viewControllers.dropLast().last as? ListScreen
        navigationController?.popViewController(animated: view.window != nil)
        list?.reload()
        list?.showSnack(L("script_deleted")) { [weak list] in
            _ = try? CtCore.call("scripts.save", restore)
            list?.reload()
        }
    }

    private func box() -> UIView {
        text.font = .monospacedSystemFont(ofSize: 13, weight: .regular)
        text.textColor = Theme.color(.ink)
        text.backgroundColor = Theme.color(.field)
        text.layer.cornerRadius = 12
        text.textContainerInset = UIEdgeInsets(top: 12, left: 8, bottom: 12, right: 8)
        text.autocorrectionType = .no
        text.autocapitalizationType = .none
        text.smartQuotesType = .no
        text.smartDashesType = .no
        text.spellCheckingType = .no
        text.accessibilityLabel = L(id == nil ? "add_script" : "edit_script")
        text.translatesAutoresizingMaskIntoConstraints = false
        let wrap = UIView()
        wrap.accessibilityLabel = text.accessibilityLabel
        wrap.addSubview(text)
        NSLayoutConstraint.activate([
            text.leadingAnchor.constraint(equalTo: wrap.leadingAnchor, constant: 16),
            text.trailingAnchor.constraint(equalTo: wrap.trailingAnchor, constant: -16),
            text.topAnchor.constraint(equalTo: wrap.topAnchor, constant: 8),
            text.bottomAnchor.constraint(equalTo: wrap.bottomAnchor),
            text.heightAnchor.constraint(equalToConstant: 420),
        ])
        return wrap
    }
}
