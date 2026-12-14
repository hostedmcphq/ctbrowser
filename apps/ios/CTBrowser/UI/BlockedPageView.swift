import UIKit

/// The page a filter list blocks (docs/09 §3.4), on the status page, like Android's
/// `ProblemPage.blocked`: Go back, or open it for this session.
final class BlockedPageView: StatusPageView {
    var onBack: (() -> Void)?
    var onOpen: (() -> Void)?

    override init(frame: CGRect) {
        super.init(frame: frame)
        onPrimary = { [weak self] in self?.onBack?() }
        onSecondary = { [weak self] in self?.onOpen?() }
    }

    func show(host: String, incognito: Bool) {
        show(symbol: "shield", tint: .accent, title: L("this_page_is_blocked_by_your_filters"),
             body: L("a_filter_list_you_use_blocks_x", host), code: nil, primary: L("go_back"),
             secondary: L("open_anyway"), secondaryTint: .inkMuted, incognito: incognito)
    }
}
