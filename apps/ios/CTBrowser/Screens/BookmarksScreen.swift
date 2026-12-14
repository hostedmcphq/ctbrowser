import UIKit
import UniformTypeIdentifiers

/// `BookmarkNode` of the core (docs/03 §6.5). The root folder has no parent.
struct BookmarkNode {
    let id: Int64
    let parentId: Int64?
    let isFolder: Bool
    let url: String?
    let title: String
    let position: Int64
    let unread: Bool

    init?(_ value: Any?) {
        guard let o = value as? [String: Any], let id = (o["id"] as? NSNumber)?.int64Value else { return nil }
        self.id = id
        parentId = (o["parent_id"] as? NSNumber)?.int64Value
        isFolder = o["is_folder"] as? Bool ?? false
        url = o["url"] as? String
        title = o["title"] as? String ?? ""
        position = (o["position"] as? NSNumber)?.int64Value ?? 0
        unread = o["unread"] as? Bool ?? false
    }

    static func list(_ value: Any?) -> [BookmarkNode] {
        (value as? [Any])?.compactMap(BookmarkNode.init) ?? []
    }

    /// The registrable domain shown under a page's title.
    @MainActor var domain: String { url.flatMap { Browser.site(of: $0) } ?? url ?? "" }
}

/// Bookmark changes shared by the screens and the menu star (Android `BookmarksStore`).
@MainActor
enum Bookmarks {
    static func children(of folder: Int64?) -> [BookmarkNode] {
        let all = BookmarkNode.list(try? CtCore.call("bookmarks.listChildren", ["parent_id": folder.map { $0 as Any } ?? NSNull()]))
        return all.filter(\.isFolder) + all.filter { !$0.isFolder }  // folders first, each in saved order
    }

    static func delete(_ node: BookmarkNode) -> Bool {
        do {
            _ = try CtCore.call("bookmarks.deleteBookmark", ["id": node.id])
            return true
        } catch {
            return false
        }
    }

    /// The node's place among its siblings, as `moveBookmark` takes it (`position` is spaced, not an index).
    static func index(of node: BookmarkNode) -> Int {
        let siblings = BookmarkNode.list(try? CtCore.call("bookmarks.listChildren", ["parent_id": node.parentId.map { $0 as Any } ?? NSNull()]))
        return siblings.firstIndex { $0.id == node.id } ?? Int(Int32.max)
    }

    /// Undo for a deleted bookmark: the same title and address back at `index` in its folder (a new id).
    static func restore(_ node: BookmarkNode, at index: Int) {
        guard let url = node.url, let back = BookmarkNode(try? CtCore.call("bookmarks.addBookmark", [
            "parent_id": node.parentId.map { $0 as Any } ?? NSNull(), "url": url, "title": node.title,
        ])) else { return }
        _ = try? CtCore.call("bookmarks.moveBookmark", [
            "id": back.id, "new_parent": node.parentId.map { $0 as Any } ?? NSNull(), "new_index": index,
        ])
    }

    /// Writes an edit; a node moved to another folder goes to its end.
    static func apply(_ node: BookmarkNode, title: String, url: String?, parent: Int64?) {
        let name = title.trimmingCharacters(in: .whitespaces).isEmpty ? node.title : title.trimmingCharacters(in: .whitespaces)
        let address = url?.trimmingCharacters(in: .whitespaces)
        _ = try? CtCore.call("bookmarks.updateBookmark", [
            "id": node.id, "title": name,
            "url": node.isFolder ? NSNull() : ((address?.isEmpty ?? true) ? node.url as Any : address as Any),
        ])
        if let parent, parent != node.parentId {
            _ = try? CtCore.call("bookmarks.moveBookmark", ["id": node.id, "new_parent": parent, "new_index": 1 << 30])
        }
    }

