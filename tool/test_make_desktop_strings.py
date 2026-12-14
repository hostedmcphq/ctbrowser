"""tool/make_desktop_strings.py: placeholders, plurals and the keys the desktop sources use.

Run: python3 -I -m unittest tool/test_make_desktop_strings.py (from the repo root).
"""
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import make_desktop_strings as m  # noqa: E402


class Placeholders(unittest.TestCase):
    def test_numbered_places_keep_their_number(self):
        self.assertEqual(m.placeholders("%1$s of %2$d"), "{1} of {2}")

    def test_bare_places_are_numbered_in_order(self):
        self.assertEqual(m.placeholders("%s and %s"), "{1} and {2}")

    def test_percent_sign_survives(self):
        self.assertEqual(m.placeholders("%d%%"), "{1}%")


class Read(unittest.TestCase):
    def test_plurals_give_other_and_each_category(self):
        with tempfile.TemporaryDirectory() as d:
            path = pathlib.Path(d) / "strings.xml"
            path.write_text(
                '<resources><string name="a">It\\\'s %1$s</string>'
                '<plurals name="n"><item quantity="one">%1$s ad</item><item quantity="other">%1$s ads</item></plurals>'
                "</resources>"
            )
            self.assertEqual(m.read(path), {"a": "It's {1}", "n": "{1} ads", "n.one": "{1} ad"})


class UsedKeys(unittest.TestCase):
    def test_finds_keys_in_ts_and_rust_calls(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "a.ts").write_text('t("a_b"); plural("c", n); t( "spaced" ); x.t("e_f", 1)')
            (root / "b.rs").write_text('tr("d"); tr_args("e", &[x]); tr_plural("f", n); attr("g")')
            self.assertEqual(m.used_keys([root]), {"a_b", "c", "d", "e", "e_f", "f", "spaced"})


class DynamicCalls(unittest.TestCase):
    def test_a_key_that_is_not_a_literal_is_reported(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "a.ts").write_text('t("ok"); t(GROUPS[x]); plural(key, n); export function t(key: string) {}')
            (root / "b.rs").write_text('tr("ok"); tr(match r { _ => "x" }); pub fn tr(key: &str) {}')
            found = m.dynamic_calls([root])
            self.assertEqual(sorted(line for _, line in found), ["plural(key, n)", "t(GROUPS[x])", "tr(match r { _ => \"x\" })"])

    def test_a_literal_on_the_next_line_counts_as_literal(self):
        with tempfile.TemporaryDirectory() as d:
            root = pathlib.Path(d)
            (root / "b.rs").write_text('tr_args(\n    "wrapped_key",\n    &[x],\n)')
            self.assertEqual(m.dynamic_calls([root]), [])
            self.assertEqual(m.used_keys([root]), {"wrapped_key"})


class Build(unittest.TestCase):
    def test_a_plural_has_only_the_languages_own_categories(self):
        files = m.build()
        en, id_, ru = (__import__("json").loads(files[f]) for f in ("en.json", "id.json", "ru.json"))
        self.assertIn("ads_blocked_on_page.one", en)
        self.assertNotIn("ads_blocked_on_page.one", id_)
        self.assertEqual({k for k in ru if k.startswith("ads_blocked_on_page.")},
                         {"ads_blocked_on_page.one", "ads_blocked_on_page.few", "ads_blocked_on_page.many"})


if __name__ == "__main__":
    unittest.main()
