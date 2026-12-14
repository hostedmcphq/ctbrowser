import UIKit

/// Colours for view source (docs/decisions/2026-12-05-laporan-privasi.md §5.4, Android
/// `SourceHighlighter`): tags, attribute names, quoted values and comments, per line. One pass over
/// the whole source, since a comment, a tag or a string can run over lines; `<script>` and
/// `<style>` bodies are left plain. Offsets are UTF-16 units, as `NSString` counts them.
enum SourceHighlighter {
    enum Kind: UInt8 { case tag = 1, attr, string, comment }

    struct Span: Equatable {
        let start: Int
        let end: Int
        let kind: Kind
    }

    /// Spans per line of `source` (lines split at `\n`), offsets within the line.
    static func lines(_ source: String) -> [[Span]] { lines(Array(source.utf16)) }

    static func lines(_ s: [UInt16]) -> [[Span]] {
        let kinds = kinds(s)
        var out: [[Span]] = []
        var lineStart = 0
        let n = s.count
        while true {
            var end = lineStart
            while end < n, s[end] != newline { end += 1 }
            var spans: [Span] = []
            var i = lineStart
            while i < end {
                let k = kinds[i]
                if k == 0 { i += 1; continue }
                var j = i + 1
                while j < end, kinds[j] == k { j += 1 }
                spans.append(Span(start: i - lineStart, end: j - lineStart, kind: Kind(rawValue: k)!))
                i = j
            }
            out.append(spans)
            if end >= n { break }
            lineStart = end + 1
        }
        return out
    }

    private static let newline = UInt16(UInt8(ascii: "\n"))
    private static let lt = UInt16(UInt8(ascii: "<")), gt = UInt16(UInt8(ascii: ">")), slash = UInt16(UInt8(ascii: "/"))
    private static let bang = UInt16(UInt8(ascii: "!")), question = UInt16(UInt8(ascii: "?")), equals = UInt16(UInt8(ascii: "="))
    private static let dquote = UInt16(UInt8(ascii: "\"")), squote = UInt16(UInt8(ascii: "'"))

    private static func isSpace(_ c: UInt16) -> Bool {
        if c < 128 { return c == 32 || (9...13).contains(c) }
        return Unicode.Scalar(c).map { $0.properties.isWhitespace } ?? false
    }

    private static func isLetter(_ c: UInt16) -> Bool {
        if c < 128 { return (65...90).contains(c) || (97...122).contains(c) }
        return Unicode.Scalar(c).map { $0.properties.isAlphabetic } ?? false
    }

    private static func starts(_ s: [UInt16], _ prefix: String, at i: Int, ignoreCase: Bool = false) -> Bool {
        var j = i
        for u in prefix.utf16 {
            guard j < s.count else { return false }
            let c = s[j]
            let same = ignoreCase && c < 128 && u < 128 ? lower(c) == lower(u) : c == u
            if !same { return false }
            j += 1
        }
        return true
    }

    private static func lower(_ c: UInt16) -> UInt16 { (65...90).contains(c) ? c + 32 : c }

    private static func index(_ s: [UInt16], of text: String, from: Int, ignoreCase: Bool = false) -> Int? {
        guard let first = text.utf16.first else { return from }
        var i = from
        while i < s.count {
            if (s[i] == first || (ignoreCase && lower(s[i]) == lower(first))) && starts(s, text, at: i, ignoreCase: ignoreCase) { return i }
            i += 1
        }
        return nil
    }

