import UIKit

/// Whether buttons of these `widths` stand on each other instead of sharing a line (Android `sheetStacks`).
func sheetStacks(_ widths: [CGFloat], width: CGFloat, gap: CGFloat) -> Bool {
    (widths.max() ?? 0) > (width - gap) / 2
}

extension UIViewController {
    /// A question of the app's (a plain `Sheet`) or of a page (a system alert): nothing comes up
    /// over it, and a link from another app does not close it.
    var isQuestion: Bool { self is UIAlertController || type(of: self) == Sheet.self }
}

/// The app's one sheet (Android `Sheet`, DESIGN.md §5): the system's bottom sheet, as tall as its
/// content, radius 30. Every sheet is built from its parts, `heading` or `ask`, `message`, `field`,
/// `row`, `divider`, `button` and `actions`, so they all look the same.
@MainActor
class Sheet: UIViewController {
    let incognito: Bool
    private(set) var messages: [String] = []
    private(set) var fields: [UITextField] = []
    /// The field the keyboard opens for.
    var focus: UITextField?
    /// The sheet went away without an answer: swiped down, or closed by the app.
    var onClose: (() -> Void)?

    private let stack = UIStackView()
    private var pair: (box: UIStackView, cancel: UIButton, action: UIButton, stacked: Bool)?
    private var taps: [(title: String, run: () -> Void)] = []
    /// The answer is in; whatever else is pressed while the sheet goes does nothing.
    private(set) var answered = false
    private var fitted: CGFloat = 0
    private static let top: CGFloat = 26
    private var under: NSLayoutConstraint?
    /// The sheet rose off the home indicator with only that one's room under its last part.
    private var floated = false
    /// Room under the last part. The home indicator's, `safe`, is enough; without one the sheet
    /// keeps a margin of its own.
    static func bottom(safe: CGFloat) -> CGFloat { safe > 0 ? 4 : 16 }