    /// The edit sheet: name, address (bookmarks only), folder, Delete and Save.
    static func edit(_ node: BookmarkNode, from host: UIViewController, onDelete: @escaping () -> Void, onSave: @escaping () -> Void) {
        let folders = BookmarkNode.list(try? CtCore.call("bookmarks.listFolders"))
        let editor = BookmarkEditor(node: node, folders: folders, onDelete: onDelete) { title, url, parent in
            apply(node, title: title, url: url, parent: parent)
            onSave()
        }
        host.present(editor, animated: true)
    }
}

/// Bookmarks (Android `BookmarksScreen`, DESIGN.md §5): one folder per screen, folders first,
/// letter icons, a ⋯ menu per row; a bookmark goes with Undo, a folder asks first.
@MainActor
final class BookmarksScreen: ListScreen, UIDocumentPickerDelegate {
    private weak var host: ScreenHost?
    private let folder: Int64?
    private var nodes: [BookmarkNode] = []
    private var importing = false

    init(host: ScreenHost, folder: Int64?) {
        self.host = host
        self.folder = folder
        let name = folder.flatMap { id in BookmarkNode.list(try? CtCore.call("bookmarks.listFolders")).first { $0.id == id } }
        super.init(title: name.flatMap { $0.parentId == nil ? nil : $0.title } ?? L("bookmarks"))
        let newFolder = UIBarButtonItem(image: UIImage(systemName: "folder.badge.plus"), primaryAction: UIAction { [weak self] _ in
            self?.newFolder()
        })
        newFolder.accessibilityLabel = L("new_folder")
        let more = UIBarButtonItem(image: UIImage(systemName: "ellipsis"), menu: UIMenu(children: [
            UIAction(title: L("import_bookmarks"), image: UIImage(systemName: "square.and.arrow.down")) { [weak self] _ in self?.importFile() },
            UIAction(title: L("export_bookmarks"), image: UIImage(systemName: "square.and.arrow.up")) { [weak self] _ in self?.exportFile() },
        ]))
        more.accessibilityLabel = L("more_options")
        navigationItem.rightBarButtonItems = [more, newFolder]
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        if isViewLoaded { reload() }
    }

    override func build() {
        nodes = Bookmarks.children(of: folder)
        // The Reading list sits above the tree at the top level (docs/09 §11.4); it is not a folder of it.
        if folder == nil {
            add(Tile(icon: "eyeglasses", title: L("reading_list"), subtitle: L("pages_saved_for_later")) { [weak self] in
                self?.host?.show(.readingList)
            })
        }
        if nodes.isEmpty {
            return note(folder == nil ? L("pages_you_bookmark_show_up_here") : L("this_folder_is_empty"))
        }
        for node in nodes { add(row(node)) }
    }

    private func row(_ node: BookmarkNode) -> Item {
        let title = node.title.isEmpty ? (node.isFolder ? L("folder") : node.domain) : node.title
        let menu = { [weak self] in self?.menu(node) ?? UIMenu() }
        if node.isFolder {
            return Item(title: title, symbol: "folder", trailingSymbol: "ellipsis", trailingLabel: L("more_for_x", title),
                        trailingMenu: menu, onTap: { [weak self] in self?.host?.show(.bookmarks(folder: node.id)) }, menu: menu)
        }
        let url = node.url ?? ""
        return Item(title: title, subtitle: node.domain, site: url, trailingSymbol: "ellipsis", trailingLabel: L("more_for_x", title),
                    trailingMenu: menu, onTap: { [weak self] in self?.host?.openPage(url) }, menu: menu)
    }

