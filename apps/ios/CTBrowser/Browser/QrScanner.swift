import UIKit
import VisionKit

/// Scan a QR code (docs/09 §11.5 iOS): VisionKit's camera scanner, where the device has one.
@MainActor
enum QrScanner {
    /// Tests set this; nil asks VisionKit.
    static var override: Bool?

    static var isAvailable: Bool {
        override ?? (DataScannerViewController.isSupported && DataScannerViewController.isAvailable)
    }

    /// The camera full screen; the first QR code's text goes to `found` after it closes.
    static func make(found: @escaping (String) -> Void) -> UIViewController {
        QrScanSheet(found: found)
    }
}

private final class QrScanSheet: UIViewController, DataScannerViewControllerDelegate {
    private let found: (String) -> Void
    private let scanner = DataScannerViewController(recognizedDataTypes: [.barcode(symbologies: [.qr])],
                                                    isHighFrameRateTrackingEnabled: false, isHighlightingEnabled: true)
    private var done = false

    init(found: @escaping (String) -> Void) {
        self.found = found
        super.init(nibName: nil, bundle: nil)
        modalPresentationStyle = .fullScreen
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .black
        scanner.delegate = self
        addChild(scanner)
        scanner.view.translatesAutoresizingMaskIntoConstraints = false
        view.addSubview(scanner.view)
        scanner.didMove(toParent: self)
        let close = UIButton(type: .system)
        close.setImage(UIImage(systemName: "xmark", withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .semibold)), for: .normal)
        close.tintColor = .white
        close.backgroundColor = UIColor.black.withAlphaComponent(0.45)
        close.layer.cornerRadius = 22
        close.accessibilityLabel = L("cancel")
        close.addAction(UIAction { [weak self] _ in self?.dismiss(animated: true) }, for: .touchUpInside)
        let hint = UILabel()
        hint.text = L("point_the_camera_at_a_qr_code")
        hint.font = Theme.font(.label)
        hint.textColor = .white
        hint.textAlignment = .center
        hint.numberOfLines = 0
        for v in [close, hint] as [UIView] {
            v.translatesAutoresizingMaskIntoConstraints = false
            view.addSubview(v)
        }
        NSLayoutConstraint.activate([
            scanner.view.topAnchor.constraint(equalTo: view.topAnchor),
            scanner.view.bottomAnchor.constraint(equalTo: view.bottomAnchor),
            scanner.view.leadingAnchor.constraint(equalTo: view.leadingAnchor),
            scanner.view.trailingAnchor.constraint(equalTo: view.trailingAnchor),
            close.topAnchor.constraint(equalTo: view.safeAreaLayoutGuide.topAnchor, constant: 8),
            close.leadingAnchor.constraint(equalTo: view.safeAreaLayoutGuide.leadingAnchor, constant: 12),
            close.widthAnchor.constraint(equalToConstant: 44),
            close.heightAnchor.constraint(equalToConstant: 44),
            hint.bottomAnchor.constraint(equalTo: view.safeAreaLayoutGuide.bottomAnchor, constant: -24),
            hint.leadingAnchor.constraint(equalTo: view.leadingAnchor, constant: 24),
            hint.trailingAnchor.constraint(equalTo: view.trailingAnchor, constant: -24),
        ])
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        try? scanner.startScanning()
    }

    override func viewWillDisappear(_ animated: Bool) {
        super.viewWillDisappear(animated)
        scanner.stopScanning()
    }

    func dataScanner(_ dataScanner: DataScannerViewController, didAdd addedItems: [RecognizedItem], allItems: [RecognizedItem]) {
        take(addedItems)
    }

    func dataScanner(_ dataScanner: DataScannerViewController, didTapOn item: RecognizedItem) {
        take([item])
    }

    private func take(_ items: [RecognizedItem]) {
        guard !done else { return }
        for item in items {
            guard case .barcode(let code) = item, let text = code.payloadStringValue, !text.isEmpty else { continue }
            done = true
            let found = found
            dismiss(animated: true) { found(text) }
            return
        }
    }
}
