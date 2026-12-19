import Foundation

/// The open tabs and which one is active (docs/09 §2, ADR-08). Pure logic: web views are made
/// and released by `TabWebViews`; this class only says which tabs to freeze.
@MainActor
final class TabStore {
    struct ClosedTab {
        let tab: Tab
        let index: Int
        let wasActive: Bool
        /// The group that went with it (its last tab), back with Undo.
        var group: TabGroup?
    }

    /// Recently closed tabs kept in memory (docs/09 §11.1); the session keeps the core's 10.
    static let maxRecent = 25

    private(set) var tabs: [Tab] = []
    private(set) var active: Tab?
    /// Closed normal tabs, newest first.
    private(set) var recent: [RecentTab] = []
    /// Tab groups, in no particular order; their tabs say where they are.
    private(set) var groups: [TabGroup] = []
    var liveLimit: Int
    var onChange: (() -> Void)?

    init(liveLimit: Int) {
        self.liveLimit = liveLimit
    }

    /// Live web views allowed (docs/09 §2.3); `setting` > 0 is the user's own number.
    static func liveLimit(ramMb: Int, setting: Int) -> Int {
        if setting > 0 { return setting }
        return ramMb <= 3072 ? 3 : ramMb <= 6144 ? 5 : 8
    }

    func tabs(incognito: Bool) -> [Tab] {
        tabs.filter { $0.incognito == incognito }
    }

    func tab(id: String) -> Tab? {
        tabs.first { $0.id == id }
    }

    /// A child goes after its parent and the parent's other children, like Chrome; a tab opened
    /// in `group` goes after the group's last tab.
    @discardableResult
    func open(url: String, incognito: Bool, parent: Tab? = nil, activate: Bool = true, group: TabGroup? = nil) -> Tab {
        let tab = Tab(url: url, incognito: incognito)
        tab.lastActiveAt = 0
        if let group, let last = tabs.lastIndex(where: { $0.groupId == group.id }) {
            tab.groupId = group.id
            tab.parentId = parent?.id
            tabs.insert(tab, at: last + 1)
        } else if let parent, let at = tabs.firstIndex(where: { $0 === parent }) {
            tab.parentId = parent.id
            var index = at + 1
            while index < tabs.count, tabs[index].parentId == parent.id { index += 1 }
            tabs.insert(tab, at: index)
        } else {
            tabs.append(tab)
        }
        if activate {
            self.activate(tab)
        } else {
            tab.lastActiveAt = Tab.tick()
            onChange?()
        }
        return tab
    }

    func activate(_ tab: Tab) {
        tab.lastActiveAt = Tab.tick()
        active = tab
        onChange?()
    }

    /// Closing the active tab goes to its parent, else the tab used most recently in the same
    /// mode, else in the other mode; nil when no tab is left.
    @discardableResult
    func close(_ tab: Tab) -> ClosedTab {
        let index = tabs.firstIndex { $0 === tab } ?? tabs.count
        let wasActive = active === tab
        tabs.removeAll { $0 === tab }
        if !tab.incognito, !tab.url.isEmpty {
            recent.insert(RecentTab(id: tab.id, url: tab.url, title: tab.title,
                                    closedAt: Int64(Date().timeIntervalSince1970 * 1000), state: tab.interactionState), at: 0)
            if recent.count > Self.maxRecent { recent.removeLast(recent.count - Self.maxRecent) }
        }
        let lastOfGroup = group(id: tab.groupId).flatMap { g in tabs.contains { $0.groupId == g.id } ? nil : g }
        if let lastOfGroup { groups.removeAll { $0 === lastOfGroup } }
        if wasActive {
            let parent = tab.parentId.flatMap(self.tab(id:)).flatMap { $0.incognito == tab.incognito ? $0 : nil }
            let recent = { (incognito: Bool) in
                self.tabs(incognito: incognito).max { $0.lastActiveAt < $1.lastActiveAt }
            }
            active = parent ?? recent(tab.incognito) ?? recent(!tab.incognito)
            active?.lastActiveAt = Tab.tick()
        }
        onChange?()
        return ClosedTab(tab: tab, index: index, wasActive: wasActive, group: lastOfGroup)
    }

