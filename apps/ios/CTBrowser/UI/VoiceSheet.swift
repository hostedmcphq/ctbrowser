import UIKit

/// "Listening…" with the words heard so far and Cancel (docs/09 §11.5 iOS). Listening starts when
/// the sheet is up; the text goes to `onText` after the sheet closes.
@MainActor
final class VoiceSheet: UIViewController, UIAdaptivePresentationControllerDelegate {
    let statusLabel = UILabel()
    let heardLabel = UILabel()
    let cancelButton = UIButton(type: .system)
    var onText: ((String) -> Void)?
    /// Listening could not start.
    var onFail: (() -> Void)?
    private let voice: VoiceSearch
    private let mic = UIImageView(image: UIImage(systemName: "mic.fill", withConfiguration: UIImage.SymbolConfiguration(pointSize: 30)))
    private let incognito: Bool

    init(voice: VoiceSearch, incognito: Bool) {
        self.voice = voice
        self.incognito = incognito
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .pageSheet
        if let sheet = sheetPresentationController {
            sheet.detents = [.custom { context in min(300, context.maximumDetentValue) }]
            sheet.prefersGrabberVisible = true
            sheet.preferredCornerRadius = 20
        }
        overrideUserInterfaceStyle = incognito ? .dark : .unspecified
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        let i = incognito
        view.backgroundColor = Theme.color(.paper, incognito: i)
        presentationController?.delegate = self
        statusLabel.text = L("listening")
        statusLabel.font = Theme.font(.label)
        statusLabel.textColor = Theme.color(.inkMuted, incognito: i)
        heardLabel.font = Theme.font(.title, size: 22)
        heardLabel.textColor = Theme.color(.ink, incognito: i)
        heardLabel.numberOfLines = 3
        heardLabel.textAlignment = .center
        mic.tintColor = Theme.color(.onAccent, incognito: i)
        mic.contentMode = .center
        mic.backgroundColor = Theme.color(.accent, incognito: i)
        mic.layer.cornerRadius = 36
        mic.isAccessibilityElement = false
        var config = UIButton.Configuration.plain()
        config.attributedTitle = AttributedString(L("cancel"), attributes: AttributeContainer([.font: Theme.font(.label)]))
        config.baseForegroundColor = Theme.color(.accent, incognito: i)
        cancelButton.configuration = config
        cancelButton.addAction(UIAction { [weak self] _ in self?.voice.cancel() }, for: .touchUpInside)
        let stack = UIStackView(arrangedSubviews: [statusLabel, mic, heardLabel, cancelButton])
        stack.axis = .vertical
        stack.alignment = .center
        stack.spacing = 16
        stack.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(stack)
        NSLayoutConstraint.activate([
            mic.widthAnchor.constraint(equalToConstant: 72),
            mic.heightAnchor.constraint(equalToConstant: 72),
            stack.topAnchor.constraint(equalTo: view.topAnchor, constant: 32),
            stack.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 24),
            stack.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -24),
        ])
        voice.onPartial = { [weak self] in
            self?.heardLabel.text = $0
            UIAccessibility.post(notification: .announcement, argument: $0)
        }
        voice.onResult = { [weak self] text in self?.close { self?.onText?(text) } }
        voice.onEnd = { [weak self] in self?.close {} }
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        do {
            try voice.start()
            pulse()
        } catch {
            close { [weak self] in self?.onFail?() }
        }
    }

    /// Swiped down: nothing is searched.
    func presentationControllerDidDismiss(_ presentationController: UIPresentationController) {
        voice.cancel()
    }

    private func pulse() {
        guard !UIAccessibility.isReduceMotionEnabled else { return }
        UIView.animate(withDuration: 0.8, delay: 0, options: [.autoreverse, .repeat, .allowUserInteraction]) {
            self.mic.transform = CGAffineTransform(scaleX: 1.08, y: 1.08)
        }
    }

    private func close(_ then: @escaping () -> Void) {
        guard let presenter = presentingViewController else { return then() }
        presenter.dismiss(animated: true, completion: then)
    }
}
