// SPDX-License-Identifier: GPL-3.0-only
// Copyright (c) 2026 invictus-1. Additional terms under section 7: see ADDITIONAL-TERMS.md

//! Finds every text that goes through `words` and holds the translations against them, and finds the ones that do
//! not go through it. The names of the languages' files are those of `Lang::tag`.
use crate::words::Lang;
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, path::Path};

/// Where a key is used, and whether it's a counted one.
#[derive(Default)]
struct Use { counted: bool, at: Vec<String> }

fn root() -> &'static Path { Path::new(env!("CARGO_MANIFEST_DIR")) }
/// Every file of the source but this one and `words.rs`, without the tests at its end, which have made-up texts.
fn sources() -> Vec<(String, String)> {
    fn all(dir: &str, into: &mut Vec<String>) {
        for e in std::fs::read_dir(root().join(dir)).unwrap().flatten() {
            let path = format!("{dir}/{}", e.file_name().into_string().unwrap());
            if e.path().is_dir() { all(&path, into); } else if path.ends_with(".rs") && !["src/words.rs", "src/words_list.rs"].contains(&&*path) { into.push(path); }
        }
    }
    let mut v = vec![];
    all("src", &mut v);
    v.push("src/words.rs".into());
    v.sort();
    v.into_iter().map(|p| { let s = std::fs::read_to_string(root().join(&p)).unwrap().replace("\r\n", "\n"); (p, s.split("#[cfg(test)]\nmod tests").next().unwrap().to_string()) }).collect()
}

/// A quoted text at the start of `s`, and where it ends.
fn quoted(s: &str) -> Option<(String, usize)> {
    let quote = s.chars().next().filter(|c| *c == '"')?;
    let mut out = String::new();
    let mut signs = s.char_indices().skip(1).peekable();
    while let Some((at, c)) = signs.next() {
        match c {
            _ if c == quote => return Some((out, at + 1)),
            '\\' => match signs.next()?.1 {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                // The line goes on after the spaces of the next one.
                '\r' | '\n' => while signs.next_if(|(_, c)| c.is_whitespace()).is_some() {},
                'u' => {
                    let code: String = std::iter::from_fn(|| signs.next_if(|(_, c)| c.is_ascii_hexdigit() || "{}".contains(*c))).map(|(_, c)| c).filter(|c| !"{}".contains(*c)).collect();
                    out.push(char::from_u32(u32::from_str_radix(&code, 16).ok()?)?);
                }
                other => out.push(other),
            },
            _ => out.push(c),
        }
    }
    None
}

/// The texts in calls of these names: `name("text"`. A call with anything else than one text in quotes isn't
/// looked at: what it's given has to be marked where it stands.
fn calls(code: &str, names: &[(&str, bool)], mut found: impl FnMut(String, bool, usize)) {
    for (name, counted) in names {
        let call = format!("{name}(");
        for (at, _) in code.match_indices(&call) {
            let before = code[..at].chars().next_back();
            let line = &code[code[..at].rfind('\n').map_or(0, |n| n + 1)..at];
            // Another function that only ends like it, or one of its own name on something else.
            if before.is_some_and(|c| c.is_alphanumeric() || "_.".contains(c)) || line.trim_start().starts_with("//") || line.trim_end().ends_with("fn") {
                continue;
            }
            let rest = &code[at + call.len()..];
            if let Some((text, _)) = quoted(rest.trim_start()) {
                found(text, *counted, at);
            }
        }
    }
}

fn used() -> BTreeMap<String, Use> {
    let mut all: BTreeMap<String, Use> = BTreeMap::new();
    for (path, code) in sources() {
        calls(&code, &[("tr", false), ("fill", false), ("key", false), ("count", true)], |text, counted, at| {
            let u = all.entry(text).or_default();
            u.counted |= counted;
            u.at.push(format!("{path}:{}", code[..at].matches('\n').count() + 1));
        });
    }
    all
}

fn file(name: &str) -> String {
    std::fs::read_to_string(root().join(format!("lang/{name}.json"))).unwrap()
}

fn table(name: &str) -> Map<String, Value> {
    serde_json::from_str(&file(name)).unwrap_or_else(|e| panic!("lang/{name}.json: {e}"))
}

/// `{n}` and the like, in order.
fn places(text: &str) -> Vec<&str> {
    let mut all: Vec<_> = text.split('{').skip(1).filter_map(|p| p.split_once('}')).map(|p| p.0).collect();
    all.sort_unstable();
    all.dedup();
    all
}

