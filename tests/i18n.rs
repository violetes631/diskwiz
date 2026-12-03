//! Check that every user-visible string has a translation in every language.
//!
//! Scans sources for `tr(...)`, `tr_f!(...)`, `tr_n!(...)`, and cleaner `title:` / `hint:` fields.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use diskwiz::i18n::{Lang, table_for};

/// `(path, contents)` of every source file except the translation tables.
fn rust_files(dir: &Path, out: &mut Vec<(String, String)>) {
    for e in fs::read_dir(dir).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            rust_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("ru.rs") {
            out.push((p.to_string_lossy().replace('\\', "/"), fs::read_to_string(&p).unwrap()));
        }
    }
}

/// Read a Rust string literal at the start of `s` (after optional whitespace).
fn literal(s: &str) -> Option<String> {
    let s = s.trim_start().strip_prefix('"')?;
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                other => {
                    out.push('\\');
                    out.push(other);
                }
            },
            c => out.push(c),
        }
    }
    None
}

fn strip_line_comments(src: &str) -> String {
    src.lines().map(|l| if l.trim_start().starts_with("//") { "" } else { l }).collect::<Vec<_>>().join("\n")
}

fn used_keys() -> BTreeSet<String> {
    let mut files = Vec::new();
    rust_files(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut files);
    let mut keys: BTreeSet<String> = BTreeSet::new();
    for (path, raw_src) in &files {
        let src = strip_line_comments(raw_src);
        for pat in ["tr(", "tr_f!(", "tr_n!(", "title: ", "hint: "] {
            // `title:` / `hint:` are only translatable inside cleanup item definitions
            if pat.ends_with(": ") && !path.contains("/cleaners/") {
                continue;
            }
            for (pos, _) in src.match_indices(pat) {
                // `pat` must start a token (not e.g. `str(`, `fn tr(`, `lookup(`).
                let prev = src[..pos].chars().next_back();
                if pat.starts_with("tr") && prev.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let mut rest = &src[pos + pat.len()..];
                if pat == "tr_n!(" {
                    // Skip the count expression before the first comma.
                    let Some(comma) = rest.find(',') else { continue };
                    rest = &rest[comma + 1..];
                }
                if let Some(l) = literal(rest) {
                    keys.insert(l);
                }
            }
        }
    }
    // strings that reach `lookup()` through variables
    keys.extend(["Local disk", "Removable", "Network", "B", "KiB", "MiB", "GiB", "TiB"].map(String::from));
    keys
}

/// Every non-English language; add new ones here.
const TRANSLATED: [Lang; 1] = [Lang::Ru];

#[test]
fn every_used_string_is_translated() {
    let keys = used_keys();
    assert!(keys.len() > 50, "scanner found only {} keys, check key extraction", keys.len());
    for lang in TRANSLATED {
        let table = table_for(lang).unwrap();
        let missing: Vec<_> = keys.iter().filter(|k| !table.iter().any(|(t, _)| t == k)).collect();
        assert!(missing.is_empty(), "missing {} translations:\n{:#?}", lang.code(), missing);
    }
}

#[test]
fn no_stale_or_duplicate_translations() {
    let keys = used_keys();
    for lang in TRANSLATED {
        let table = table_for(lang).unwrap();
        let mut seen = BTreeSet::new();
        for (k, v) in table {
            assert!(seen.insert(*k), "duplicate key in {}: {k:?}", lang.code());
            assert!(!v.is_empty(), "empty translation for {k:?}");
            if k.contains('|') {
                let en_forms: Vec<&str> = k.split('|').collect();
                let tr_forms: Vec<&str> = v.split('|').collect();
                assert_eq!(en_forms.len(), 2, "English plural key must have 2 forms: {k:?}");
                let expected = match lang {
                    Lang::Ru => 3,
                    Lang::En => 2,
                };
                assert_eq!(tr_forms.len(), expected, "expected {expected} plural forms in {} for {k:?}", lang.code());
                let ph = en_forms[0].matches("{}").count();
                for f in en_forms.iter().chain(&tr_forms) {
                    assert_eq!(f.matches("{}").count(), ph, "placeholder mismatch in plural form {f:?} of {k:?}");
                }
            } else {
                assert_eq!(k.matches("{}").count(), v.matches("{}").count(), "placeholder mismatch: {k:?}");
            }
        }
        let stale: Vec<_> = table.iter().map(|(k, _)| *k).filter(|k| !keys.contains(*k)).collect();
        assert!(stale.is_empty(), "unused {} translations: {stale:#?}", lang.code());
    }
}