    func undo(_ closed: ClosedTab) {
        guard !tabs.contains(where: { $0 === closed.tab }) else { return }
        recent.removeAll { $0.id == closed.tab.id }
        if let group = closed.group, !groups.contains(where: { $0 === group }) { groups.append(group) }
        tabs.insert(closed.tab, at: min(closed.index, tabs.count))
        if closed.wasActive || active == nil {
            activate(closed.tab)
        } else {
            onChange?()
        }
    }

    /// Undo of several closes (`closeTabs`, `closeAll`): the tabs come back in their places.
    func undo(_ closed: [ClosedTab]) {
        for one in closed.reversed() { undo(one) }
    }

    /// Closes every tab of one mode; the result undoes in reverse order.
    @discardableResult
    func closeAll(incognito: Bool) -> [ClosedTab] {
        tabs(incognito: incognito).reversed().map(close)
    }

    /// Closes several tabs (Select tabs, Close group); `undo(_:)` of the result brings all back.
    @discardableResult
    func closeTabs(_ list: [Tab]) -> [ClosedTab] {
        list.filter { tab in tabs.contains { $0 === tab } }.map(close)
    }

    /// Takes a closed tab out of `recent` to open it again.
    func takeRecent(id: String) -> RecentTab? {
        guard let at = recent.firstIndex(where: { $0.id == id }) else { return nil }
        return recent.remove(at: at)
    }

    // MARK: Groups (docs/09 §11.1)

    func group(id: String?) -> TabGroup? {
        guard let id else { return nil }
        return groups.first { $0.id == id }
    }

    func tabs(inGroup group: TabGroup) -> [Tab] {
        tabs.filter { $0.groupId == group.id }
    }

    /// A group of one, for `tab`: the first colour no other group uses.
    @discardableResult
    func newGroup(for tab: Tab) -> TabGroup {
        let used = Set(groups.map(\.color))
        let color = (0..<TabGroup.colors.count).first { !used.contains($0) } ?? groups.count % TabGroup.colors.count
        let group = TabGroup(color: color)
        groups.append(group)
        add([tab], to: group)
        return group
    }

    /// `list` joins `group`, after its last tab (a new group's first tab stays where it is);
    /// groups left empty go.
    func add(_ list: [Tab], to group: TabGroup) {
        let before = Set(list.compactMap(\.groupId))
        for tab in list {
            guard let from = tabs.firstIndex(where: { $0 === tab }) else { continue }
            tab.groupId = nil
            if let last = tabs.lastIndex(where: { $0.groupId == group.id }) {
                tabs.remove(at: from)
                tabs.insert(tab, at: last < from ? last + 1 : last)
            }
            tab.groupId = group.id
        }
        dropEmptyGroups(before)
        onChange?()
    }

    /// A new name or colour for `group`; nil keeps the current one.
    func update(_ group: TabGroup, title: String? = nil, color: Int? = nil) {
        if let title { group.title = title.trimmingCharacters(in: .whitespacesAndNewlines) }
        if let color { group.color = color }
        onChange?()
    }

    func removeFromGroup(_ tab: Tab) {
        let id = tab.groupId
        tab.groupId = nil
        dropEmptyGroups(Set([id].compactMap { $0 }))
        onChange?()
    }

    /// The tabs stay open, out of any group.
    func ungroup(_ group: TabGroup) {
        for tab in tabs(inGroup: group) { tab.groupId = nil }
        groups.removeAll { $0 === group }
        onChange?()
    }

    /// Closes the group's tabs; they go to `recent`.
    @discardableResult
    func closeGroup(_ group: TabGroup) -> [ClosedTab] {
        closeTabs(tabs(inGroup: group))
    }

    private func dropEmptyGroups(_ ids: Set<String>) {
        groups.removeAll { g in ids.contains(g.id) && !tabs.contains { $0.groupId == g.id } }
    }