    init(incognito: Bool = false) {
        self.incognito = incognito
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
        overrideUserInterfaceStyle = incognito ? .dark : .unspecified
        stack.axis = .vertical
        guard let sheet = sheetPresentationController else { return }
        sheet.detents = [.custom { [weak self] context in min(self?.height() ?? 300, context.maximumDetentValue) }]
        sheet.prefersGrabberVisible = true
        sheet.preferredCornerRadius = 30
        sheet.prefersEdgeAttachedInCompactHeight = true
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = color(.paper)
        let scroll = UIScrollView()
        scroll.alwaysBounceVertical = false
        for v in [scroll, stack] as [UIView] { v.translatesAutoresizingMaskIntoConstraints = false }
        scroll.addSubview(stack)
        view.addSubview(scroll)
        let under = scroll.contentLayoutGuide.bottomAnchor.constraint(equalTo: stack.bottomAnchor)
        self.under = under
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: view.topAnchor, constant: Self.top),
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            under,
            stack.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor),
            stack.trailingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.trailingAnchor),
        ])
    }

    override func viewDidLayoutSubviews() {
        super.viewDidLayoutSubviews()
        let now = height()
        guard abs(now - fitted) > 0.5, let sheet = sheetPresentationController else { return }
        fitted = now
        sheet.animateChanges { sheet.invalidateDetents() }
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        answered = false
        focus?.becomeFirstResponder()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        if let focus, !focus.isFirstResponder { focus.becomeFirstResponder() }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        guard isBeingDismissed || presentingViewController == nil, !answered else { return }
        answered = true
        onClose?()
    }

    /// The content's height at the sheet's width; the system adds the home indicator's room.
    private func height() -> CGFloat {
        let shown = viewIfLoaded?.window != nil ? view : presentingViewController?.view
        let insets = shown?.safeAreaInsets ?? .zero
        let width = (shown?.bounds.width ?? 390) - insets.left - insets.right
        if let pair {
            let widths = [pair.cancel, pair.action].map(\.intrinsicContentSize.width)
            let axis: NSLayoutConstraint.Axis = pair.stacked || sheetStacks(widths, width: width - 32, gap: 8) ? .vertical : .horizontal
            if pair.box.axis != axis {
                pair.box.axis = axis
                for b in axis == .vertical ? [pair.action, pair.cancel] : [pair.cancel, pair.action] { pair.box.addArrangedSubview(b) }
            }
        }
        let size = stack.systemLayoutSizeFitting(CGSize(width: width, height: 0), withHorizontalFittingPriority: .required,
                                                 verticalFittingPriority: .fittingSizeLevel)
        // A short sheet floats above the home indicator and a taller one stands on it, about where the
        // two rooms differ: a sheet that stands with the larger and floats with the smaller would go
        // back and forth for good, and the app hangs in it. Once it floated it keeps the larger. The
        // keyboard takes the indicator's room away too, but at every height.
        if insets.bottom == 0, under?.constant == Self.bottom(safe: 34), !fields.contains(where: \.isFirstResponder) { floated = true }
        let room = Self.bottom(safe: floated ? 0 : insets.bottom)
        under?.constant = room
        return ceil(size.height) + Self.top + room
    }

    func color(_ token: Theme.Token) -> UIColor { Theme.color(token, incognito: incognito) }

    // MARK: Answers

    /// Closes the sheet, and anything over it; `then` runs once it is gone, so it can put up the
    /// next one, or `atOnce`, behind it as it goes.
    func close(atOnce: Bool = false, _ then: @escaping () -> Void = {}) {
        guard let presenter = presentingViewController else { return then() }
        guard !answered else { return }
        answered = true
        let go = { presenter.dismiss(animated: true, completion: atOnce ? nil : then) }
        // UIKit drops a dismissal while the sheet still comes in (Return on a keyboard is that fast).
        if isBeingPresented, let coming = transitionCoordinator {
            coming.animate(alongsideTransition: nil) { _ in go() }
        } else { go() }
        if atOnce { then() }
    }

    /// The rows' and buttons' titles, in order.
    var choices: [String] { taps.map(\.title) }

    /// Does what a tap on the row or button called `title` does.
    @discardableResult
    func press(_ title: String) -> Bool {
        guard let tap = taps.first(where: { $0.title == title }) else { return false }
        tap.run()
        return true
    }

    /// Takes the parts out, to build them again after a change.
    func clear() {
        for v in stack.arrangedSubviews { v.removeFromSuperview() }
        (pair, taps, fields, messages) = (nil, [], [], [])
        viewIfLoaded?.setNeedsLayout()
    }

    // MARK: Parts

    /// A view across the sheet, `side` points in from its edges.
    func add(_ v: UIView, side: CGFloat = 16, top: CGFloat = 0, bottom: CGFloat = 0) {
        let box = UIStackView(arrangedSubviews: [v])
        box.layoutMargins = .init(top: top, left: side, bottom: bottom, right: side)
        box.isLayoutMarginsRelativeArrangement = true
        // Its height must not follow where the sheet stands: that follows its height.
        box.insetsLayoutMarginsFromSafeArea = false
        stack.addArrangedSubview(box)
        floated = false
    }

    private func label(_ text: String, _ font: UIFont, _ token: Theme.Token) -> UILabel {
        let l = UILabel()
        l.text = text
        l.font = font
        l.textColor = color(token)
        l.numberOfLines = 0
        return l
    }

    @discardableResult
    func heading(_ text: String) -> UILabel {
        title = text
        let l = label(text, Theme.font(.title, size: 20), .ink)
        l.accessibilityTraits = .header
        add(l, side: 20, top: 4, bottom: 12)
        return l
    }

    @discardableResult
    func message(_ text: String, _ token: Theme.Token = .inkMuted) -> UILabel {
        messages.append(text)
        let l = label(text, Theme.font(.body, size: 15), token)
        add(l, side: 20, bottom: 12)
        return l
    }

    /// A question's head, centred: `symbol` on a tinted disc, the question, and what follows from it.
    func ask(_ symbol: String, _ title: String, _ text: String? = nil, danger: Bool = false) {
        let disc = disc(symbol, size: 64, point: 24, ink: danger ? .alert : .ink,
                        fill: danger ? color(.alert).withAlphaComponent(0.14) : color(.field))
        let middle = UIStackView(arrangedSubviews: [disc])
        middle.axis = .vertical
        middle.alignment = .center
        add(middle, top: 6, bottom: 10)
        heading(title).textAlignment = .center
        if let text { message(text).textAlignment = .center }
    }

    /// `symbol` in the middle of a filled disc.
    func disc(_ symbol: String, size: CGFloat, point: CGFloat, ink: Theme.Token, fill: UIColor) -> UIView {
        let v = UIImageView(image: UIImage(systemName: symbol, withConfiguration: UIImage.SymbolConfiguration(pointSize: point, weight: .semibold)))
        v.contentMode = .center
        v.tintColor = color(ink)
        v.backgroundColor = fill
        v.layer.cornerRadius = size / 2
        NSLayoutConstraint.activate([v.widthAnchor.constraint(equalToConstant: size), v.heightAnchor.constraint(equalToConstant: size)])
        return v
    }

    /// A text field on the field tint; Return runs `onReturn`.
    @discardableResult
    func field(_ text: String, placeholder: String, url: Bool = false, onReturn: (() -> Void)? = nil) -> UITextField {
        let f = UITextField()
        f.text = text
        f.font = Theme.font(.body)
        f.textColor = color(.ink)
        f.tintColor = color(.accent)
        f.backgroundColor = color(.field)
        f.attributedPlaceholder = NSAttributedString(string: placeholder, attributes: [.foregroundColor: color(.inkMuted), .font: Theme.font(.body)])
        f.accessibilityLabel = placeholder
        f.layer.cornerRadius = 14
        f.leftView = UIView(frame: CGRect(x: 0, y: 0, width: 14, height: 1))
        f.leftViewMode = .always
        f.clearButtonMode = .whileEditing
        f.returnKeyType = .done
        if url {
            f.keyboardType = .URL
            f.autocapitalizationType = .none
            f.autocorrectionType = .no
        }
        f.heightAnchor.constraint(equalToConstant: 50).isActive = true
        f.addAction(UIAction { [weak f] _ in
            if let onReturn { onReturn() } else { f?.resignFirstResponder() }
        }, for: .primaryActionTriggered)
        fields.append(f)
        add(f, bottom: 10)
        return f
    }

    func divider() {
        let line = UIView()
        line.backgroundColor = color(.line)
        line.heightAnchor.constraint(equalToConstant: 1).isActive = true
        add(line, side: 20, top: 8, bottom: 8)
    }

    /// A row: `symbol` or a view of its own (`lead`), title, optional `end` view; `selected` fills
    /// and ticks it as the current choice. A tap closes the sheet, unless `closes` is false.
    @discardableResult
    func row(_ symbol: String?, _ title: String, lead: UIView? = nil, end: UIView? = nil, oneLine: Bool = false,
             selected: Bool = false, closes: Bool = true, onTap: @escaping () -> Void) -> SheetRow {
        let icon = lead ?? symbol.map { name in
            let v = UIImageView(image: UIImage(systemName: name, withConfiguration: UIImage.SymbolConfiguration(pointSize: 19)))
            v.contentMode = .center
            v.tintColor = color(.ink)
            return v
        }
        let name = label(title, Theme.font(selected ? .urlDomain : .body), .ink)
        name.numberOfLines = oneLine ? 1 : 0
        let tick = selected ? disc("checkmark", size: 24, point: 11, ink: .onAccent, fill: color(.accent)) : nil
        let row = SheetRow(icon: icon, label: name, end: end ?? tick, rest: selected ? color(.field) : .clear, pressed: color(.field))
        row.accessibilityTraits = selected ? [.button, .selected] : .button
        let run: () -> Void = { [weak self] in
            if closes { self?.close(atOnce: true, onTap) } else { onTap() }
        }
        row.addAction(UIAction { _ in run() }, for: .touchUpInside)
        taps.append((title, run))
        add(row, side: 8)
        return row
    }

    /// A control of the sheet's own makes: `title` joins `choices`, and a tap runs `onTap`, which
    /// closes the sheet itself.
    func wire(_ control: UIControl, _ title: String, onTap: @escaping () -> Void) {
        control.addAction(UIAction { _ in onTap() }, for: .touchUpInside)
        Haptics.feel(.select, [control])
        taps.append((title, onTap))
    }

    private func pill(_ title: String, fill: Theme.Token, ink: Theme.Token, run: @escaping () -> Void) -> UIButton {
        var config = UIButton.Configuration.filled()
        config.cornerStyle = .capsule
        config.baseBackgroundColor = color(fill)
        config.baseForegroundColor = color(ink)
        config.attributedTitle = AttributedString(title, attributes: AttributeContainer([.font: Theme.font(.label, size: 16)]))
        config.titleAlignment = .center
        config.contentInsets = .init(top: 14, leading: 16, bottom: 14, trailing: 16)
        let b = UIButton(configuration: config)
        b.heightAnchor.constraint(greaterThanOrEqualToConstant: 52).isActive = true
        b.addAction(UIAction { _ in run() }, for: .touchUpInside)
        Haptics.feel(fill == .field ? .tap : .confirm, [b])
        taps.append((title, run))
        return b
    }

    /// One quiet button across the sheet; it closes the sheet.
    func button(_ title: String, onTap: @escaping () -> Void = {}) {
        add(pill(title, fill: .field, ink: .ink) { [weak self] in self?.close(atOnce: true, onTap) }, top: 8)
    }

    /// The end of every asking sheet: Cancel and the filled action, equally wide on one line, or on
    /// each other with the action first when `stacked` or when a label needs the room. Without
    /// `closes` the action closes the sheet itself, once its answer is complete.
    func actions(_ action: String, danger: Bool = false, cancel: String = L("cancel"), cancelDanger: Bool = false, stacked: Bool = false,
                 closes: Bool = true, onCancel: @escaping () -> Void = {}, onAction: @escaping () -> Void) {
        let no = pill(cancel, fill: .field, ink: cancelDanger ? .alert : .ink) { [weak self] in self?.close(onCancel) }
        let yes = pill(action, fill: danger ? .alert : .accent, ink: danger ? .paper : .onAccent) { [weak self] in
            if closes { self?.close(onAction) } else { onAction() }
        }
        let box = UIStackView(arrangedSubviews: [no, yes])
        box.spacing = 8
        box.distribution = .fillEqually
        pair = (box, no, yes, stacked)
        add(box, top: 8)
    }

    /// A site's letter on its tint, as a row's icon.
    static func siteIcon(_ site: String, title: String) -> UIView {
        let v = UIImageView(image: ListScreen.letter(for: site, title: title))
        v.contentMode = .scaleAspectFit
        return v
    }

    /// A search engine's mark, as a row's icon.
    static func engineIcon(_ engine: String) -> UIView {
        let v = UIImageView(image: EngineMark.tile(engine, side: 40))
        v.contentMode = .scaleAspectFit
        return v
    }
}