    private static func kinds(_ s: [UInt16]) -> [UInt8] {
        let n = s.count
        var k = [UInt8](repeating: 0, count: n)
        func fill(_ from: Int, _ to: Int, _ kind: Kind) {
            var i = from
            let end = min(to, n)
            while i < end { k[i] = kind.rawValue; i += 1 }
        }
        func through(_ c: UInt16, _ from: Int) -> Int {
            var i = from
            while i < n, s[i] != c { i += 1 }
            return i < n ? i + 1 : n
        }
        var i = 0
        while i < n {
            if s[i] != lt { i += 1; continue }
            if starts(s, "<!--", at: i) {
                let e = index(s, of: "-->", from: i + 4).map { $0 + 3 } ?? n
                fill(i, e, .comment)
                i = e
                continue
            }
            let next = i + 1 < n ? s[i + 1] : 32
            if next == bang || next == question || (next == slash && i + 2 < n && isLetter(s[i + 2])) {
                let e = through(gt, i)
                fill(i, e, .tag)
                i = e
                continue
            }
            if !isLetter(next) { i += 1; continue }
            // An opening tag: its name, then attributes up to '>' or '/>'.
            var j = i + 1
            while j < n, !isSpace(s[j]), s[j] != gt, s[j] != slash { j += 1 }
            let name = String(decoding: s[(i + 1)..<j].map(lower), as: UTF16.self)
            fill(i, j, .tag)
            var selfClosing = false
            var value = false
            while j < n {
                let c = s[j]
                if c == gt {
                    fill(j, j + 1, .tag)
                    j += 1
                    break
                } else if c == slash, j + 1 < n, s[j + 1] == gt {
                    fill(j, j + 2, .tag)
                    j += 2
                    selfClosing = true
                    break
                } else if isSpace(c) {
                    j += 1
                } else if c == equals {
                    value = true
                    j += 1
                } else if c == dquote || c == squote {
                    let e = through(c, j + 1)
                    fill(j, e, .string)
                    j = e
                    value = false
                } else if value {
                    var e = j
                    while e < n, !isSpace(s[e]), s[e] != gt { e += 1 }
                    fill(j, e, .string)
                    j = e
                    value = false
                } else {
                    var e = j + 1
                    while e < n, !isSpace(s[e]), s[e] != equals, s[e] != gt, !(s[e] == slash && e + 1 < n && s[e + 1] == gt) { e += 1 }
                    fill(j, e, .attr)
                    j = e
                }
            }
            i = j
            if !selfClosing, name == "script" || name == "style" {
                i = index(s, of: "</" + name, from: i, ignoreCase: true) ?? n
            }
        }
        return k
    }
}

/// View page source (§5.4, Android `ViewSourceScreen`): the page fetched again with the tab's
/// cookies, User-Agent and languages through the app's Secure DNS path; numbered monospace lines
/// with colours, wrapped by default, a search with a count and steps, and Copy all.
@MainActor
final class ViewSourceScreen: UIViewController, UITableViewDataSource, UITableViewDelegate, UITextFieldDelegate {
    /// Characters per row: long lines (minified code) are cut into rows, so no row is too wide to draw.
    private static let wrappedChunk = 2000
    private static let unwrappedChunk = 500
    private static let copyLimit = 200_000

    private let url: URL
    private weak var sourceTab: Tab?
    private(set) var loaded = false
    /// The notes over the source (tests): what it is, the 2 MB cut, or that there is none.
    private(set) var notes: [String] = []
    private var text: NSString = ""
    private var units: [UInt16] = []
    private var lineStarts: [Int] = [0]
    private var lineEnds: [Int] = []
    private var spans: [[SourceHighlighter.Span]] = []
    private var rowLine: [Int] = []
    private var rowFrom: [Int] = []
    private var rowTo: [Int] = []
    private var longestRow = 0
    private var wrap = true
    private var matches: [Int] = []
    private var current = -1
    private var query = ""
    private var search: Task<Void, Never>?

    private let stack = UIStackView()
    private let findBar = UIStackView()
    private let findField = UITextField()
    private let countLabel = UILabel()
    private let noteStack = UIStackView()
    private let scroll = UIScrollView()
    private let table = UITableView(frame: .zero, style: .plain)
    private let spinner = UIActivityIndicatorView(style: .medium)
    private let font = UIFont.monospacedSystemFont(ofSize: 12, weight: .regular)
    private lazy var charWidth = ("0" as NSString).size(withAttributes: [.font: font]).width
    private var gutter: CGFloat = 0