    /// Live background tabs to freeze, oldest first, so at most `liveLimit` stay live.
    func freezeVictims() -> [Tab] {
        let live = tabs.filter(\.isLive)
        guard live.count > liveLimit else { return [] }
        return live.filter { $0 !== active }
            .sorted { $0.lastActiveAt < $1.lastActiveAt }
            .prefix(live.count - liveLimit)
            .map { $0 }
    }

    // MARK: Session (docs/09 §2.6)

    /// `TabSession` JSON: the normal tabs with their groups, then the recently closed ones (the
    /// core keeps its newest 10); incognito is never stored. The core drops a tab without a page,
    /// so from a new tab page or an incognito tab the page used last counts as the active one.
    func snapshot() -> [String: Any] {
        let normal = tabs(incognito: false)
        let last = normal.filter { !$0.url.isEmpty }.max { $0.lastActiveAt < $1.lastActiveAt }
        let current = normal.first { $0 === active && !$0.url.isEmpty } ?? last
        var rows: [[String: Any]] = normal.enumerated().map { position, tab in
            [
                "tab_id": tab.id,
                "position": position,
                "url": tab.url,
                "title": tab.title,
                "scroll_y": 0,
                "is_active": tab === current,
                "group_id": tab.groupId.map { $0 as Any } ?? NSNull(),
            ]
        }
        let open = Set(normal.map(\.id))
        rows += recent.filter { !open.contains($0.id) }.enumerated().map { position, closed in
            [
                "tab_id": closed.id,
                "position": position,
                "url": closed.url,
                "title": closed.title,
                "scroll_y": 0,
                "is_active": false,
                "closed_at": closed.closedAt,
            ]
        }
        let used = Set(normal.compactMap(\.groupId))
        let groupRows: [[String: Any]] = groups.filter { used.contains($0.id) }.map {
            ["group_id": $0.id, "title": $0.title, "color": $0.color, "collapsed": $0.collapsed]
        }
        return ["tabs": rows, "groups": groupRows]
    }

    /// Nothing open, nothing recently closed: another profile comes in.
    func reset() {
        (tabs, recent, groups, active) = ([], [], [], nil)
    }

    /// Adds the stored tabs, none of them live; the stored active tab becomes active.
    func restore(_ session: [String: Any]) {
        let all = (session["tabs"] as? [[String: Any]]) ?? []
        let isClosed = { (row: [String: Any]) in row["closed_at"] != nil && !(row["closed_at"] is NSNull) }
        let rows = all.filter { !isClosed($0) }
            .sorted { ($0["position"] as? Int ?? 0) < ($1["position"] as? Int ?? 0) }
        for row in (session["groups"] as? [[String: Any]]) ?? [] {
            guard let id = row["group_id"] as? String, group(id: id) == nil else { continue }
            groups.append(TabGroup(id: id, title: row["title"] as? String ?? "",
                                   color: min(max(row["color"] as? Int ?? 0, 0), TabGroup.colors.count - 1),
                                   collapsed: row["collapsed"] as? Bool ?? false))
        }
        var activeTab: Tab?
        for row in rows {
            guard let id = row["tab_id"] as? String, tab(id: id) == nil else { continue }
            let tab = Tab(id: id, url: row["url"] as? String ?? "", title: row["title"] as? String ?? "", incognito: false)
            tab.lastActiveAt = 0
            tab.groupId = (row["group_id"] as? String).flatMap { group(id: $0)?.id }
            tabs.append(tab)
            if row["is_active"] as? Bool == true { activeTab = tab }
        }
        dropEmptyGroups(Set(groups.map(\.id)))
        let known = Set(recent.map(\.id))
        for row in all where isClosed(row) {
            guard let id = row["tab_id"] as? String, !known.contains(id), let url = row["url"] as? String else { continue }
            recent.append(RecentTab(id: id, url: url, title: row["title"] as? String ?? "",
                                    closedAt: (row["closed_at"] as? NSNumber)?.int64Value ?? 0, state: nil))
        }
        recent.sort { $0.closedAt > $1.closedAt }
        if recent.count > Self.maxRecent { recent.removeLast(recent.count - Self.maxRecent) }
        if let target = activeTab ?? tabs.last, active == nil {
            activate(target)
        } else {
            onChange?()
        }
    }
}
