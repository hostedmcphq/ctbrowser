import UIKit

/// When the toolbar may hide (docs/decisions/2026-12-07-setelan-via.md §5.6), the same rules as
/// Android's `BarVisibility`.
enum BarVisibility {
    struct State: Equatable {
        var atTop = false
        var error = false
        /// The omnibox or find in page is open.
        var editing = false
        var keyboard = false
        /// The page is no taller than the screen plus the bar.
        var shortPage = false
        var voiceOver = false
        /// Settings › Appearance › Hide the toolbar when scrolling.
        var enabled = true
        var newTab = false
    }

    /// How far the bar is out (pt, 0 = shown) and the downward scroll not yet past the threshold.
    struct Motion: Equatable {
        var offset: CGFloat = 0
        var pending: CGFloat = 0
    }

    static let threshold: CGFloat = 8

    static func pinned(_ s: State) -> Bool {
        !s.enabled || s.atTop || s.error || s.editing || s.keyboard || s.shortPage || s.voiceOver || s.newTab
    }

    /// The page scrolled by `dy` (down positive): the bar moves with it once the page went
    /// `threshold` down since the last upward scroll, between shown and `height` out.
    static func step(_ m: Motion, _ dy: CGFloat, height: CGFloat, threshold: CGFloat = threshold) -> Motion {
        if dy < 0 { return Motion(offset: max(0, m.offset + dy), pending: 0) }
        let pending = m.pending + dy
        if pending <= threshold { return Motion(offset: m.offset, pending: pending) }
        let moved = m.pending >= threshold ? dy : pending - threshold
        return Motion(offset: min(height, m.offset + moved), pending: pending)
    }

    /// Where the bar rests when scrolling stops: out when more than half of it is.
    static func settle(_ offset: CGFloat, height: CGFloat) -> CGFloat { offset * 2 > height ? height : 0 }
}

/// Hides the toolbar while the page scrolls (§5.6). While the page moves, the bar, its background,
/// the group strip and, for a top bar, the page move by `transform`: no layout per frame. When
/// scrolling stops the bar rests shown or hidden, and one constraint change lays the page out
/// in the room it left, where it was already drawn.
@MainActor
final class BarHider {
    struct Views {
        let bar: UIView
        let strip: UIView
        let background: UIView
        let content: UIView
        /// `topBar.top` to the safe area (top bar) and `topBar.bottom` to the keyboard (bottom bar).
        let topEdge: NSLayoutConstraint
        let bottomEdge: NSLayoutConstraint
    }

    private let views: Views
    private let atBottom: () -> Bool
    private let state: () -> BarVisibility.State?
    private let height: () -> CGFloat
    private(set) var motion = BarVisibility.Motion()
    /// How much of the chrome the layout keeps out: 0, or all of it after resting hidden.
    private(set) var laid: CGFloat = 0
    private var rest: DispatchWorkItem?

    init(views: Views, atBottom: @escaping () -> Bool, height: @escaping () -> CGFloat,
         state: @escaping () -> BarVisibility.State?) {
        self.views = views
        self.atBottom = atBottom
        self.height = height
        self.state = state
    }

    var hidden: Bool { motion.offset > 0 }

    /// The page in view scrolled by `dy`, down positive.
    func scrolled(_ dy: CGFloat) {
        guard let s = state() else { return }
        if BarVisibility.pinned(s) { return show() }
        motion = BarVisibility.step(motion, dy, height: height())
        place()
        rest?.cancel()
        let item = DispatchWorkItem { [weak self] in MainActor.assumeIsolated { self?.settle() } }
        rest = item
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.15, execute: item)
    }

    /// The bar back in full at once: a page starts, a tab switches, the omnibox opens.
    func show() {
        rest?.cancel()
        guard motion.offset != 0 || laid != 0 else { return }
        motion = .init()
        if laid != 0 { lay(0) }
        place()
    }

    /// Scrolling stopped (also called by tests).
    func settle() {
        rest?.cancel()
        guard let s = state(), !BarVisibility.pinned(s) else { return show() }
        let to = BarVisibility.settle(motion.offset, height: height())
        motion.offset = to
        if to != laid { lay(to) }
        place()
    }

    /// The bar moved to the other edge: shown, constraints back.
    func reset() {
        rest?.cancel()
        motion = .init()
        lay(0)
        place()
    }

    private func lay(_ out: CGFloat) {
        laid = out
        views.topEdge.constant = -out
        views.bottomEdge.constant = out
        views.content.superview?.layoutIfNeeded()
    }

    /// What the layout does not do yet, done by moving the views; the bar fades as it goes.
    private func place() {
        let shift = motion.offset - laid
        let bottom = atBottom()
        let move = CGAffineTransform(translationX: 0, y: bottom ? shift : -shift)
        views.bar.transform = move
        views.strip.transform = move
        views.background.transform = move
        // A bottom bar slides off below the page; a top bar takes the page up with it.
        views.content.transform = bottom ? .identity : move
        let h = max(1, height())
        let alpha = 1 - min(1, motion.offset / h)
        views.bar.alpha = alpha
        views.strip.alpha = alpha
    }
}