    init(url: URL, tab: Tab?) {
        self.url = url
        sourceTab = tab
        super.init(nibName: nil, bundle: nil)
        title = url.host() ?? url.absoluteString
        navigationItem.largeTitleDisplayMode = .never
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    /// The search count as shown, "1/3" (tests).
    var countText: String? { countLabel.text }

    /// Line `n` (from 1) without its line break; nil when there is no source or no such line.
    func line(_ n: Int) -> String? {
        guard n >= 1, n <= lineEnds.count else { return nil }
        return text.substring(with: NSRange(location: lineStarts[n - 1], length: lineEnds[n - 1] - lineStarts[n - 1]))
    }

    // MARK: View

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Theme.color(.paper)
        let menu = UIButton(type: .system)
        menu.setImage(UIImage(systemName: "ellipsis"), for: .normal)
        menu.accessibilityLabel = L("more_options")
        menu.showsMenuAsPrimaryAction = true
        menu.menu = UIMenu(children: [UIDeferredMenuElement.uncached { [weak self] done in
            MainActor.assumeIsolated { done(self?.menuElements() ?? []) }
        }])
        navigationItem.rightBarButtonItems = [
            UIBarButtonItem(customView: menu),
            UIBarButtonItem(image: UIImage(systemName: "magnifyingglass"), primaryAction: UIAction { [weak self] _ in self?.openFind() }),
        ]
        navigationItem.rightBarButtonItems?.last?.accessibilityLabel = L("find_in_page")
        buildFindBar()

        noteStack.axis = .vertical
        noteStack.spacing = 4
        noteStack.isLayoutMarginsRelativeArrangement = true
        noteStack.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 8, trailing: 16)

        table.dataSource = self
        table.delegate = self
        table.separatorStyle = .none
        table.backgroundColor = Theme.color(.paper)
        table.estimatedRowHeight = 16
        table.rowHeight = UITableView.automaticDimension
        table.register(SourceLineCell.self, forCellReuseIdentifier: "line")
        table.allowsSelection = false
        scroll.addSubview(table)
        scroll.alwaysBounceHorizontal = false
        scroll.showsVerticalScrollIndicator = false

