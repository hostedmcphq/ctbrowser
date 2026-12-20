import CoreText
import SwiftUI
import UIKit
import WidgetKit

/// The search widget (docs/decisions/2026-12-05-minggu25-26-ios-tab-sistem.md §3.11, Android
/// `SearchWidget`): a field that opens the browser ready to type, and on the medium size the mic,
/// QR and incognito. Each part is a `ctbrowser://` link (§3.10); the app falls back to the keyboard
/// where the phone has no mic or camera.
@main
struct CTBrowserWidgets: WidgetBundle {
    var body: some Widget { SearchWidget() }
}

struct SearchWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: "com.ctbrowser.search", provider: Provider()) { _ in
            SearchWidgetView()
        }
        .configurationDisplayName(W("search_widget"))
        .description(W("search_widget_description"))
        .supportedFamilies([.systemSmall, .systemMedium, .accessoryCircular, .accessoryRectangular])
    }
}

/// Nothing changes over time: one entry, never reloaded.
struct Provider: TimelineProvider {
    func placeholder(in context: Context) -> Entry { Entry(date: .now) }
    func getSnapshot(in context: Context, completion: @escaping (Entry) -> Void) { completion(Entry(date: .now)) }
    func getTimeline(in context: Context, completion: @escaping (Timeline<Entry>) -> Void) {
        completion(Timeline(entries: [Entry(date: .now)], policy: .never))
    }
}

struct Entry: TimelineEntry {
    let date: Date
}

/// Text from the widget's own catalog, made from Android's strings (tool/make_ios_strings.py).
func W(_ key: String) -> String { NSLocalizedString(key, comment: "") }

private enum Links {
    static let search = URL(string: "ctbrowser://search")!
    static let voice = URL(string: "ctbrowser://voice")!
    static let qr = URL(string: "ctbrowser://qr")!
    static let incognito = URL(string: "ctbrowser://incognito")!
}

/// DESIGN.md colors as in the app's `Theme`: paper, field, ink, ink muted, accent.
private struct Palette {
    let paper, field, ink, muted, accent: Color

    init(_ scheme: ColorScheme) {
        func c(_ hex: UInt32) -> Color {
            Color(red: Double(hex >> 16 & 0xFF) / 255, green: Double(hex >> 8 & 0xFF) / 255, blue: Double(hex & 0xFF) / 255)
        }
        let dark = scheme == .dark
        paper = c(dark ? 0x0E141D : 0xF4F5F7)
        field = c(dark ? 0x1A212C : 0xE6E9EE)
        ink = c(dark ? 0xE7EAEF : 0x0F1A2B)
        muted = c(dark ? 0x9AA3B0 : 0x5B6472)
        accent = c(dark ? 0xF5B301 : 0x0F1A2B)
    }
}

/// Atkinson Hyperlegible Next, the app's face (DESIGN.md §4), made from the file as the app does. The file has
/// only the letters of the widget's words (tool/make_widget_font.py).
// Read-only after the first use, as in the app's Theme.
nonisolated(unsafe) private let atkinson: CGFont? = {
    guard let url = Bundle.main.url(forResource: "atkinson_widget", withExtension: "ttf"),
          let provider = CGDataProvider(url: url as CFURL) else { return nil }
    return CGFont(provider)
}()

private func atkinsonFont(_ size: CGFloat) -> Font {
    guard let atkinson else { return .system(size: size) }
    return Font(CTFontCreateWithGraphicsFont(atkinson, size, nil, nil))
}

/// The app icon at 120 px (tool/make_icons.py --ios), small enough for a widget.
private let mark = UIImage(named: "Mark")

struct SearchWidgetView: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.colorScheme) private var scheme

    var body: some View {
        let p = Palette(scheme)
        switch family {
        case .accessoryCircular:
            ZStack {
                AccessoryWidgetBackground()
                Image(systemName: "magnifyingglass").font(.system(size: 22, weight: .semibold))
            }
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(W("search"))
            .widgetURL(Links.search)
            .containerBackground(for: .widget) { Color.clear }
        case .accessoryRectangular:
            // The lock screen gives the widget one tap: all of it opens Search.
            HStack(spacing: 8) {
                Image(systemName: "magnifyingglass")
                Text(W("search")).font(atkinsonFont(15)).lineLimit(1)
                Spacer(minLength: 4)
                Image(systemName: "mic")
            }
            .padding(.horizontal, 12)
            .frame(maxWidth: .infinity, maxHeight: .infinity)
            .background(AccessoryWidgetBackground().clipShape(Capsule()))
            .accessibilityElement(children: .ignore)
            .accessibilityLabel(W("search"))
            .widgetURL(Links.search)
            .containerBackground(for: .widget) { Color.clear }
        case .systemMedium:
            VStack(spacing: 12) {
                field(W("search_or_type_a_web_address"), icon: true, p)
                HStack(spacing: 12) {
                    button("mic", W("search_by_voice"), Links.voice, p)
                    button("qrcode.viewfinder", W("scan_qr_code"), Links.qr, p)
                    button("theatermasks", W("new_incognito_tab"), Links.incognito, p)
                }
            }
            .containerBackground(for: .widget) { p.paper }
        default:
            VStack(alignment: .leading, spacing: 0) {
                icon(40)
                Spacer(minLength: 8)
                field(W("search"), icon: false, p)
            }
            .widgetURL(Links.search)
            .containerBackground(for: .widget) { p.paper }
        }
    }

    @ViewBuilder
    private func icon(_ size: CGFloat) -> some View {
        if let mark {
            Image(uiImage: mark)
                .resizable()
                .frame(width: size, height: size)
                .clipShape(RoundedRectangle(cornerRadius: size * 0.225, style: .continuous))
                .accessibilityHidden(true)
        }
    }

    /// The field: icon or magnifier, then the hint, on the field color with an accent edge.
    private func field(_ hint: String, icon showsIcon: Bool, _ p: Palette) -> some View {
        Link(destination: Links.search) {
            HStack(spacing: 10) {
                if showsIcon {
                    icon(28)
                } else {
                    Image(systemName: "magnifyingglass").foregroundStyle(p.muted).accessibilityHidden(true)
                }
                Text(hint).font(atkinsonFont(16)).foregroundStyle(p.muted).lineLimit(1)
                Spacer(minLength: 0)
            }
            .padding(.horizontal, showsIcon ? 8 : 14)
            .frame(maxWidth: .infinity, minHeight: 48)
            .background(Capsule().fill(p.field))
            .overlay(Capsule().strokeBorder(p.accent, lineWidth: 1.5))
        }
    }

    private func button(_ symbol: String, _ label: String, _ url: URL, _ p: Palette) -> some View {
        Link(destination: url) {
            Image(systemName: symbol)
                .font(.system(size: 20, weight: .medium))
                .foregroundStyle(p.ink)
                .frame(maxWidth: .infinity, minHeight: 44)
                .background(RoundedRectangle(cornerRadius: 14, style: .continuous).fill(p.field))
        }
        .accessibilityLabel(label)
    }
}
