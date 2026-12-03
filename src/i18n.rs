//! Lightweight i18n without external dependencies.
//!
//! English strings act as lookup keys; placeholders use `{}` via [`tr_f!`] and [`tr_n!`].
//! `tests/i18n.rs` verifies that all UI strings have translations.

use std::sync::OnceLock;

mod ru;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Ru,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Ru => "ru",
        }
    }

    pub fn from_code(s: &str) -> Option<Lang> {
        let s = s.trim().to_ascii_lowercase();
        let s = s.split(['_', '-', '.', '@', ':']).next().unwrap_or("");
        match s {
            "en" | "c" | "posix" => Some(Lang::En),
            "ru" => Some(Lang::Ru),
            _ => None,
        }
    }
}

static LANG: OnceLock<Lang> = OnceLock::new();

/// Language chosen from `DISKWIZ_LANG`, then the usual POSIX variables, then the OS API.
pub fn detect() -> Lang {
    for var in ["DISKWIZ_LANG", "LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"] {
        if let Ok(v) = std::env::var(var)
            && let Some(l) = v.split(':').find_map(Lang::from_code)
        {
            return l;
        }
    }
    crate::platform::os_locale().and_then(|l| Lang::from_code(&l)).unwrap_or(Lang::En)
}

/// Force a language (used by the elevated helper, whose environment is sanitized).
pub fn set(lang: Lang) {
    let _ = LANG.set(lang);
}

pub fn current() -> Lang {
    *LANG.get_or_init(detect)
}

/// The translation table of `lang` (`None` for English, which is the source language).
pub fn table_for(lang: Lang) -> Option<&'static [(&'static str, &'static str)]> {
    match lang {
        Lang::En => None,
        Lang::Ru => Some(ru::TABLE),
    }
}

/// Translate an English source string.
pub fn tr(s: &'static str) -> &'static str {
    lookup(current(), s)
}

pub fn lookup(lang: Lang, s: &'static str) -> &'static str {
    match table_for(lang) {
        Some(t) => t.iter().find(|(k, _)| *k == s).map(|(_, v)| *v).unwrap_or(s),
        None => s,
    }
}

/// Plural category index for `n` in `lang`:
/// - English: 0 = one (`n == 1`), 1 = other
/// - Russian: 0 = one (1, 21, ...), 1 = few (2-4, 22-24, ...), 2 = many (0, 5-20, ...)
pub fn plural_form(lang: Lang, n: u64) -> usize {
    match lang {
        Lang::En => usize::from(n != 1),
        Lang::Ru => {
            let m10 = n % 10;
            let m100 = n % 100;
            if m10 == 1 && m100 != 11 {
                0
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                1
            } else {
                2
            }
        }
    }
}

/// Translate a `|`-separated plural pattern and select the form for `n`.
pub fn tr_plural(n: u64, pattern: &'static str) -> &'static str {
    tr_plural_in(current(), n, pattern)
}

pub fn tr_plural_in(lang: Lang, n: u64, pattern: &'static str) -> &'static str {
    let forms = lookup(lang, pattern);
    let idx = plural_form(lang, n);
    forms.split('|').nth(idx).unwrap_or_else(|| forms.split('|').next_back().unwrap_or(forms))
}

/// Replace `{}` placeholders in `pattern` with `args`, in order.
pub fn fill(pattern: &str, args: &[String]) -> String {
    let mut out = String::with_capacity(pattern.len() + 16);
    let mut it = args.iter();
    let mut rest = pattern;
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        if let Some(a) = it.next() {
            out.push_str(a);
        }
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

/// Translate a pattern and fill `{}` placeholders in order.
#[macro_export]
macro_rules! tr_f {
    ($pat:literal $(, $arg:expr)* $(,)?) => {
        {
            let args = [$(($arg).to_string()),*];
            $crate::i18n::fill($crate::i18n::tr($pat), &args)
        }
    };
}

/// Pick the plural form for `n` from a `|`-separated pattern and fill `{}` placeholders.
#[macro_export]
macro_rules! tr_n {
    ($n:expr, $pat:literal $(, $arg:expr)* $(,)?) => {
        {
            let args = [$(($arg).to_string()),*];
            $crate::i18n::fill($crate::i18n::tr_plural($n, $pat), &args)
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fill_replaces_in_order() {
        assert_eq!(fill("a {} b {} c", &["1".into(), "2".into()]), "a 1 b 2 c");
        assert_eq!(fill("no placeholders", &["x".into()]), "no placeholders");
        assert_eq!(fill("{} and {}", &["only".into()]), "only and ");
    }

    #[test]
    fn lang_codes() {
        assert_eq!(Lang::from_code("ru_RU.UTF-8"), Some(Lang::Ru));
        assert_eq!(Lang::from_code("en-US"), Some(Lang::En));
        assert_eq!(Lang::from_code("C"), Some(Lang::En));
        assert_eq!(Lang::from_code("de_DE"), None);
    }

    #[test]
    fn unknown_key_falls_back_to_english() {
        assert_eq!(lookup(Lang::Ru, "definitely not a key"), "definitely not a key");
    }

    #[test]
    fn plural_rules_for_en_and_ru() {
        assert_eq!(plural_form(Lang::En, 0), 1);
        assert_eq!(plural_form(Lang::En, 1), 0);
        assert_eq!(plural_form(Lang::En, 2), 1);

        for (n, expected) in [(0, 2), (1, 0), (2, 1), (4, 1), (5, 2), (11, 2), (12, 2), (14, 2), (21, 0), (22, 1), (25, 2), (111, 2)] {
            assert_eq!(plural_form(Lang::Ru, n), expected, "n = {n}");
        }
        assert_eq!(tr_plural_in(Lang::Ru, 1, "{} small file|{} small files"), "{} мелкий файл");
        assert_eq!(tr_plural_in(Lang::Ru, 2, "{} small file|{} small files"), "{} мелких файла");
        assert_eq!(tr_plural_in(Lang::Ru, 5, "{} small file|{} small files"), "{} мелких файлов");
    }
}
