import Foundation

/// Text of `key` from Localizable.xcstrings, made from Android's strings.xml by
/// tool/make_ios_strings.py, with `args` in its placeholders.
func L(_ key: String, _ args: CVarArg...) -> String {
    let format = Bundle.main.localizedString(forKey: key, value: key, table: nil)
    return args.isEmpty ? format : String(format: format, arguments: args)
}

/// A plural text: `key.<category>` for the count's CLDR category in the app's language, `key`
/// for other or a form the language does not have. `count` fills the placeholder unless `args` are given.
func LP(_ key: String, _ count: Int, _ args: CVarArg...) -> String {
    let other = Bundle.main.localizedString(forKey: key, value: key, table: nil)
    let category = pluralCategory(count, language: Bundle.main.preferredLocalizations.first ?? "en")
    let format = category == "other" ? other : Bundle.main.localizedString(forKey: key + "." + category, value: other, table: nil)
    return String(format: format, arguments: args.isEmpty ? [count] : args)
}

/// The CLDR plural category of a whole number for the 13 app languages (tool/locales.json),
/// the same choice Android's getQuantityString makes.
func pluralCategory(_ n: Int, language: String) -> String {
    let n = abs(n), mod10 = n % 10, mod100 = n % 100
    switch Locale(identifier: language).language.languageCode?.identifier ?? language {
    case "en", "de", "tr":
        return n == 1 ? "one" : "other"
    case "hi":
        return n <= 1 ? "one" : "other"
    case "es":
        return n == 1 ? "one" : n != 0 && n % 1_000_000 == 0 ? "many" : "other"
    case "fr", "pt":
        return n <= 1 ? "one" : n % 1_000_000 == 0 ? "many" : "other"
    case "ru":
        if mod10 == 1 && mod100 != 11 { return "one" }
        if (2...4).contains(mod10) && !(12...14).contains(mod100) { return "few" }
        return "many"
    case "ar":
        switch n {
        case 0: return "zero"
        case 1: return "one"
        case 2: return "two"
        default: return (3...10).contains(mod100) ? "few" : (11...99).contains(mod100) ? "many" : "other"
        }
    default:
        return "other"
    }
}
