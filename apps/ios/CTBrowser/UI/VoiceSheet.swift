import UIKit

/// "Listening…" with the words heard so far and Cancel (docs/09 §11.5 iOS). Listening starts when
/// the sheet is up; the text goes to `onText` after the sheet closes.
@MainActor
final class VoiceSheet: Sheet {
    let statusLabel = UILabel()
    let heardLabel = UILabel()
    var onText: ((String) -> Void)?
    /// Listening could not start.
    var onFail: (() -> Void)?
    private let voice: VoiceSearch
    private var mic: UIView?

    init(voice: VoiceSearch, incognito: Bool) {
        self.voice = voice
        super.init(incognito: incognito)
        statusLabel.text = L("listening")
        statusLabel.font = Theme.font(.label)
        statusLabel.textColor = color(.inkMuted)
        heardLabel.font = Theme.font(.title, size: 22)
        heardLabel.textColor = color(.ink)
        heardLabel.numberOfLines = 3
        heardLabel.textAlignment = .center
        // Room for two lines from the start: the sheet does not jump with the first words.
        heardLabel.heightAnchor.constraint(greaterThanOrEqualToConstant: 60).isActive = true
        let mic = disc("mic.fill", size: 72, point: 30, ink: .onAccent, fill: color(.accent))
        self.mic = mic
        let middle = UIStackView(arrangedSubviews: [statusLabel, mic, heardLabel])
        middle.axis = .vertical
        middle.alignment = .center
        middle.spacing = 16
        add(middle, side: 24, top: 8)
        button(L("cancel")) { voice.cancel() }
        onClose = { voice.cancel() }
        voice.onPartial = { [weak self] in
            self?.heardLabel.text = $0
            UIAccessibility.post(notification: .announcement, argument: $0)
        }
        voice.onResult = { [weak self] text in self?.close { self?.onText?(text) } }
        voice.onEnd = { [weak self] in self?.close() }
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

    private func pulse() {
        guard !UIAccessibility.isReduceMotionEnabled else { return }
        UIView.animate(withDuration: 0.8, delay: 0, options: [.autoreverse, .repeat, .allowUserInteraction]) {
            self.mic?.transform = CGAffineTransform(scaleX: 1.08, y: 1.08)
        }
    }
}
