import AVFoundation
import UIKit

@main
final class AppDelegate: UIResponder, UIApplicationDelegate {
    func application(
        _ application: UIApplication,
        didFinishLaunchingWithOptions launchOptions: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        // A page's sound plays with the Ring/Silent switch on silent. Not in the background:
        // App Review rejected the audio background mode (2.5.4, §3.14).
        try? AVAudioSession.sharedInstance().setCategory(.playback)
        // Fresh filter lists while the app is closed: the next run is asked for on leaving the screen.
        if !Core.isTesting {
            FilterRefresh.register()
            NotificationCenter.default.addObserver(forName: UIApplication.didEnterBackgroundNotification, object: nil, queue: .main) { _ in
                FilterRefresh.schedule()
            }
        }
        return true
    }

    func application(
        _ application: UIApplication,
        configurationForConnecting connectingSceneSession: UISceneSession,
        options: UIScene.ConnectionOptions
    ) -> UISceneConfiguration {
        UISceneConfiguration(name: "Default", sessionRole: connectingSceneSession.role)
    }
}
