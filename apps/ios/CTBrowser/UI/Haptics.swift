import UIKit

/// What a touch felt like (owner, 7 December 2026: haptics on every tap, "di semua ada haptic
/// kalo bisa"). `HapticWindow` plays one for every control a finger fires; rows and swipes play
/// theirs where they act. Switches, sliders, pickers, menus and the refresh control already play
/// the system's own (HIG, Playing haptics), and the System Haptics setting decides for all.
@MainActor
enum Haptics {
    enum Kind: Int {
        /// A button, a row, an icon.
        case tap
        /// One choice among several: a level, a search engine, a colour.
        case select
        /// The screen's main action, the accent-filled button.
        case confirm
        /// A swipe that did what it was for: close a tab, next tab, back.
        case threshold
    }

    /// The events that mean a control acted on a touch.
    static let events: UIControl.Event = [.touchUpInside, .primaryActionTriggered, .valueChanged]

    /// Settings › Accessibility › Haptic feedback (docs/decisions/2026-12-07-settings-kategori.md);
    /// set from the settings at start and by the switch.
    static var enabled = true

    /// Plays `kind` once per touch: a row and the control in it play the first one asked. False
    /// when nothing played (switched off, or the same touch already played).
    @discardableResult
    static func play(_ kind: Kind) -> Bool {
        guard enabled else { return false }
        let now = CACurrentMediaTime()
        guard now - last >= 0.06 else { return false }
        last = now
        switch kind {
        case .tap: light.impactOccurred()
        case .select: selection.selectionChanged()
        case .confirm: medium.impactOccurred()
        case .threshold: rigid.impactOccurred()
        }
        return true
    }

    /// Marks `controls` to feel like `kind` instead of what `kind(for:)` would pick.
    static func feel(_ kind: Kind, _ controls: [UIControl]) {
        for c in controls { marked.setObject(NSNumber(value: kind.rawValue), forKey: c) }
    }

    /// How a tap on `control` feels, or nil where UIKit plays its own or the keyboard is in charge.
    static func kind(for control: UIControl) -> Kind? {
        if let n = marked.object(forKey: control) { return Kind(rawValue: n.intValue) }
        switch control {
        case is UISwitch, is UISlider, is UIDatePicker, is UITextField, is UIRefreshControl: return nil
        case is UISegmentedControl, is UIStepper, is UIPageControl: return .select
        case let b as UIButton where b.configuration?.baseBackgroundColor != nil: return .confirm
        default: return .tap
        }
    }

    /// The control a touch on `view` goes to: the view itself or the nearest control around it.
    static func control(at view: UIView?) -> UIControl? {
        var v = view
        while let at = v {
            if let c = at as? UIControl { return c }
            v = at.superview
        }
        return nil
    }

    /// Whether `control` acted while `delivering` ran; nothing stays attached to it afterwards.
    static func fires(_ control: UIControl, during delivering: () -> Void) -> Bool {
        probe.fired = false
        control.addTarget(probe, action: #selector(Probe.fire), for: events)
        delivering()
        control.removeTarget(probe, action: #selector(Probe.fire), for: events)
        return probe.fired
    }

    private final class Probe: NSObject {
        var fired = false
        @objc func fire() { fired = true }
    }

    private static let probe = Probe()
    private static let marked = NSMapTable<UIControl, NSNumber>.weakToStrongObjects()
    private static var last: CFTimeInterval = 0
    private static let light = UIImpactFeedbackGenerator(style: .light)
    private static let medium = UIImpactFeedbackGenerator(style: .medium)
    private static let rigid = UIImpactFeedbackGenerator(style: .rigid)
    private static let selection = UISelectionFeedbackGenerator()
}

/// The app's window: a finger that lifts off a control which then acts plays that control's
/// haptic. It asks the control itself, so a quick tap in a scroll view, whose touch the scroll
/// view hands over only as the finger lifts, counts, and a scroll that ends over a button does not.
final class HapticWindow: UIWindow {
    override func sendEvent(_ event: UIEvent) {
        guard event.type == .touches,
              let touch = event.allTouches?.first(where: { $0.phase == .ended }),
              let control = Haptics.control(at: touch.view),
              let kind = Haptics.kind(for: control) else {
            super.sendEvent(event)
            return
        }
        if Haptics.fires(control, during: { super.sendEvent(event) }) { Haptics.play(kind) }
    }
}
