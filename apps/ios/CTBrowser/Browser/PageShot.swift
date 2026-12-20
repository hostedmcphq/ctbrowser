import os
import UIKit
import WebKit

/// Menu › Full-page screenshot (docs/superpowers/specs/2026-12-20-full-page-screenshot-design.md).
/// WebKit takes pictures of what is in view only, and its PDF of a whole page fills in everything that
/// has a mask. So the page is scrolled a screenful at a time, under a still picture of itself, and
/// each screenful goes to its place in one bitmap (Android `PageShot`).
@MainActor
final class PageShot {
    struct Picture {
        let image: CGImage
        /// The end of the page is not in it.
        let cut: Bool
    }

    private struct Ended: Error {}

    @MainActor
    private final class Shot {
        let tab: Tab
        let web: WKWebView
        let size: CGSize
        let place: CGPoint
        let zoom: CGFloat
        let cover = UIImageView()
        let done: (Picture) -> Void
        let failed: () -> Void
        /// Tenths of a second left to wait for images, for all screenfuls together.
        var waits = 50
        /// Done, failed or cancelled: only the page is still to be put back.
        var over = false

        init(tab: Tab, web: WKWebView, done: @escaping (Picture) -> Void, failed: @escaping () -> Void) {
            self.tab = tab
            self.web = web
            size = web.bounds.size
            place = web.scrollView.contentOffset
            zoom = web.scrollView.zoomScale
            self.done = done
            self.failed = failed
        }
    }

    static let longest: TimeInterval = 40
    /// JPEG ends at 65,535.
    private static let maxSide = 65_000
    /// Points two screenfuls share, so that a scaled picture has no seam between them.
    private static let overlap: CGFloat = 2

    private let browser: Browser
    private var shot: Shot?
    /// The core's scripts, `capture.js` and `capture_still.js`, once they were asked for.
    private var ready = ""
    private var still = ""
    /// The most pixels of a picture; less when the memory at hand does not hold them.
    var maxPixels = 40_000_000.0

    init(browser: Browser) {
        self.browser = browser
    }

    /// From the first scroll until the page is back where it was.
    var running: Bool { shot != nil }

