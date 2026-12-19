import UIKit

/// Settings › Profiles: the sheet's list, each opening its name, colour and delete.
final class ProfilesScreen: ListScreen {
    private weak var host: BrowserViewController?

    init(host: BrowserViewController) {
        self.host = host
        super.init(title: L("profiles"))
    }

    override func build() {
        let profiles = Profiles.shared
        note(L("profiles_explained"))
        for profile in profiles.all {
            let tabs = profile.id == profiles.active.id ? host?.pageCount ?? 0 : profile.tabs
            add(Item(title: profile.label, subtitle: LP("tabs_count", tabs), image: profile.avatar(40)) { [weak self] in self?.edit(profile) })
        }
        if profiles.full {
            note(L("profile_limit", profiles.max))
        } else {
            add(Tile(icon: "plus", title: L("add_profile"), accent: true) { [weak self] in self?.edit(nil) })
        }
    }

    private func edit(_ profile: Profile?) {
        host?.edit(profile) { [weak self] in self?.reload() }
    }
}