    private func menu(_ node: BookmarkNode) -> UIMenu {
        var actions: [UIAction] = []
        if let url = node.url {
            actions.append(UIAction(title: L("open_in_new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in
                self?.openInNewTab(url, incognito: false)
            })
            actions.append(UIAction(title: L("open_in_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in
                self?.openInNewTab(url, incognito: true)
            })
        }
        actions.append(UIAction(title: L("edit"), image: UIImage(systemName: "pencil")) { [weak self] _ in self?.edit(node) })
        actions.append(UIAction(title: L("delete"), image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
            self?.delete(node)
        })
        return UIMenu(children: actions)
    }

    private func openInNewTab(_ url: String, incognito: Bool) {
        host?.openInNewTab(url, incognito: incognito)
        showSnack(L(incognito ? "opened_in_new_incognito_tab" : "opened_in_new_tab"))
    }

    private func edit(_ node: BookmarkNode) {
        Bookmarks.edit(node, from: self, onDelete: { [weak self] in self?.delete(node) }, onSave: { [weak self] in self?.reload() })
    }

    /// The row titled `title` (tests).
    func delete(title: String) {
        if let node = nodes.first(where: { $0.title == title }) { delete(node) }
    }

    /// A bookmark goes at once with Undo; a folder, which may hold many, asks first.
    func delete(_ node: BookmarkNode) {
        if node.isFolder {
            confirmSheet(on: self, title: L("delete_x", node.title), message: L("bookmarks_and_folders_inside_it_are"),
                         action: L("delete")) { [weak self] in
                _ = Bookmarks.delete(node)
                self?.reload()
            }
            return
        }
        let index = Bookmarks.index(of: node)
        guard Bookmarks.delete(node) else { return }
        reload()
        showSnack(L("deleted_x", node.title)) { [weak self] in
            Bookmarks.restore(node, at: index)
            self?.reload()
        }
    }

    private func newFolder() {
        promptSheet(on: self, title: L("new_folder"), placeholder: L("name"), action: L("create")) { [weak self] name in
            guard let self else { return }
            _ = try? CtCore.call("bookmarks.addFolder", ["parent_id": self.folder.map { $0 as Any } ?? NSNull(), "title": name])
            self.reload()
        }
    }

    // MARK: Import and export (Netscape HTML, docs/09 §11)

    static func exportHtml() -> String? {
        try? CtCore.call("bookmarks.exportHtml") as? String
    }

    /// Bookmarks added from a file, or nil when it is not one (not UTF-8, unreadable).
    static func importHtml(_ data: Data) -> Int? {
        guard let html = String(data: data, encoding: .utf8) else { return nil }
        return (try? CtCore.call("bookmarks.importHtml", ["html": html]) as? NSNumber)?.intValue
    }

    private func exportFile() {
        guard let html = Self.exportHtml() else { return showSnack(L("bookmarks_could_not_be_exported")) }
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("bookmarks.html")
        do {
            try Data(html.utf8).write(to: file, options: .atomic)
        } catch {
            return showSnack(L("bookmarks_could_not_be_exported"))
        }
        importing = false
        let picker = UIDocumentPickerViewController(forExporting: [file], asCopy: true)
        picker.delegate = self
        present(picker, animated: true)
    }

    private func importFile() {
        importing = true
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.html], asCopy: true)
        picker.delegate = self
        present(picker, animated: true)
    }

    func documentPicker(_ controller: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) {
        guard importing else { return showSnack(L("bookmarks_exported")) }
        // A bookmarks file of 100 000 links is about 20 MB; anything larger is not one.
        guard let url = urls.first, let size = try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize, size <= 20 << 20,
              let data = try? Data(contentsOf: url), let added = Self.importHtml(data)
        else { return showSnack(L("this_file_could_not_be_read")) }
        reload()
        showSnack(added == 0 ? L("no_new_bookmarks_in_this_file") : LP("imported_bookmarks", added))
    }
}

