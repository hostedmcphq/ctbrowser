//! Reader text for read aloud (docs/superpowers/specs/2026-12-19-five-features-design.md §1):
//! the article's HTML as plain paragraphs, cut so each fits one speech request.

/// The longest chunk, in characters. Android's TextToSpeech takes up to 4000; shorter chunks
/// also let pause and resume pick up near where the voice stopped.
pub const MAX_CHUNK: usize = 1000;

/// A closing (or opening) tag of these ends a paragraph.
const BLOCKS: &[&str] = &[
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "li",
    "blockquote",
    "pre",
    "figcaption",
    "td",
    "th",
    "tr",
    "dt",
    "dd",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "aside",
    "br",
    "hr",
];

/// Never read out.
const SILENT: &[&str] = &["script", "style", "noscript", "svg", "template", "math"];

/// The paragraphs of `html`, entities decoded and whitespace collapsed, none over [MAX_CHUNK].
pub fn chunks(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut text = String::new();
    let mut rest = html;
    while let Some(lt) = rest.find('<') {
        text.push_str(&rest[..lt]);
        rest = &rest[lt..];
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map(|i| &after[i + 3..]).unwrap_or("");
            continue;
        }
        let Some(gt) = rest.find('>') else {
            text.push_str(rest);
            rest = "";
            break;
        };
        let tag = &rest[1..gt];
        rest = &rest[gt + 1..];
        let closing = tag.starts_with('/');
        let name: String = tag
            .trim_start_matches('/')
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric())
            .collect::<String>()
            .to_ascii_lowercase();
        if !closing && SILENT.contains(&name.as_str()) && !tag.ends_with('/') {
            rest = skip_past_close(rest, &name);
            continue;
        }
        if BLOCKS.contains(&name.as_str()) {
            paragraph(&text, &mut out);
            text.clear();
        }
    }
    text.push_str(rest);
    paragraph(&text, &mut out);
    out
}

/// What follows `</name>`, matched without regard to case.
fn skip_past_close<'a>(html: &'a str, name: &str) -> &'a str {
    let lower = html.to_ascii_lowercase();
    let close = format!("</{name}");
    match lower.find(&close) {
        Some(i) => html[i..]
            .find('>')
            .map(|g| &html[i + g + 1..])
            .unwrap_or(""),
        None => "",
    }
}

fn paragraph(raw: &str, out: &mut Vec<String>) {
    let decoded = decode(raw);
    let text = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    if !text.is_empty() {
        split(&text, out);
    }
}

/// Cuts after the last sentence end within the limit, else at the last space, else hard.
fn split(text: &str, out: &mut Vec<String>) {
    let mut rest = text;
    while rest.chars().count() > MAX_CHUNK {
        let limit = rest
            .char_indices()
            .nth(MAX_CHUNK)
            .map(|(i, _)| i)
            .unwrap_or(rest.len());
        let head = &rest[..limit];
        let sentence = head
            .char_indices()
            .rev()
            .find(|&(i, c)| {
                let next = i + c.len_utf8();
                match c {
                    '.' | '!' | '?' => rest[next..].starts_with(' '),
                    '。' | '！' | '？' => true,
                    _ => false,
                }
            })
            .map(|(i, c)| i + c.len_utf8());
        let cut = sentence
            .or_else(|| head.rfind(' '))
            .filter(|&i| i > 0)
            .unwrap_or(limit);
        out.push(rest[..cut].trim().to_string());
        rest = rest[cut..].trim_start();
    }
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
}

fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let end = rest[1..]
            .find(|c: char| c == ';' || c == '&' || c.is_whitespace())
            .map(|i| i + 1);
        let decoded = end
            .filter(|&e| rest.as_bytes()[e] == b';')
            .and_then(|e| entity(&rest[1..e]).map(|c| (c, e + 1)));
        match decoded {
            Some((c, len)) => {
                out.push(c);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(num) = name.strip_prefix('#') {
        let code = match num.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => num.parse().ok()?,
        };
        return char::from_u32(code);
    }
    Some(match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        "nbsp" => '\u{a0}',
        "mdash" => '\u{2014}',
        "ndash" => '\u{2013}',
        "hellip" => '\u{2026}',
        "lsquo" => '\u{2018}',
        "rsquo" => '\u{2019}',
        "ldquo" => '\u{201c}',
        "rdquo" => '\u{201d}',
        "laquo" => '\u{ab}',
        "raquo" => '\u{bb}',
        "copy" => '\u{a9}',
        _ => return None,
    })
}