        stack.axis = .vertical
        stack.translatesAutoresizingMaskIntoConstraints = false
        for v in [findBar, noteStack, scroll] { stack.addArrangedSubview(v) }
        view.addSubview(stack)
        spinner.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(spinner)
        NSLayoutConstraint.activate([
            stack.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            stack.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            spinner.centerXAnchor.constraint(equalTo: view.centerXAnchor),
            spinner.centerYAnchor.constraint(equalTo: view.centerYAnchor),
        ])
        spinner.startAnimating()
        Task { [weak self] in await self?.load() }
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        layoutTable()
    }

    /// Wrapped: the table is as wide as the screen. Unwrapped: as wide as the longest row, inside a
    /// sideways scroll.
    private func layoutTable() {
        let width = wrap ? scroll.bounds.width : max(scroll.bounds.width, gutter + CGFloat(longestRow) * charWidth + 32)
        let frame = CGRect(x: 0, y: 0, width: width, height: scroll.bounds.height)
        if table.frame != frame {
            table.frame = frame
            scroll.contentSize = frame.size
        }
    }

    private func buildFindBar() {
        findField.placeholder = L("find_in_page")
        findField.font = Theme.font(.body)
        findField.clearButtonMode = .whileEditing
        findField.returnKeyType = .search
        findField.autocorrectionType = .no
        findField.autocapitalizationType = .none
        findField.delegate = self
        findField.backgroundColor = Theme.color(.field)
        findField.layer.cornerRadius = 18
        findField.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 14, height: 1))
        findField.leftViewMode = .always
        findField.heightAnchor.constraint(equalToConstant: 36).isActive = true
        findField.addAction(UIAction { [weak self] _ in self?.find(self?.findField.text ?? "") }, for: .editingChanged)
        countLabel.font = Theme.font(.count)
        countLabel.textColor = Theme.color(.inkMuted)
        countLabel.setContentCompressionResistancePriority(.required, for: .horizontal)
        countLabel.setContentHuggingPriority(.required, for: .horizontal)
        func button(_ symbol: String, _ label: String, _ run: @escaping (ViewSourceScreen) -> Void) -> UIButton {
            let b = UIButton(type: .system)
            b.setImage(UIImage(systemName: symbol), for: .normal)
            b.tintColor = Theme.color(.ink)
            b.accessibilityLabel = label
            b.addAction(UIAction { [weak self] _ in self.map(run) }, for: .touchUpInside)
            b.widthAnchor.constraint(equalToConstant: 40).isActive = true
            return b
        }
        for v in [findField, countLabel, button("chevron.up", L("previous_match")) { $0.step(-1) },
                  button("chevron.down", L("next_match")) { $0.step(1) }, button("xmark", L("close")) { $0.closeFind() }] {
            findBar.addArrangedSubview(v)
        }
        findBar.axis = .horizontal
        findBar.alignment = .center
        findBar.spacing = 4
        findBar.isLayoutMarginsRelativeArrangement = true
        findBar.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 6, leading: 12, bottom: 6, trailing: 8)
        findBar.isHidden = true
    }

    private func menuElements() -> [UIMenuElement] {
        [
            UIAction(title: L("wrap_lines"), image: UIImage(systemName: "text.alignleft"), state: wrap ? .on : .off) { [weak self] _ in
                self?.setWrap(!(self?.wrap ?? true))
            },
            UIAction(title: L("copy_all"), image: UIImage(systemName: "doc.on.doc"),
                     attributes: text.length > 0 && text.length <= Self.copyLimit ? [] : .disabled) { [weak self] _ in
                guard let self else { return }
                UIPasteboard.general.string = self.text as String
                UIAccessibility.post(notification: .announcement, argument: L("copied"))
            },
        ]
    }

    // MARK: Loading

    private func load() async {
        guard let tab = sourceTab else { return show(nil) }
        let result = await SourceFetch.text(url: url, tab: tab)
        guard result.textual, result.status < 400, !result.body.isEmpty else { return show(nil) }
        let body = result.body
        // Lines and colours off the main thread: a 2 MB page is a few hundred thousand runs.
        let (units, starts, ends, spans) = await Task.detached(priority: .userInitiated) {
            let units = Array(body.utf16)
            var starts = [0], ends: [Int] = []
            for (i, u) in units.enumerated() where u == 10 {
                ends.append(i > 0 && units[i - 1] == 13 ? i - 1 : i)
                starts.append(i + 1)
            }
            ends.append(units.count)
            return (units, starts, ends, SourceHighlighter.lines(units))
        }.value
        self.units = units
        text = body as NSString
        lineStarts = starts
        lineEnds = ends
        self.spans = spans
        show(result.truncated ? L("showing_the_first_2_mb") : nil)
    }

    /// `cut`: the note for a cut source; no source at all when `units` is empty.
    private func show(_ cut: String?) {
        spinner.stopAnimating()
        spinner.isHidden = true
        notes = units.isEmpty ? [L("source_isn_t_available")] : [L("this_is_what_the_site_sends")] + (cut.map { [$0] } ?? [])
        for note in notes {
            let label = UILabel()
            label.text = note
            label.font = Theme.font(.caption)
            label.textColor = Theme.color(.inkMuted)
            label.numberOfLines = 0
            noteStack.addArrangedSubview(label)
        }
        scroll.isHidden = units.isEmpty
        gutter = CGFloat(String(lineEnds.count).count) * charWidth + 20
        buildRows()
        loaded = true
    }

    private func buildRows() {
        let chunk = wrap ? Self.wrappedChunk : Self.unwrappedChunk
        rowLine.removeAll(keepingCapacity: true)
        rowFrom.removeAll(keepingCapacity: true)
        rowTo.removeAll(keepingCapacity: true)
        longestRow = 0
        for line in lineEnds.indices {
            var from = lineStarts[line]
            let end = lineEnds[line]
            repeat {
                let to = min(end, from + chunk)
                rowLine.append(line)
                rowFrom.append(from)
                rowTo.append(to)
                longestRow = max(longestRow, to - from)
                from = to
            } while from < end
        }
        view.setNeedsLayout()
        view.layoutIfNeeded()
        table.reloadData()
    }

    func setWrap(_ on: Bool) {
        let top = table.indexPathsForVisibleRows?.first.map { rowFrom[$0.row] }
        wrap = on
        buildRows()
        scroll.contentOffset.x = 0
        if let top { table.scrollToRow(at: IndexPath(row: row(containing: top), section: 0), at: .top, animated: false) }
    }

    // MARK: Search

    func openFind() {
        findBar.isHidden = false
        findField.becomeFirstResponder()
    }

    private func closeFind() {
        findField.text = ""
        find("")
        findField.resignFirstResponder()
        findBar.isHidden = true
    }

    /// Every place `text` occurs, case ignored; the count shows "1/N" at the first one.
    func find(_ text: String) {
        query = text
        search?.cancel()
        guard !text.isEmpty, !units.isEmpty else {
            matches = []
            current = -1
            countLabel.text = nil
            table.reloadData()
            return
        }
        let source = self.text as String
        search = Task { [weak self] in
            let found = await Task.detached(priority: .userInitiated) { Self.places(of: text, in: source) }.value
            guard let self, !Task.isCancelled, self.query == text else { return }
            self.matches = found
            self.current = found.isEmpty ? -1 : 0
            self.showCurrent()
        }
    }

    /// UTF-16 offsets of every `text` in `source`, case ignored.
    nonisolated private static func places(of text: String, in source: String) -> [Int] {
        let source = source as NSString
        var out: [Int] = []
        var from = 0
        while from < source.length, !Task.isCancelled {
            let r = source.range(of: text, options: [.caseInsensitive, .literal], range: NSRange(location: from, length: source.length - from))
            if r.location == NSNotFound { break }
            out.append(r.location)
            from = r.location + max(r.length, 1)
        }
        return out
    }

    private func step(_ by: Int) {
        guard !matches.isEmpty else { return }
        current = (current + by + matches.count) % matches.count
        showCurrent()
    }

    private func showCurrent() {
        countLabel.text = L("x_of_y", current + 1, matches.count)
        table.reloadData()
        guard current >= 0 else { return }
        let at = matches[current]
        let row = row(containing: at)
        table.scrollToRow(at: IndexPath(row: row, section: 0), at: .middle, animated: false)
        if !wrap {
            let x = gutter + CGFloat(at - rowFrom[row]) * charWidth
            let visible = scroll.bounds.width
            if x < scroll.contentOffset.x || x > scroll.contentOffset.x + visible - 40 {
                scroll.contentOffset.x = max(0, min(x - visible / 3, scroll.contentSize.width - visible))
            }
        }
    }

    /// The row holding offset `at`: the last row starting at or before it.
    private func row(containing at: Int) -> Int {
        var lo = 0, hi = rowFrom.count - 1
        while lo < hi {
            let mid = (lo + hi + 1) / 2
            if rowFrom[mid] <= at { lo = mid } else { hi = mid - 1 }
        }
        return lo
    }

    func textFieldShouldReturn(_ textField: UITextField) -> Bool {
        step(1)
        return false
    }

    // MARK: Rows

    func tableView(_ tableView: UITableView, numberOfRowsInSection section: Int) -> Int { rowLine.count }

    func tableView(_ tableView: UITableView, cellForRowAt path: IndexPath) -> UITableViewCell {
        let cell = tableView.dequeueReusableCell(withIdentifier: "line", for: path) as! SourceLineCell
        let i = path.row
        let line = rowLine[i]
        let first = rowFrom[i] == lineStarts[line]
        cell.show(number: first ? "\(line + 1)" : "", text: attributed(i), gutter: gutter, wrap: wrap, font: font)
        return cell
    }

    private func attributed(_ i: Int) -> NSAttributedString {
        let from = rowFrom[i], to = rowTo[i], line = rowLine[i]
        let out = NSMutableAttributedString(string: text.substring(with: NSRange(location: from, length: to - from)),
                                            attributes: [.font: font, .foregroundColor: Theme.color(.ink)])
        let base = from - lineStarts[line]
        for span in spans[line] where span.end > base && span.start < base + (to - from) {
            let start = max(span.start, base), end = min(span.end, base + (to - from))
            let range = NSRange(location: start - base, length: end - start)
            switch span.kind {
            case .tag: out.addAttribute(.foregroundColor, value: Theme.color(.accent), range: range)
            case .attr: out.addAttribute(.foregroundColor, value: Theme.color(.alert), range: range)
            case .string: out.addAttribute(.foregroundColor, value: Theme.color(.inkMuted), range: range)
            case .comment:
                out.addAttributes([.foregroundColor: Theme.color(.inkMuted), .font: Self.italic(font)], range: range)
            }
        }
        if !matches.isEmpty {
            let length = (query as NSString).length
            var m = firstMatch(atOrAfter: from - length + 1)
            while m < matches.count, matches[m] < to {
                let start = max(matches[m], from), end = min(matches[m] + length, to)
                let range = NSRange(location: start - from, length: end - start)
                if m == current {
                    out.addAttributes([.backgroundColor: Theme.color(.accent), .foregroundColor: Theme.color(.onAccent)], range: range)
                } else {
                    out.addAttribute(.backgroundColor, value: Theme.color(.accentPill), range: range)
                }
                m += 1
            }
        }
        return out
    }

    private func firstMatch(atOrAfter at: Int) -> Int {
        var lo = 0, hi = matches.count
        while lo < hi {
            let mid = (lo + hi) / 2
            if matches[mid] < at { lo = mid + 1 } else { hi = mid }
        }
        return lo
    }

    private static func italic(_ font: UIFont) -> UIFont {
        font.fontDescriptor.withSymbolicTraits(.traitItalic).map { UIFont(descriptor: $0, size: font.pointSize) } ?? font
    }
}

