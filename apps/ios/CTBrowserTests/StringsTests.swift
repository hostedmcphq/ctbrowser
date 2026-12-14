import XCTest
@testable import CTBrowser

/// Text comes from Android's strings.xml through Localizable.xcstrings (tool/make_ios_strings.py).
final class StringsTests: XCTestCase {
    /// The 13 languages of the store listing (tool/locales.json, docs/06 §11).
    private let languages = ["en", "id", "es-419", "pt-BR", "de", "fr", "ru", "tr", "ja", "ko", "hi", "vi", "ar"]

    private func bundle(_ language: String) throws -> Bundle {
        let path = try XCTUnwrap(Bundle.main.path(forResource: language, ofType: "lproj"), language)
        return try XCTUnwrap(Bundle(path: path))
    }

    func testEnglishAndIndonesian() throws {
        XCTAssertEqual(L("ad_blocking"), "Ad blocking")
        XCTAssertEqual(try bundle("id").localizedString(forKey: "ad_blocking", value: nil, table: nil), "Blokir iklan")
    }

    func testFormatsAndPlurals() {
        XCTAssertEqual(L("x_rules_updated_x", "1,000", "today"), "1,000 rules, updated today")
        XCTAssertEqual(LP("tabs_count", 1), "1 tab")
        XCTAssertEqual(LP("tabs_count", 3), "3 tabs")
        XCTAssertEqual(LP("ads_blocked_this_week", 2, "2"), "2 ads and trackers blocked this week")
    }

    func testAppOffersTheListingLanguages() {
        XCTAssertEqual(Set(Bundle.main.localizations).intersection(languages), Set(languages))
    }

    /// Each language translates the app's own text, the iOS-only text and the permission prompts.
    func testEveryLanguageIsTranslated() throws {
        for language in languages where language != "en" {
            let b = try bundle(language)
            for key in ["ad_blocking", "scan_qr_code"] {
                let text = b.localizedString(forKey: key, value: "?", table: nil)
                XCTAssertNotEqual(text, "?", "\(language) \(key)")
                XCTAssertNotEqual(text, L(key), "\(language) \(key)")
            }
            let prompt = b.localizedString(forKey: "NSCameraUsageDescription", value: "?", table: "InfoPlist")
            XCTAssertNotEqual(prompt, "?", "\(language) InfoPlist")
        }
    }

    /// CLDR plural categories for whole numbers, the ones tool/locales.json lists per language.
    func testPluralCategories() {
        let cases: [(String, Int, String)] = [
            ("en", 0, "other"), ("en", 1, "one"), ("en", 2, "other"),
            ("id", 1, "other"), ("ja", 1, "other"), ("ko", 1, "other"), ("vi", 1, "other"),
            ("de", 1, "one"), ("tr", 1, "one"), ("tr", 2, "other"),
            ("hi", 0, "one"), ("hi", 1, "one"), ("hi", 2, "other"),
            ("fr", 0, "one"), ("fr", 1, "one"), ("fr", 2, "other"), ("fr", 1_000_000, "many"),
            ("es-419", 0, "other"), ("es-419", 1, "one"), ("es-419", 2_000_000, "many"),
            ("pt-BR", 0, "one"), ("pt-BR", 1, "one"), ("pt-BR", 2, "other"), ("pt-BR", 1_000_000, "many"),
            ("ru", 1, "one"), ("ru", 3, "few"), ("ru", 5, "many"), ("ru", 11, "many"), ("ru", 12, "many"),
            ("ru", 21, "one"), ("ru", 22, "few"), ("ru", 111, "many"),
            ("ar", 0, "zero"), ("ar", 1, "one"), ("ar", 2, "two"), ("ar", 3, "few"), ("ar", 10, "few"),
            ("ar", 11, "many"), ("ar", 99, "many"), ("ar", 100, "other"), ("ar", 103, "few"),
        ]
        for (language, n, want) in cases {
            XCTAssertEqual(pluralCategory(n, language: language), want, "\(language) \(n)")
        }
    }

    /// Russian and Arabic keep their extra forms in the catalog.
    func testPluralFormsInTheCatalog() throws {
        let ru = try bundle("ru").localizedString(forKey: "tabs_count.few", value: "?", table: nil)
        XCTAssertEqual(String(format: ru, 3), "3 вкладки")
        let ar = try bundle("ar").localizedString(forKey: "tabs_count.two", value: "?", table: nil)
        XCTAssertEqual(ar, "علامتا تبويب")
    }

    /// Spain's Spanish and Portugal's Portuguese get the listing's Latin American and Brazilian text.
    func testRegionalVariantsFindTheirLanguage() {
        XCTAssertEqual(Bundle.preferredLocalizations(from: Bundle.main.localizations, forPreferences: ["es-ES"]).first, "es-419")
        XCTAssertEqual(Bundle.preferredLocalizations(from: Bundle.main.localizations, forPreferences: ["pt-PT"]).first, "pt-BR")
        XCTAssertEqual(Bundle.preferredLocalizations(from: Bundle.main.localizations, forPreferences: ["ar-EG"]).first, "ar")
    }

    func testLanguageNamesInSettings() {
        XCTAssertEqual(appLanguageName("es-419"), "Español (Latinoamérica)")
        XCTAssertEqual(appLanguageName("pt-BR"), "Português (Brasil)")
        XCTAssertEqual(appLanguageName("ar"), "العربية")
    }
}
