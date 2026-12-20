//! Simplified view (P2 Task 10, docs/09 §11.4): Mozilla Readability 0.6.0 (Apache 2.0, Android's
//! `assets/js/readability`) runs in the page on demand, and the article shows as a document of its
//! own in the tab's page webview, under the chrome, with Android's reader styles. Its policy lets
//! images, media and styles in and no script; the page's own HTML never enters the chrome.

use serde::Deserialize;

const READERABLE_JS: &str =
    include_str!("../../../android/app/src/main/assets/js/readability/Readability-readerable.js");
const READABILITY_JS: &str =
    include_str!("../../../android/app/src/main/assets/js/readability/Readability.js");
/// Android's reader styles, with the app's paper and ink for light and dark.
const STYLES: &str = include_str!("reader.css");

/// What Readability found on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct Article {
    pub title: String,
    pub byline: String,
    pub site: String,
    /// Readability's cleaned HTML, its addresses absolute.
    pub html: String,
    pub lang: String,
    pub rtl: bool,
}

/// Readability's quick check after a page loads: is there an article worth offering? Each script
/// is wrapped in a function, as Android, so it leaves no globals behind and a page's own `module`
/// cannot catch its export.
pub fn readerable_script() -> String {
    format!(
        "(function(){{var module;{READERABLE_JS}\ntry{{return isProbablyReaderable(document)}}catch(e){{return false}}}})()"
    )
}

/// The article on the page as JSON text, or null when Readability finds none (Android's `parse`).
/// Nothing plays or loads ahead by itself in it, and each film can be started without the page's
/// script.
pub fn script() -> String {
    format!(
        "(function(){{var module;{READABILITY_JS}\ntry{{var d=document.cloneNode(true);\
         d.querySelectorAll('video,audio').forEach(function(m){{m.removeAttribute('autoplay');\
         m.setAttribute('preload','none');m.setAttribute('controls','')}});\
         var a=new Readability(d).parse();\
         return a&&a.content?JSON.stringify({{title:a.title||'',byline:a.byline||'',site:a.siteName||'',\
         content:a.content,lang:a.lang||'',dir:a.dir||''}}):null}}catch(e){{return null}}}})()"
    )
}

/// The script's answer as the engine hands it back (the JSON of its result), or None.
pub fn parse_result(answer: &str) -> Option<Article> {
    #[derive(Deserialize)]
    struct Found {
        #[serde(default)]
        title: String,
        #[serde(default)]
        byline: String,
        #[serde(default)]
        site: String,
        content: String,
        #[serde(default)]
        lang: String,
        #[serde(default)]
        dir: String,
    }
    let text: String = serde_json::from_str(answer.trim()).ok()?;
    let f: Found = serde_json::from_str(&text).ok()?;
    Some(Article {
        title: f.title,
        byline: f.byline,
        site: f.site,
        html: f.content,
        lang: f.lang,
        rtl: f.dir.eq_ignore_ascii_case("rtl"),
    })
}

