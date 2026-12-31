import UIKit

/// Settings › Ad blocking (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §3.2, Android
/// `AdblockSettingsScreen`): this week's count, the engine's state with Update lists now, the
/// switches, the blocking level and the filter lists.
@MainActor
final class AdblockScreen: ListScreen {
    private weak var host: ScreenHost?
    private let header = UIStackView()
    private let weekLabel = UILabel()
    private let weekCount = UILabel()
    private let held = UILabel()
    private let statusTitle = UILabel()
    private let statusDetail = UILabel()
    private let updateButton = UIButton(type: .system)
    private let spinner = UIActivityIndicatorView(style: .medium)
    private let level = UISegmentedControl(items: [L("standard"), L("maximum")])
    private let levelBox = UIView()
    private var observer: NSObjectProtocol?

    init(host: ScreenHost) {
        self.host = host
        super.init(title: L("ad_blocking"))
        buildHeader()
        buildLevel()
    }

    override func viewDidLoad() {
        super.viewDidLoad()
        observer = NotificationCenter.default.addObserver(forName: .ctAdblockChanged, object: nil, queue: .main) { [weak self] _ in
            MainActor.assumeIsolated { self?.status() }
        }
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        if isViewLoaded { reload() }
    }

    override func viewDidDisappear(_ animated: Bool) {
        super.viewDidDisappear(animated)
        if isMovingFromParent, let observer { NotificationCenter.default.removeObserver(observer) }
    }

    override func build() {
        let s = AppSettings.all
        let adblock = s["adblock"] as? Bool ?? true
        status()
        week()
        add(header)
        add(Tile(icon: "shield", title: L("block_ads_and_trackers"), accent: true, isOn: adblock, onSwitch: { [weak self] on in
            AppSettings.set("adblock", on)
            self?.reload()
        }))
        add(Tile(icon: "eye.slash", title: L("hide_empty_ad_spaces"), subtitle: L("applies_from_the_next_page_you"),
                 isOn: s["cosmetic"] as? Bool ?? true, enabled: adblock, onSwitch: { AppSettings.set("cosmetic", $0) }))
        section(L("blocking_level"))
        let preset = s["filter_preset"] as? String ?? "standar"
        level.selectedSegmentIndex = preset == "standar" ? 0 : preset == "maksimal" ? 1 : UISegmentedControl.noSegment
        level.isEnabled = adblock
        add(levelBox)
        note(preset == "maksimal" ? L("also_hides_social_widgets_pop_ups")
             : preset == "standar" ? L("ads_trackers_cookie_notices_and_app") : L("you_changed_single_lists_so_neither"))
        add(Tile(icon: "checklist", title: L("filter_lists"), subtitle: listsSummary()) { [weak self] in
            self?.host?.show(.filterLists)
        })
        add(Tile(icon: "pencil", title: L("my_filters"), subtitle: L("my_filters_about")) { [weak self] in
            self?.host?.show(.myFilters)
        })
        add(Tile(icon: "curlybraces", title: L("my_scripts"), subtitle: L("my_scripts_about")) { [weak self] in
            self?.host?.show(.myScripts)
        })
    }

    /// Standard or Maximum: the core switches the lists, then WebKit gets new ones.
    func pickLevel(_ id: String) async {
        guard let host else { return }
        await host.adblock.setPreset(id)
        reload()
    }

    // MARK: Parts

