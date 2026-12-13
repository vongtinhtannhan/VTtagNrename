//! Interface language. English strings in the code are the keys; `tr` looks up the
//! translation for the current language (Vietnamese is the default).
//!
//! Rules:
//! - Wrap every user-visible literal in `tr("...")`. Keys stay English.
//! - Strings with values use `trf("... {} ...", &[&a, &b])`: each `{}` is filled in order.
//! - Never translate identifiers that are stored or matched: column names in
//!   `Settings::columns`, `Field::label()` used as keys, export headers. Translate them
//!   only where they are drawn (`tr(f.label())`, `tr(col)`).
//! - Add the Vietnamese text for a new key to `VI` (in `i18n_vi.rs`); the `every_key_has_vi`
//!   test fails when a key used in the code has no translation.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Vi,
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::Vi, Lang::En];
    pub fn code(self) -> &'static str {
        match self {
            Lang::Vi => "vi",
            Lang::En => "en",
        }
    }
    pub fn from_code(c: &str) -> Lang {
        if c.eq_ignore_ascii_case("en") {
            Lang::En
        } else {
            Lang::Vi
        }
    }
    /// Shown in the language menu in the language itself.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::Vi => "Tiếng Việt",
            Lang::En => "English",
        }
    }
}

static LANG: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(l: Lang) {
    LANG.store(if l == Lang::En { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if LANG.load(Ordering::Relaxed) == 1 {
        Lang::En
    } else {
        Lang::Vi
    }
}

fn vi_map() -> &'static HashMap<&'static str, &'static str> {
    static M: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    M.get_or_init(|| crate::i18n_vi::VI.iter().copied().collect())
}

/// Translate a fixed English text into the interface language.
pub fn tr(en: &'static str) -> &'static str {
    if lang() == Lang::En {
        return en;
    }
    vi_map().get(en).copied().unwrap_or(en)
}

/// Translate a text that is not a literal (a column name from the settings, a field
/// label used as a key). Unknown texts come back unchanged.
pub fn tr_any(en: &str) -> &str {
    if lang() == Lang::En {
        return en;
    }
    vi_map().get(en).copied().unwrap_or(en)
}

/// Translate a template and fill each `{}` with the next value.
pub fn trf(en: &'static str, args: &[&dyn std::fmt::Display]) -> String {
    let t = tr(en);
    let mut out = String::with_capacity(t.len() + 16);
    let mut it = args.iter();
    let mut rest = t;
    while let Some(p) = rest.find("{}") {
        out.push_str(&rest[..p]);
        match it.next() {
            Some(a) => out.push_str(&a.to_string()),
            None => out.push_str("{}"),
        }
        rest = &rest[p + 2..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_values() {
        set_lang(Lang::En);
        assert_eq!(trf("{} of {}", &[&1, &"x"]), "1 of x");
    }

    /// Every `tr("…")` / `trf("…"` key in the sources must have a Vietnamese text
    /// with the same number of `{}` holes.
    #[test]
    fn every_key_has_vi() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut missing = vec![];
        let map = vi_map();
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            let name = p.file_name().unwrap().to_string_lossy().to_string();
            if !name.ends_with(".rs") || name.starts_with("i18n") {
                continue;
            }
            let src = std::fs::read_to_string(&p).unwrap();
            for marker in ["tr(\"", "trf(\""] {
                let mut rest = src.as_str();
                while let Some(i) = rest.find(marker) {
                    // skip identifiers that merely end in "tr(" (e.g. `attr(`)
                    let before = rest[..i].chars().last();
                    rest = &rest[i + marker.len()..];
                    if before.map(|c| c.is_alphanumeric() || c == '_').unwrap_or(false) {
                        continue;
                    }
                    let mut key = String::new();
                    let mut chars = rest.chars();
                    while let Some(c) = chars.next() {
                        match c {
                            '\\' => match chars.next() {
                                Some('n') => key.push('\n'),
                                Some('t') => key.push('\t'),
                                Some(o) => key.push(o),
                                None => {}
                            },
                            '"' => break,
                            c => key.push(c),
                        }
                    }
                    match map.get(key.as_str()) {
                        None => missing.push(format!("{name}: {key:?}")),
                        Some(v) if v.matches("{}").count() != key.matches("{}").count() => missing.push(format!("{name}: holes differ {key:?}")),
                        _ => {}
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "missing Vietnamese texts:\n{}", missing.join("\n"));
    }
}