/// The reader's text size, in percent, one step of 10 larger (`by` 1) or smaller (-1), within
/// Android's 50–300.
pub fn step(size: u32, by: i32) -> u32 {
    (size as i32 + 10 * by).clamp(50, 300) as u32
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A language tag that may go in the `lang` attribute (Android's check).
fn tag(lang: &str) -> Option<&str> {
    let mut parts = lang.split('-');
    let first = parts.next()?;
    let ok = (2..=3).contains(&first.len())
        && first.chars().all(|c| c.is_ascii_alphabetic())
        && parts
            .all(|p| (1..=8).contains(&p.len()) && p.chars().all(|c| c.is_ascii_alphanumeric()));
    ok.then_some(lang)
}

/// The article as a page of its own (Android's `Reader.page`): its policy first in `<head>`, the
/// styles inline, the title and its site and byline as text, then Readability's HTML.
/// `text_size` is the reader's own size in percent.
pub fn document(a: &Article, url: &str, text_size: u32) -> String {
    let host = url::Url::parse(url)
        .ok()
        .and_then(|u| {
            u.host_str()
                .map(|h| h.trim_start_matches("www.").to_string())
        })
        .unwrap_or_default();
    let site = if a.site.trim().is_empty() {
        host
    } else {
        a.site.trim().to_string()
    };
    let mut meta: Vec<&str> = Vec::new();
    for part in [site.as_str(), a.byline.trim()] {
        if !part.is_empty() && !meta.contains(&part) {
            meta.push(part);
        }
    }
    let meta = esc(&meta.join(" · "));
    let lang = tag(&a.lang).map_or(String::new(), |l| format!(r#" lang="{l}""#));
    let dir = if a.rtl { "rtl" } else { "ltr" };
    let px = 18.0 * text_size as f64 / 100.0;
    let title = esc(&a.title);
    let meta = if meta.is_empty() {
        String::new()
    } else {
        format!(r#"<div class="meta">{meta}</div>"#)
    };
    format!(
        r#"<!doctype html><html{lang} dir="{dir}"><head><meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src http: https: data:; media-src http: https:; style-src 'unsafe-inline'">
<meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{title}</title>
<style>
{STYLES}body{{font-size:{px}px}}
</style></head><body><main><h1>{title}</h1>{meta}
{html}</main></body></html>"#,
        html = a.html
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn article(title: &str, lang: &str, rtl: bool) -> Article {
        Article {
            title: title.into(),
            byline: "By <i>A</i>".into(),
            site: String::new(),
            html: "<p>Body</p>".into(),
            lang: lang.into(),
            rtl,
        }
    }

    #[test]
    fn document_has_no_script_policy() {
        let doc = document(&article("T", "en", false), "https://example.com/a", 100);
        let head = &doc[doc.find("<head>").expect("head") + "<head>".len()..];
        assert!(head.starts_with(
            r#"<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src http: https: data:; media-src http: https:; style-src 'unsafe-inline'">"#
        ));
        assert!(!doc.contains("<script"));
        assert!(doc.contains("<p>Body</p>"));
    }

    #[test]
    fn document_escapes_title() {
        let doc = document(
            &article("<b>x</b> & co", "en", false),
            "https://example.com/a",
            100,
        );
        assert!(doc.contains("<h1>&lt;b&gt;x&lt;/b&gt; &amp; co</h1>"));
        assert!(doc.contains("<title>&lt;b&gt;x&lt;/b&gt; &amp; co</title>"));
        assert!(!doc.contains("<b>x</b>"));
        // The site falls back to the address's host; the byline is text too.
        assert!(doc.contains(r#"<div class="meta">example.com · By &lt;i&gt;A&lt;/i&gt;</div>"#));
    }

    #[test]
    fn rtl_article_sets_dir() {
        let doc = document(&article("T", "ar", true), "https://example.com/a", 100);
        assert!(doc.contains(r#"<html lang="ar" dir="rtl">"#));
        let doc = document(
            &article("T", "en\" onload=\"x", false),
            "https://example.com/a",
            100,
        );
        assert!(doc.contains(r#"<html dir="ltr">"#));
    }

    #[test]
    fn text_size_scales_the_body() {
        let doc = document(&article("T", "en", false), "https://example.com/a", 150);
        assert!(doc.contains("body{font-size:27px}"));
        assert_eq!(step(100, 1), 110);
        assert_eq!(step(300, 1), 300);
        assert_eq!(step(50, -1), 50);
    }

    #[test]
    fn script_result_becomes_an_article() {
        let json = r#""{\"title\":\"T\",\"byline\":\"\",\"site\":\"S\",\"content\":\"<p>x</p>\",\"lang\":\"he\",\"dir\":\"RTL\"}""#;
        let a = parse_result(json).expect("article");
        assert_eq!(
            (a.title.as_str(), a.site.as_str(), a.html.as_str()),
            ("T", "S", "<p>x</p>")
        );
        assert!(a.rtl);
        assert!(parse_result("null").is_none());
        assert!(parse_result("").is_none());
        assert!(script().starts_with("(function(){var module;"));
    }
}