/// Reading list (Android `ReadingListScreen`, docs/09 §11.4): unread first with a dot; opening a
/// page marks it read.
@MainActor
final class ReadingListScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("reading_list"))
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        if isViewLoaded { reload() }
    }

    override func build() {
        let nodes = BookmarkNode.list(try? CtCore.call("bookmarks.listReadingList"))
        guard !nodes.isEmpty else { return note(L("pages_you_save_for_later_show_up_here")) }
        let unread = nodes.filter(\.unread).count
        if unread > 0 { section(L("unread")) }
        for (i, node) in nodes.enumerated() {
            if i == unread, i > 0 { section(L("read")) }
            add(row(node))
        }
    }

    private func row(_ node: BookmarkNode) -> Item {
        let url = node.url ?? ""
        let title = node.title.isEmpty ? node.domain : node.title
        let menu = { [weak self] in self?.menu(node, title: title) ?? UIMenu() }
        return Item(title: title, subtitle: node.domain, site: url, trailingSymbol: "ellipsis",
                    trailingLabel: L("more_for_x", title), trailingMenu: menu, dimmed: !node.unread, dot: node.unread,
                    onTap: { [weak self] in
                        if node.unread { Self.setRead(node, true) }
                        self?.reload()
                        self?.host?.openPage(url)
                    }, menu: menu)
    }

    private func menu(_ node: BookmarkNode, title: String) -> UIMenu {
        guard let url = node.url else { return UIMenu() }
        return UIMenu(children: [
            UIAction(title: L("open_in_new_tab"), image: UIImage(systemName: "plus.square")) { [weak self] _ in
                if node.unread { Self.setRead(node, true) }
                self?.host?.openInNewTab(url, incognito: false)
                self?.reload()
                self?.showSnack(L("opened_in_new_tab"))
            },
            UIAction(title: L("open_in_incognito_tab"), image: UIImage(systemName: "theatermasks")) { [weak self] _ in
                self?.host?.openInNewTab(url, incognito: true)
                self?.showSnack(L("opened_in_new_incognito_tab"))
            },
            UIAction(title: L(node.unread ? "mark_as_read" : "mark_as_unread"),
                     image: UIImage(systemName: node.unread ? "checkmark.circle" : "circle")) { [weak self] _ in
                Self.setRead(node, node.unread)
                self?.reload()
            },
            UIAction(title: L("delete"), image: UIImage(systemName: "trash"), attributes: .destructive) { [weak self] _ in
                guard Bookmarks.delete(node) else { return }
                self?.reload()
                self?.showSnack(L("deleted_x", title)) { [weak self] in
                    // Back at the top, with its read mark.
                    if let back = BookmarkNode(try? CtCore.call("bookmarks.addToReadingList", ["url": url, "title": node.title])),
                       !node.unread {
                        Self.setRead(back, true)
                    }
                    self?.reload()
                }
            },
        ])
    }

    private static func setRead(_ node: BookmarkNode, _ read: Bool) {
        _ = try? CtCore.call("bookmarks.setRead", ["id": node.id, "read": read])
    }
}

/// The edit sheet (Android `editBookmark`): name, address, folder, Delete, Save.
@MainActor
final class BookmarkEditor: UIViewController {
    private let node: BookmarkNode
    private let folders: [BookmarkNode]
    private let onDelete: () -> Void
    private let onSave: (String, String?, Int64?) -> Void
    private let name = UITextField()
    private let address = UITextField()
    private let folderButton = UIButton(type: .system)
    private var target: Int64?

