import UIKit

/// Recently closed tabs (docs/09 §11.1, Android `RecentTabsScreen`), newest first; a tap reopens
/// the tab and returns to the browser.
@MainActor
final class RecentTabsScreen: ListScreen {
    private weak var host: ScreenHost?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("recent_tabs"))
    }

    override func build() {
        guard let browser = host?.browser else { return }
        let closed = browser.store.recent
        guard !closed.isEmpty else { return note(L("tabs_you_close_show_up_here")) }
        for tab in closed {
            let domain = Browser.domain(of: tab.url)
            add(Item(title: tab.title.isEmpty ? domain : tab.title, subtitle: domain, site: tab.url, onTap: { [weak self] in
                guard let self, let browser = self.host?.browser else { return }
                browser.reopen(tab)
                self.navigationController?.popToRootViewController(animated: self.view.window != nil)
            }))
        }
    }
}
