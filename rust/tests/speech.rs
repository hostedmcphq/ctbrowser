//! Speech chunks for read aloud (docs/superpowers/specs/2026-12-19-five-features-design.md §1).

use ct_core::app::speech::{chunks, MAX_CHUNK};

#[test]
fn paragraphs_become_chunks() {
    let got =
        chunks("<h1>Title</h1><p>First <b>bold</b> line.</p><ul><li>One</li><li>Two</li></ul>");
    assert_eq!(got, ["Title", "First bold line.", "One", "Two"]);
    assert_eq!(chunks("<p>a<br>b</p><div>c</div>"), ["a", "b", "c"]);
}

#[test]
fn entities_are_decoded() {
    let got = chunks(
        "<p>Tom &amp; Jerry&#8217;s &#x2014; &lt;fun&gt;&nbsp;&quot;yes&quot; &unknown;</p>",
    );
    assert_eq!(
        got,
        ["Tom & Jerry\u{2019}s \u{2014} <fun> \"yes\" &unknown;"]
    );
}

#[test]
fn scripts_and_styles_are_silent() {
    let got = chunks(
        "<p>Say</p><script>var x = '<p>no</p>';</script><style>p{}</style><noscript>no</noscript>\
         <svg><text>no</text></svg><p>this</p>",
    );
    assert_eq!(got, ["Say", "this"]);
}

#[test]
fn long_paragraph_splits_under_the_limit_at_sentences() {
    let sentence = "This sentence is about forty characters. ";
    let text = sentence.repeat(250);
    let got = chunks(&format!("<p>{text}</p>"));
    assert!(got.len() >= 10, "{}", got.len());
    for c in &got {
        assert!(c.chars().count() <= MAX_CHUNK, "{}", c.len());
        assert!(c.ends_with('.'), "cut at a sentence: {c:?}");
    }
    assert_eq!(got.join(" "), text.trim_end());

    // No sentence end: cut at a space.
    let words = "word ".repeat(400);
    for c in chunks(&words) {
        assert!(c.chars().count() <= MAX_CHUNK && !c.starts_with(' ') && !c.ends_with(' '));
    }
}

#[test]
fn empty_html_gives_nothing() {
    assert!(chunks("").is_empty());
    assert!(chunks("<p> \n </p><div></div>").is_empty());
}