/// What is wrong in one language's file.
fn faults(name: &str, l: Lang, table: &Map<String, Value>, used: &BTreeMap<String, Use>) -> Vec<String> {
    let mut wrong = Vec::new();
    for (key, value) in table {
        let mut say = |what: &str| wrong.push(format!("{name}: {key:?} {what}"));
        let Some(u) = used.get(key) else {
            say("isn't used anywhere");
            continue;
        };
        let forms: Vec<&str> = match value {
            Value::String(s) if !u.counted => vec![s],
            Value::Array(a) if u.counted && a.len() == l.forms() => a.iter().filter_map(Value::as_str).collect(),
            _ if u.counted => {
                say(&format!("needs an array of {} forms", l.forms()));
                continue;
            }
            _ => {
                say("needs one text");
                continue;
            }
        };
        if forms.is_empty() || forms.iter().any(|f| f.trim().is_empty()) {
            say("is empty");
        }
        for f in forms {
            let (want, mut has) = (places(key), places(f));
            // "One page" may leave out the number.
            if u.counted && !has.contains(&"n") {
                has.push("n");
                has.sort_unstable();
            }
            if want != has {
                say(&format!("has other places in {f:?}"));
            }
            if f.contains("||") {
                say("still has the hint");
            }
        }
    }
    wrong
}

/// The keys in the order of the file, as a table forgets it.
fn sorted(file: &str) -> bool {
    let keys: Vec<_> = file.lines().filter_map(|l| quoted(l.strip_prefix("  ")?)).map(|k| k.0).collect();
    keys.is_sorted_by(|a, b| a < b)
}

#[test]
fn translations_fit_what_is_used() {
    let used = used();
    assert!(used.len() > 100, "only {} texts found", used.len());
    let mut wrong: Vec<String> = Lang::ALL.iter().flat_map(|l| faults(l.tag(), *l, &table(l.tag()), &used)).collect();
    wrong.extend(Lang::ALL.iter().filter(|l| !sorted(&file(l.tag()))).map(|l| format!("{}: not sorted by key, or one is there twice", l.tag())));
    let english = table("en");
    wrong.extend(used.iter().filter(|(k, u)| u.counted && !english.contains_key(*k)).map(|(k, u)| format!("en: {k:?} is counted in {} and has no forms", u.at[0])));
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn nothing_is_left_in_english() {
    let used = used();
    let left: Vec<_> = Lang::ALL
        .iter()
        .filter(|l| **l != Lang::En)
        .flat_map(|l| {
            let table = table(l.tag());
            used.iter().filter(|(k, _)| !table.contains_key(*k)).map(|(k, u)| format!("{}: {k:?} ({})", l.tag(), u.at[0])).collect::<Vec<_>>()
        })
        .collect();
    assert!(left.is_empty(), "{} left\n{}", left.len(), left.join("\n"));
}

#[test]
fn faults_are_seen() {
    let used: BTreeMap<String, Use> = [("Save {file}", false), ("{n} pages", true), ("Open", false)].map(|(k, counted)| (k.to_string(), Use { counted, at: Vec::new() })).into();
    let count = |l, v: Value| faults("x", l, v.as_object().unwrap(), &used).len();
    assert_eq!(count(Lang::De, json!({ "Open": "Öffnen", "Save {file}": "{file} speichern", "{n} pages": ["Eine Seite", "{n} Seiten"] })), 0);
    assert_eq!(count(Lang::De, json!({ "Open": "", "Save {file}": "{name} speichern", "{n} pages": ["{n} Seiten"], "Gone": "Weg" })), 4);
    assert_eq!(count(Lang::Ru, json!({ "{n} pages": ["{n} a", "{n} b", "{n} c"] })) + count(Lang::Ja, json!({ "{n} pages": ["{n} a"] })), 0);
}

#[test]
fn calls_are_found() {
    let mut got = Vec::new();
    let code = "tr(\"One\") ctx.tr(\"No\") str(\"No\") fill(\n  \"Two \\\"{a}\\\" \\\n   goes on\", x) tr(name) // later\n// tr(\"No\")\nfn tr(\"No\")";
    calls(code, &[("tr", false), ("fill", false)], |t, _, _| got.push(t));
    assert_eq!(got, ["One", "Two \"{a}\" goes on"]);
}
