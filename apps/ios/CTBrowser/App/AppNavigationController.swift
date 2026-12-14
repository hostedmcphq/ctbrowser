import UIKit

/// The window's root: the browser at the bottom with its bar hidden, data screens pushed on top
/// (docs/decisions/2026-12-05-minggu25-26-ios-layar-data.md §2). Back is the system edge swipe.
final class AppNavigationController: UINavigationController, UINavigationControllerDelegate {
    override init(rootViewController: UIViewController) {
        super.init(rootViewController: rootViewController)
        delegate = self
        let bar = UINavigationBarAppearance()
        bar.configureWithOpaqueBackground()
        bar.backgroundColor = Theme.color(.paper)
        bar.shadowColor = .clear
        bar.titleTextAttributes = [.font: Theme.font(.label, size: 17), .foregroundColor: Theme.color(.ink)]
        bar.largeTitleTextAttributes = [.font: Theme.font(.title, size: 32), .foregroundColor: Theme.color(.ink)]
        navigationBar.standardAppearance = bar
        navigationBar.scrollEdgeAppearance = bar
        navigationBar.compactAppearance = bar
        navigationBar.prefersLargeTitles = true
        navigationBar.tintColor = Theme.color(.ink)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) is not used") }

    override var childForStatusBarStyle: UIViewController? { topViewController }

    func navigationController(_ nav: UINavigationController, willShow vc: UIViewController, animated: Bool) {
        nav.setNavigationBarHidden(vc === nav.viewControllers.first, animated: animated)
    }
}