/// A row of the sheet, in a rounded field of its own that fills under a finger.
@MainActor
final class SheetRow: UIControl {
    private let rest: UIColor
    private let pressed: UIColor
    private let end: UIView?

    init(icon: UIView?, label: UILabel, end: UIView?, rest: UIColor, pressed: UIColor) {
        self.rest = rest
        self.pressed = pressed
        self.end = end
        super.init(frame: .zero)
        backgroundColor = rest
        layer.cornerRadius = 18
        label.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        for v in [icon, label, end].compactMap({ $0 }) {
            if !(v is UIControl) { v.isUserInteractionEnabled = false }
            v.translatesAutoresizingMaskIntoConstraints = false
            addSubview(v)
            v.centerYAnchor.constraint(equalTo: centerYAnchor).isActive = true
        }
        NSLayoutConstraint.activate([
            heightAnchor.constraint(greaterThanOrEqualToConstant: 56),
            label.leadingAnchor.constraint(equalTo: icon?.trailingAnchor ?? leadingAnchor, constant: icon == nil ? 12 : 16),
            label.topAnchor.constraint(greaterThanOrEqualTo: topAnchor, constant: 8),
            label.trailingAnchor.constraint(equalTo: end?.leadingAnchor ?? trailingAnchor, constant: -12),
        ])
        if let icon {
            NSLayoutConstraint.activate([
                icon.leadingAnchor.constraint(equalTo: leadingAnchor, constant: 12),
                icon.widthAnchor.constraint(equalToConstant: 24), icon.heightAnchor.constraint(equalToConstant: 24),
            ])
        }
        if let end {
            end.setContentHuggingPriority(.required, for: .horizontal)
            end.trailingAnchor.constraint(equalTo: trailingAnchor, constant: end is UIControl ? 0 : -12).isActive = true
            end.widthAnchor.constraint(lessThanOrEqualTo: widthAnchor, multiplier: 0.5).isActive = true
        }
        isAccessibilityElement = true
        accessibilityLabel = label.text
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var isHighlighted: Bool {
        didSet { backgroundColor = isHighlighted ? pressed : rest }
    }

    override var accessibilityValue: String? {
        get { (end as? UILabel)?.text }
        set {}
    }
}

/// A sheet of rows with the current one marked (Android `choiceSheet`): a tap picks and closes.
/// Picking the current option does nothing, except for options in `repick` that ask for more
/// ("Custom address"): those report once the sheet is gone, so the next one can come up.
@MainActor
final class ChoiceSheet: Sheet {
    private let selected: String
    private let repick: Set<String>
    private let onPick: (String) -> Void

