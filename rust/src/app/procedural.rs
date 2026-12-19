//! Procedural cosmetic selectors (`div:has-text(Ad)`, `.card:upward(2)` …).
//!
//! adblock-rust is built without `css-validation` (no CSS parser crate), so it hands these over
//! as one CSS string. Left in the page's CSS, one such selector drops its whole rule group. This
//! module splits them into the operator list `procedural.js` runs, in adblock-rust's own JSON
//! shape (`ProceduralOrActionFilter`).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Procedural operators the runner knows, with the name it reads.
const OPERATORS: &[(&str, &str)] = &[
    ("has-text", "has-text"),
    ("-abp-contains", "has-text"),
    ("upward", "upward"),
    ("matches-css", "matches-css"),
    ("matches-css-before", "matches-css-before"),
    ("matches-css-after", "matches-css-after"),
    ("matches-attr", "matches-attr"),
    ("matches-path", "matches-path"),
    ("min-text-length", "min-text-length"),
    ("xpath", "xpath"),
];

/// uBO operators the runner does not run: a rule with one is dropped.
const UNSUPPORTED: &[&str] = &["watch-attr", "shadow", "others", "if", "if-not"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Operator {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub arg: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub selector: Vec<Operator>,
    #[serde(default)]
    pub action: Option<Value>,
}

enum Part {
    Css(String),
    Op(&'static str, String),
}

/// True when the selector holds a procedural operator anywhere (it is not plain CSS).
pub fn is_procedural(selector: &str) -> bool {
    if !selector.contains(':') {
        return false;
    }
    !matches!(split(selector), Some(parts) if parts.iter().all(|p| matches!(p, Part::Css(_))))
}

/// The selector as a rule's JSON, or None when the runner cannot run it.
pub fn rule(selector: &str, action: Option<Value>) -> Option<String> {
    let rule = Rule {
        selector: operators(selector)?,
        action,
    };
    serde_json::to_string(&rule).ok()
}

/// One of adblock-rust's `procedural_actions`, with any CSS part split again.
pub fn from_adblock(json: &str) -> Option<String> {
    let parsed: Rule = serde_json::from_str(json).ok()?;
    let mut selector = Vec::new();
    for op in parsed.selector {
        if op.kind == "css-selector" {
            selector.extend(operators(&op.arg)?);
        } else {
            selector.push(op);
        }
    }
    serde_json::to_string(&Rule {
        selector,
        action: parsed.action,
    })
    .ok()
}

fn operators(selector: &str) -> Option<Vec<Operator>> {
    let parts = split(selector)?;
    let mut out = Vec::new();
    for part in parts {
        match part {
            Part::Css(css) if css.trim().is_empty() => {}
            Part::Css(css) => out.push(Operator {
                kind: "css-selector".into(),
                arg: css,
            }),
            Part::Op(kind, arg) => out.push(Operator {
                kind: kind.into(),
                arg,
            }),
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The selector cut at its top-level procedural operators. None when one sits inside another
/// pseudo-class (`:not(:has-text(x))`), is unknown to the runner, or a bracket is left open.
fn split(selector: &str) -> Option<Vec<Part>> {
    let chars: Vec<char> = selector.chars().collect();
    let mut parts = Vec::new();
    let mut css = String::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            '\\' => {
                css.push(c);
                if let Some(&n) = chars.get(i + 1) {
                    css.push(n);
                }
                i += 2;
                continue;
            }
            '"' | '\'' => {
                let end = closing_quote(&chars, i)?;
                css.extend(&chars[i..=end]);
                i = end + 1;
                continue;
            }
            '[' | '(' => depth += 1,
            ']' | ')' => depth = depth.checked_sub(1)?,
            ':' => {
                let name: String = chars[i + 1..]
                    .iter()
                    .take_while(|c| c.is_ascii_alphanumeric() || **c == '-')
                    .collect();
                let open = i + 1 + name.chars().count();
                if chars.get(open) == Some(&'(') {
                    let known = OPERATORS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k);
                    if known.is_some() || UNSUPPORTED.contains(&name.as_str()) {
                        let kind = known.filter(|_| depth == 0)?;
                        let close = closing_paren(&chars, open)?;
                        if !css.is_empty() {
                            parts.push(Part::Css(std::mem::take(&mut css)));
                        }
                        parts.push(Part::Op(kind, chars[open + 1..close].iter().collect()));
                        i = close + 1;
                        continue;
                    }
                    if name == "-abp-has" {
                        css.push_str(":has");
                        i = open;
                        continue;
                    }
                }
            }
            _ => {}
        }
        css.push(c);
        i += 1;
    }
    if depth != 0 {
        return None;
    }
    if !css.is_empty() {
        parts.push(Part::Css(css));
    }
    Some(parts)
}

fn closing_quote(chars: &[char], open: usize) -> Option<usize> {
    let mut i = open + 1;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            c if c == chars[open] => return Some(i),
            _ => {}
        }
        i += 1;
    }
    None
}

/// The `)` that closes `chars[open]`; text arguments may hold `(`, quotes and `\)`.
fn closing_paren(chars: &[char], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut i = open;
    while i < chars.len() {
        match chars[i] {
            '\\' => i += 1,
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ops(s: &str) -> Vec<(String, String)> {
        operators(s)
            .unwrap()
            .into_iter()
            .map(|o| (o.kind, o.arg))
            .collect()
    }

    fn pair(k: &str, a: &str) -> (String, String) {
        (k.into(), a.into())
    }

    #[test]
    fn plain_css_is_not_procedural() {
        assert!(!is_procedural("div.ad > span[title=\"x:has-text(y)\"]"));
        assert!(!is_procedural("div:has(> .ad):not(.keep)"));
        assert!(is_procedural("div:has-text(Ad)"));
    }

    #[test]
    fn operators_split_in_order() {
        assert_eq!(
            ops("div.card:has-text(/spon(sored)?/i):upward(2)"),
            vec![
                pair("css-selector", "div.card"),
                pair("has-text", "/spon(sored)?/i"),
                pair("upward", "2"),
            ]
        );
        assert_eq!(
            ops("article:-abp-contains(Ad) > .x:min-text-length(5)"),
            vec![
                pair("css-selector", "article"),
                pair("has-text", "Ad"),
                pair("css-selector", " > .x"),
                pair("min-text-length", "5"),
            ]
        );
        assert_eq!(
            ops(":xpath(//div[@id=\"a\"])"),
            vec![pair("xpath", "//div[@id=\"a\"]")]
        );
        assert_eq!(
            ops("div:-abp-has(.ad)"),
            vec![pair("css-selector", "div:has(.ad)")]
        );
    }

    #[test]
    fn nested_unknown_and_broken_rules_are_dropped() {
        assert!(rule("div:not(:has-text(x))", None).is_none());
        assert!(rule("div:watch-attr(class):has-text(x)", None).is_none());
        assert!(rule("div:has-text(x", None).is_none());
    }

    #[test]
    fn adblock_json_is_split_again_and_keeps_its_action() {
        let json = r#"{"selector":[{"type":"css-selector","arg":".card:upward(2)"}],"action":{"type":"remove"}}"#;
        let out: Rule = serde_json::from_str(&from_adblock(json).unwrap()).unwrap();
        assert_eq!(out.selector.len(), 2);
        assert_eq!(out.selector[1].kind, "upward");
        assert_eq!(out.action.unwrap()["type"], "remove");
    }
}