    init(node: BookmarkNode, folders: [BookmarkNode], onDelete: @escaping () -> Void,
         onSave: @escaping (String, String?, Int64?) -> Void) {
        self.node = node
        self.folders = folders
        self.onDelete = onDelete
        self.onSave = onSave
        target = node.parentId ?? folders.first { $0.parentId == nil }?.id
        super.init(nibName: nil, bundle: nil)
        if let sheet = sheetPresentationController {
            sheet.detents = [.medium(), .large()]
            sheet.prefersGrabberVisible = true
            sheet.preferredCornerRadius = 20
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Theme.color(.paper)
        let heading = UILabel()
        heading.text = L(node.isFolder ? "edit_folder" : "edit_bookmark")
        heading.font = Theme.font(.title, size: 20)
        heading.textColor = Theme.color(.ink)
        style(name, text: node.title, placeholder: L("name"))
        style(address, text: node.url ?? "", placeholder: L("address"))
        address.keyboardType = .URL
        address.autocapitalizationType = .none
        address.autocorrectionType = .no
        address.isHidden = node.isFolder
        var config = UIButton.Configuration.plain()
        config.image = UIImage(systemName: "folder")
        config.imagePadding = 16
        config.contentInsets = NSDirectionalEdgeInsets(top: 12, leading: 0, bottom: 12, trailing: 0)
        folderButton.configuration = config
        folderButton.contentHorizontalAlignment = .leading
        folderButton.tintColor = Theme.color(.inkMuted)
        folderButton.addAction(UIAction { [weak self] _ in self?.pickFolder() }, for: .touchUpInside)
        showFolder()
        let delete = UIButton(type: .system)
        delete.setTitle(L("delete"), for: .normal)
        delete.titleLabel?.font = Theme.font(.label, size: 16)
        delete.tintColor = Theme.color(.alert)
        delete.addAction(UIAction { [weak self] _ in
            self?.dismiss(animated: true)
            self?.onDelete()
        }, for: .touchUpInside)
        var primary = UIButton.Configuration.filled()
        primary.title = L("save")
        primary.baseBackgroundColor = Theme.color(.accent)
        primary.baseForegroundColor = Theme.color(.onAccent)
        primary.cornerStyle = .capsule
        primary.contentInsets = NSDirectionalEdgeInsets(top: 12, leading: 24, bottom: 12, trailing: 24)
        let save = UIButton(configuration: primary)
        save.addAction(UIAction { [weak self] _ in self?.save() }, for: .touchUpInside)
        let buttons = UIStackView(arrangedSubviews: [delete, UIView(), save])
        buttons.alignment = .center
        let stack = UIStackView(arrangedSubviews: [heading, name, address, folderButton, buttons])
        stack.axis = .vertical
        stack.spacing = 12
        stack.setCustomSpacing(20, after: heading)
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.topAnchor, constant: 28),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -20),
        ])
    }

    private func style(_ field: UITextField, text: String, placeholder: String) {
        field.text = text
        field.placeholder = placeholder
        field.accessibilityLabel = placeholder
        field.font = Theme.font(.body)
        field.textColor = Theme.color(.ink)
        field.backgroundColor = Theme.color(.field)
        field.layer.cornerRadius = 12
        field.clearButtonMode = .whileEditing
        field.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 12, height: 1))
        field.leftViewMode = .always
        field.heightAnchor.constraint(equalToConstant: 48).isActive = true
    }

    private func folderName(_ id: Int64?) -> String {
        guard let f = folders.first(where: { $0.id == id }), f.parentId != nil else { return L("bookmarks") }
        return f.title
    }

    private func showFolder() {
        folderButton.configuration?.attributedTitle = AttributedString("\(L("folder")): \(folderName(target))", attributes: AttributeContainer([
            .font: Theme.font(.body), .foregroundColor: Theme.color(.ink),
        ]))
    }

    /// The folder tree, indented by depth; a folder cannot move into itself.
    private func pickFolder() {
        let byParent = Dictionary(grouping: folders, by: \.parentId)
        var options: [(String, String)] = []
        func walk(_ parent: Int64?, _ depth: Int) {
            for f in byParent[parent] ?? [] where !(node.isFolder && f.id == node.id) {
                options.append(("\(f.id)", String(repeating: "    ", count: depth) + (f.parentId == nil ? L("bookmarks") : f.title)))
                walk(f.id, depth + 1)
            }
        }
        walk(nil, 0)
        let sheet = ChoiceSheet(title: L("move_to"), options: options, selected: target.map { "\($0)" } ?? "") { [weak self] id in
            self?.target = Int64(id)
            self?.showFolder()
        }
        present(sheet, animated: true)
    }

    private func save() {
        dismiss(animated: true)
        onSave(name.text ?? "", node.isFolder ? nil : address.text, target)
    }
}