    /// One of the two at the end, none after `cancel`.
    func start(_ tab: Tab, done: @escaping (Picture) -> Void, failed: @escaping () -> Void) {
        guard !running, let web = tab.web, web.bounds.width > 0, web.bounds.height > 0 else { return }
        let s = Shot(tab: tab, web: web, done: done, failed: failed)
        shot = s
        Task {
            do {
                let picture = try await take(s)
                restore(s)
                done(picture)
            } catch {
                fail(s)
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.longest) { [weak self] in self?.fail(s) }
    }

    /// Stops without a word; true when there was something to stop.
    @discardableResult
    func cancel() -> Bool {
        guard let s = shot, !s.over else { return false }
        restore(s)
        return true
    }

    /// The page left the screen: no picture.
    func interrupt() {
        if let shot { fail(shot) }
    }

    /// The active tab or its page changed.
    func pageChanged() {
        if let shot, !here(shot) { fail(shot) }
    }

    private func fail(_ s: Shot) {
        guard !s.over else { return }
        restore(s)
        s.failed()
    }

    private func here(_ s: Shot) -> Bool {
        s.tab.web === s.web && browser.active === s.tab && !s.web.isLoading && s.tab.error == nil && s.tab.blockedPage == nil
            && s.web.bounds.size == s.size
    }

    /// After every wait: the picture may have ended, the page may be gone.
    private func check(_ s: Shot) throws {
        if s.over || !here(s) { throw Ended() }
    }

    private func pause(_ s: Shot, _ ms: Int) async throws {
        try await Task.sleep(for: .milliseconds(ms))
        try check(s)
    }

    // MARK: The picture

    private func take(_ s: Shot) async throws -> Picture {
        let web = s.web
        s.cover.image = try await web.takeSnapshot(configuration: nil)
        try check(s)
        cover(s)
        guard let scripts = try CtCore.call("capture.scripts") as? [String: Any],
              let ready = scripts["ready"] as? String, let still = scripts["still"] as? String else { throw Ended() }
        self.ready = ready
        self.still = still
        // The whole width, where the page is zoomed in.
        web.scrollView.setZoomScale(web.scrollView.minimumZoomScale, animated: false)
        // The core's first script scrolls the page through once, so that what loads on scrolling is there.
        while try await ask(s, "\(ready)(5000, false)").isEmpty { try await pause(s, 100) }
        while true {
            if let picture = try await pass(s) { return picture }
        }
    }

    /// What `script` answers in the page, in the page's own world: it follows what the page asks the network for.
    private func ask(_ s: Shot, _ script: String) async throws -> String {
        let answer = try await s.web.callAsyncJavaScript("return \(script)", contentWorld: .page) as? String
        try check(s)
        guard let answer else { throw Ended() }
        return answer
    }

    /// The page from its top to its end; nil when it is to be begun again.
    private func pass(_ s: Shot) async throws -> Picture? {
        let scroll = s.web.scrollView
        let inset = scroll.adjustedContentInset
        let view = s.web.bounds.inset(by: inset)
        // Its size may be another one further down.
        scroll.setContentOffset(CGPoint(x: -inset.left, y: -inset.top), animated: false)
        try await pause(s, 80)
        let length = max(scroll.contentSize.height, view.height)
        // A third of what is free, at 4 bytes a pixel; the simulator has no limit and says 0.
        let free = Double(os_proc_available_memory())
        guard let plan = try CtCore.call("capture.plan", [
            "width": view.width, "height": length, "density": s.web.traitCollection.displayScale,
            "max_pixels": free > 0 ? min(maxPixels, free / 12) : maxPixels, "max_side": Self.maxSide,
        ]) as? [String: Any],
            let scale = (plan["scale"] as? NSNumber).map({ CGFloat($0.doubleValue) }),
            let width = (plan["width"] as? NSNumber)?.intValue, let height = (plan["height"] as? NSNumber)?.intValue,
            let cut = plan["cut"] as? Bool, let space = CGColorSpace(name: CGColorSpace.sRGB),
            let bitmap = CGContext(data: nil, width: width, height: height, bitsPerComponent: 8, bytesPerRow: 0, space: space,
                                   bitmapInfo: CGImageAlphaInfo.noneSkipLast.rawValue)
        else { throw Ended() }
        bitmap.interpolationQuality = .high
        let picture = WKSnapshotConfiguration()
        picture.rect = view
        var end = cut ? CGFloat(height) / scale : length
        var from: CGFloat = 0
        while true {
            // The page may be shorter by now.
            let now = { max(scroll.contentSize.height, view.height) }
            if !cut { end = min(end, now()) }
            let last = from + view.height >= end
            // The last screenful ends where the page does.
            let y = last && !cut ? end - view.height : from
            scroll.setContentOffset(CGPoint(x: -inset.left, y: y - inset.top), animated: false)
            // After what the page itself does about the scroll: a bar that now stands still, the next rows of a list.
            try await pause(s, 80)
            var answer = "wait"
            while true {
                answer = try await ask(s, "\(still)(\(from == 0), \(last && !cut), false)")
                if answer == "soon" {
                    try await pause(s, 20)
                    continue
                }
                guard answer == "wait", s.waits > 0 else { break }
                s.waits -= 1
                try await pause(s, 100)
            }
            if answer.isEmpty { throw Ended() } // another page
            if answer == "moved" || answer == "longer" { return nil }
            // Scrolled past the end: this is the last screenful, and further up.
            if !cut, scroll.contentOffset.y + inset.top + view.height > now() + 1 { continue }
            let image = try await s.web.takeSnapshot(configuration: picture)
            try check(s)
            guard let part = image.cgImage else { throw Ended() }
            let top = (scroll.contentOffset.y + inset.top) * scale
            let size = CGSize(width: view.width * scale, height: view.height * scale)
            bitmap.draw(part, in: CGRect(origin: CGPoint(x: 0, y: CGFloat(height) - top - size.height), size: size))
            if last { break }
            from += view.height - Self.overlap
        }
        // The page got shorter while it was taken: nothing is below its end.
        let whole = cut ? height : min(height, max(1, Int(min(end, max(scroll.contentSize.height, view.height)) * scale)))
        guard let image = bitmap.makeImage(),
              let shown = whole == height ? image : image.cropping(to: CGRect(x: 0, y: 0, width: width, height: whole))
        else { throw Ended() }
        return Picture(image: shown, cut: cut)
    }

    // MARK: The page meanwhile

    private func cover(_ s: Shot) {
        guard let content = s.web.superview else { return }
        s.cover.frame = s.web.frame
        content.insertSubview(s.cover, aboveSubview: s.web)
        flash(s.cover)
        content.isUserInteractionEnabled = false
        s.web.scrollView.showsVerticalScrollIndicator = false
        s.web.scrollView.showsHorizontalScrollIndicator = false
    }

    /// The white of a shutter over the still picture (DESIGN.md §6).
    private func flash(_ cover: UIView) {
        guard !UIAccessibility.isReduceMotionEnabled else { return }
        let white = UIView(frame: cover.bounds)
        white.backgroundColor = .white
        white.alpha = 0.85
        cover.addSubview(white)
        UIView.animate(withDuration: 0.35, delay: 0, options: .curveEaseOut, animations: { white.alpha = 0 }) { _ in
            white.removeFromSuperview()
        }
    }

    /// The page as it was: styles, zoom, place; its still picture goes once it is drawn again.
    private func restore(_ s: Shot) {
        s.over = true
        let uncover = { [weak self] in
            guard let self, self.shot === s else { return }
            self.shot = nil
            s.cover.superview?.isUserInteractionEnabled = true
            s.cover.removeFromSuperview()
            s.web.scrollView.showsVerticalScrollIndicator = true
            s.web.scrollView.showsHorizontalScrollIndicator = true
        }
        guard s.tab.web === s.web, !ready.isEmpty else { return uncover() }
        let back = "const here = Symbol.for('ct.capture') in window; \(still)(false, false, true); \(ready)(0, true); return here"
        Task {
            let same = (try? await s.web.callAsyncJavaScript(back, contentWorld: .page)) as? Bool ?? false
            // One after the other: a scroll of the view on top of the page's own adds the two up.
            try? await Task.sleep(for: .milliseconds(80))
            if same, s.tab.web === s.web {
                s.web.scrollView.setZoomScale(s.zoom, animated: false)
                s.web.scrollView.setContentOffset(s.place, animated: false)
                try? await Task.sleep(for: .milliseconds(80))
            }
            uncover()
        }
        // A page that no longer answers does not keep its cover.
        DispatchQueue.main.asyncAfter(deadline: .now() + 1.5, execute: uncover)
    }
}
