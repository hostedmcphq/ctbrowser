import UIKit

/// A bottom sheet of radio rows (Android's `choiceSheet`): a tap picks and closes. Picking the
/// current option does nothing, except for options in `repick` that ask for more ("Custom address").
@MainActor
final class ChoiceSheet: UIViewController {
    private let options: [(id: String, label: String)]
    var optionLabels: [String] { options.map(\.label) }
    private let selected: String
    private let repick: Set<String>
    private let onPick: (String) -> Void
    private let heading: String

    init(title: String, options: [(String, String)], selected: String, repick: Set<String> = [],
         onPick: @escaping (String) -> Void) {
        heading = title
        self.options = options.map { (id: $0.0, label: $0.1) }
        self.selected = selected
        self.repick = repick
        self.onPick = onPick
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
        let rows = CGFloat(options.count)
        if let sheet = sheetPresentationController {
            sheet.detents = [.custom { context in min(72 + rows * 52 + 24, context.maximumDetentValue) }, .large()]
            sheet.prefersGrabberVisible = true
            sheet.preferredCornerRadius = 20
        }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = Theme.color(.paper)
        let titleLabel = UILabel()
        titleLabel.text = heading
        titleLabel.font = Theme.font(.title, size: 20)
        titleLabel.textColor = Theme.color(.ink)
        titleLabel.accessibilityTraits = .header
        let stack = UIStackView(arrangedSubviews: [titleLabel])
        stack.axis = .vertical
        stack.setCustomSpacing(12, after: titleLabel)
        for option in options { stack.addArrangedSubview(row(option)) }
        let scroll = UIScrollView()
        scroll.translatesAutoresizingMaskIntoConstraints = false
        stack.translatesAutoresizingMaskIntoConstraints = false
        scroll.addSubview(stack)
        view.addSubview(scroll)
        NSLayoutConstraint.activate([
            scroll.topAnchor.constraint(equalTo: view.topAnchor, constant: 28),
            scroll.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scroll.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            scroll.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            stack.topAnchor.constraint(equalTo: scroll.contentLayoutGuide.topAnchor),
            stack.bottomAnchor.constraint(equalTo: scroll.contentLayoutGuide.bottomAnchor, constant: -16),
            stack.leadingAnchor.constraint(equalTo: scroll.frameLayoutGuide.leadingAnchor, constant: 20),
            stack.trailingAnchor.constraint(equalTo: scroll.frameLayoutGuide.trailingAnchor, constant: -20),
        ])
    }

    private func row(_ option: (id: String, label: String)) -> UIView {
        let on = option.id == selected
        var config = UIButton.Configuration.plain()
        config.image = UIImage(systemName: on ? "largecircle.fill.circle" : "circle")
        config.imagePadding = 16
        config.contentInsets = NSDirectionalEdgeInsets(top: 14, leading: 0, bottom: 14, trailing: 0)
        config.attributedTitle = AttributedString(option.label, attributes: AttributeContainer([
            .font: Theme.font(.body), .foregroundColor: Theme.color(.ink),
        ]))
        let button = UIButton(configuration: config)
        button.tintColor = Theme.color(on ? .accent : .inkMuted)
        button.contentHorizontalAlignment = .leading
        button.accessibilityTraits = on ? [.button, .selected] : .button
        button.addAction(UIAction { [weak self] _ in self?.pick(option.id) }, for: .touchUpInside)
        button.heightAnchor.constraint(greaterThanOrEqualToConstant: 52).isActive = true
        return button
    }

    /// Closes the sheet and reports `id` when it changes something.
    func pick(_ id: String) {
        let changed = id != selected || repick.contains(id)
        if presentingViewController != nil { dismiss(animated: true) }
        if changed { onPick(id) }
    }
}

/// A one-field dialog (Android's `promptSheet`): a name, an address, a list URL.
@MainActor
func promptSheet(on host: UIViewController, title: String, placeholder: String, action: String,
                 initial: String = "", url: Bool = false, message: String? = nil, onDone: @escaping (String) -> Void) {
    let alert = UIAlertController(title: title, message: message, preferredStyle: .alert)
    alert.addTextField { field in
        field.placeholder = placeholder
        field.text = initial
        field.clearButtonMode = .whileEditing
        if url {
            field.keyboardType = .URL
            field.autocapitalizationType = .none
            field.autocorrectionType = .no
        }
    }
    alert.addAction(UIAlertAction(title: L("cancel"), style: .cancel))
    alert.addAction(UIAlertAction(title: action, style: .default) { [weak alert] _ in
        let text = alert?.textFields?.first?.text?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        if !text.isEmpty { onDone(text) }
    })
    host.present(alert, animated: true)
}

/// A question before something that cannot be undone (Android `confirmSheet`).
@MainActor
func confirmSheet(on host: UIViewController, title: String, message: String?, action: String,
                  onConfirm: @escaping () -> Void) {
    let alert = UIAlertController(title: title, message: message, preferredStyle: .alert)
    alert.addAction(UIAlertAction(title: L("cancel"), style: .cancel))
    alert.addAction(UIAlertAction(title: action, style: .destructive) { _ in onConfirm() })
    host.present(alert, animated: true)
}