/// One row of view source: the line number in the gutter (first row of a line only) and the text.
private final class SourceLineCell: UITableViewCell {
    private let number = UILabel()
    private let body = UILabel()
    private var gutterWidth: NSLayoutConstraint!
    private var wrapped: [NSLayoutConstraint] = []
    private var unwrapped: [NSLayoutConstraint] = []

    override init(style: UITableViewCell.CellStyle, reuseIdentifier: String?) {
        super.init(style: style, reuseIdentifier: reuseIdentifier)
        backgroundColor = Theme.color(.paper)
        number.textAlignment = .right
        number.textColor = Theme.color(.inkMuted)
        for v in [number, body] {
            v.translatesAutoresizingMaskIntoConstraints = false
            contentView.addSubview(v)
        }
        gutterWidth = number.widthAnchor.constraint(equalToConstant: 40)
        let bottom = body.bottomAnchor.constraint(equalTo: contentView.bottomAnchor, constant: -1)
        bottom.priority = .defaultHigh
        NSLayoutConstraint.activate([
            number.leadingAnchor.constraint(equalTo: contentView.leadingAnchor),
            number.firstBaselineAnchor.constraint(equalTo: body.firstBaselineAnchor),
            gutterWidth,
            body.leadingAnchor.constraint(equalTo: number.trailingAnchor, constant: 12),
            body.topAnchor.constraint(equalTo: contentView.topAnchor, constant: 1),
            bottom,
        ])
        wrapped = [body.trailingAnchor.constraint(equalTo: contentView.trailingAnchor, constant: -12)]
        unwrapped = [body.trailingAnchor.constraint(lessThanOrEqualTo: contentView.trailingAnchor, constant: -12)]
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    func show(number n: String, text: NSAttributedString, gutter: CGFloat, wrap: Bool, font: UIFont) {
        number.text = n
        number.font = font
        gutterWidth.constant = gutter - 12
        body.attributedText = text
        body.numberOfLines = wrap ? 0 : 1
        body.lineBreakMode = wrap ? .byCharWrapping : .byClipping
        NSLayoutConstraint.deactivate(wrap ? unwrapped : wrapped)
        NSLayoutConstraint.activate(wrap ? wrapped : unwrapped)
        accessibilityLabel = n.isEmpty ? text.string : "\(n) \(text.string)"
    }
}