    private func buildHeader() {
        weekLabel.font = Theme.font(.body)
        weekLabel.textColor = Theme.color(.inkMuted)
        weekLabel.numberOfLines = 0
        weekCount.font = Theme.font(.title, size: 44)
        weekCount.textColor = Theme.color(.accent)
        weekCount.setContentHuggingPriority(.required, for: .horizontal)
        weekCount.setContentCompressionResistancePriority(.required, for: .horizontal)
        let top = UIStackView(arrangedSubviews: [weekLabel, weekCount])
        top.alignment = .lastBaseline
        top.spacing = 12
        held.font = Theme.font(.caption)
        held.textColor = Theme.color(.inkMuted)
        held.numberOfLines = 0
        held.isHidden = true
        let line = UIView()
        line.backgroundColor = Theme.color(.line)
        line.heightAnchor.constraint(equalToConstant: 1).isActive = true
        statusTitle.font = Theme.font(.label, size: 16)
        statusTitle.textColor = Theme.color(.ink)
        statusTitle.numberOfLines = 0
        statusDetail.font = Theme.font(.caption)
        statusDetail.textColor = Theme.color(.inkMuted)
        statusDetail.numberOfLines = 0
        let texts = UIStackView(arrangedSubviews: [statusTitle, statusDetail])
        texts.axis = .vertical
        texts.spacing = 2
        updateButton.setImage(UIImage(systemName: "arrow.clockwise"), for: .normal)
        updateButton.tintColor = Theme.color(.accent)
        updateButton.accessibilityLabel = L("update_lists_now")
        updateButton.widthAnchor.constraint(equalToConstant: 44).isActive = true
        updateButton.addAction(UIAction { [weak self] _ in
            guard let host = self?.host else { return }
            Task { await host.adblock.update(force: true) }
        }, for: .touchUpInside)
        spinner.color = Theme.color(.accent)
        spinner.widthAnchor.constraint(equalToConstant: 44).isActive = true
        let bottom = UIStackView(arrangedSubviews: [texts, updateButton, spinner])
        bottom.alignment = .center
        bottom.spacing = 8
        header.axis = .vertical
        header.spacing = 14
        header.addArrangedSubview(top)
        header.addArrangedSubview(held)
        header.setCustomSpacing(4, after: top)
        header.addArrangedSubview(line)
        header.addArrangedSubview(bottom)
        header.isLayoutMarginsRelativeArrangement = true
        header.directionalLayoutMargins = NSDirectionalEdgeInsets(top: 8, leading: 16, bottom: 12, trailing: 8)
    }

    private func buildLevel() {
        level.selectedSegmentTintColor = Theme.color(.editField)
        level.backgroundColor = Theme.color(.field)
        level.setTitleTextAttributes([.font: Theme.font(.label, size: 15), .foregroundColor: Theme.color(.inkMuted)], for: .normal)
        level.setTitleTextAttributes([.font: Theme.font(.label, size: 15), .foregroundColor: Theme.color(.ink)], for: .selected)
        level.accessibilityLabel = L("blocking_level")
        level.addAction(UIAction { [weak self] _ in
            guard let self else { return }
            let id = self.level.selectedSegmentIndex == 1 ? "maksimal" : "standar"
            Task { await self.pickLevel(id) }
        }, for: .valueChanged)
        let box = levelBox
        box.accessibilityElements = [level]
        level.translatesAutoresizingMaskIntoConstraints = false
        box.addSubview(level)
        NSLayoutConstraint.activate([
            level.topAnchor.constraint(equalTo: box.topAnchor, constant: 8),
            level.bottomAnchor.constraint(equalTo: box.bottomAnchor),
            level.leadingAnchor.constraint(equalTo: box.leadingAnchor, constant: 16),
            level.trailingAnchor.constraint(equalTo: box.trailingAnchor, constant: -16),
            level.heightAnchor.constraint(equalToConstant: 44),
        ])
    }

    private func status() {
        guard let a = host?.adblock else { return }
        statusTitle.text = a.title
        statusDetail.text = a.detail
        updateButton.isHidden = a.updating
        spinner.isHidden = !a.updating
        if a.updating { spinner.startAnimating() } else { spinner.stopAnimating() }
    }

    /// Requests blocked in the last 7 days, and what the data saver held (`adblock.statsSummary`).
    private func week() {
        let days = (try? CtCore.call("adblock.statsSummary", ["days": 7]) as? [[String: Any]]) ?? []
        let n = days.reduce(0) { $0 + ($1["requests_blocked"] as? Int ?? 0) }
        let waiting = days.reduce(0) { $0 + ($1["held"] as? Int ?? 0) }
        held.text = L("images_and_videos_held_this_week", Format.digits(waiting))
        held.isHidden = waiting == 0
        weekLabel.text = n == 0 ? L("nothing_blocked_yet_this_week") : L("ads_and_trackers_blocked_this_week")
        weekCount.text = Format.digits(n)
        weekCount.isHidden = n == 0
        header.accessibilityLabel = n == 0 ? weekLabel.text : "\(weekLabel.text ?? ""): \(Format.digits(n))"
    }

    private func listsSummary() -> String {
        let lists = (try? CtCore.call("filters.listFilters") as? [[String: Any]]) ?? []
        let on = lists.filter { $0["enabled"] as? Bool == true }
        let failed = on.filter { $0["last_error"] is String }.count
        return failed > 0 ? L("x_on_x_did_not_update", "\(on.count)", "\(failed)") : L("x_on_from_ublock_origin_easylist", "\(on.count)")
    }
}