    init(title: String, message: String? = nil, options: [(String, String)], selected: String, repick: Set<String> = [],
         lead: ((String) -> UIView)? = nil, onPick: @escaping (String) -> Void) {
        self.selected = selected
        self.repick = repick
        self.onPick = onPick
        super.init()
        heading(title)
        if let message { self.message(message) }
        for (id, label) in options {
            let row = row(nil, label, lead: lead?(id), selected: id == selected, closes: false) { [weak self] in self?.pick(id) }
            Haptics.feel(.select, [row])
        }
    }

    /// Closes the sheet and reports `id` when it changes something.
    func pick(_ id: String) {
        let more = repick.contains(id)
        close(atOnce: !more) { [onPick, selected] in
            if more || id != selected { onPick(id) }
        }
    }
}

/// Asks for one line of text: a name, an address, a list URL (Android `promptSheet`).
@MainActor
func promptSheet(on host: UIViewController, title: String, placeholder: String, action: String,
                 initial: String = "", url: Bool = false, password: Bool = false, message: String? = nil, incognito: Bool = false,
                 onDone: @escaping (String) -> Void) {
    let sheet = Sheet(incognito: incognito)
    sheet.heading(title)
    if let message { sheet.message(message) }
    let done = { [weak sheet] in
        let text = sheet?.fields.first?.text?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !text.isEmpty { sheet?.close { onDone(text) } }
    }
    let field = sheet.field(initial, placeholder: placeholder, url: url, onReturn: done)
    if password {
        // Shown as typed, so nothing may correct or learn it.
        field.autocapitalizationType = .none
        field.autocorrectionType = .no
        field.spellCheckingType = .no
        field.smartQuotesType = .no
        field.smartDashesType = .no
    }
    sheet.focus = field
    sheet.actions(action, closes: false, onAction: done)
    host.present(sheet, animated: true)
}

/// Asks before something that cannot be undone (Android `confirmSheet`).
@MainActor
func confirmSheet(on host: UIViewController, title: String, message: String?, action: String, symbol: String = "trash",
                  danger: Bool = true, incognito: Bool = false, onConfirm: @escaping () -> Void) {
    let sheet = Sheet(incognito: incognito)
    sheet.ask(symbol, title, message, danger: danger)
    sheet.actions(action, danger: danger, stacked: true, onAction: onConfirm)
    host.present(sheet, animated: true)
}
