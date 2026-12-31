//! Text rules: case conversion, rename masks, reading tags out of file names,
//! word replacements, filters and track-number formats.

use crate::fields::Field;
use crate::track::Track;
use serde::{Deserialize, Serialize};

pub const DEFAULT_CAPITALIZE_SYMBOLS: &str = "_ ()[]-{}\"&#.1234567890\\/";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum CaseMode {
    Lower,
    Upper,
    #[default]
    CapitalizeEachWord,
    CapitalizeFirstWord,
}

impl CaseMode {
    pub const ALL: [CaseMode; 4] = [CaseMode::Lower, CaseMode::Upper, CaseMode::CapitalizeEachWord, CaseMode::CapitalizeFirstWord];
    pub fn label(self) -> &'static str {
        match self {
            CaseMode::Lower => "lower",
            CaseMode::Upper => "UPPER",
            CaseMode::CapitalizeEachWord => "Capitalize First Letter",
            CaseMode::CapitalizeFirstWord => "Capitalize first word",
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct CaseRules {
    pub symbols: String,
    pub keep_case: Vec<String>,
}

pub fn apply_case(s: &str, mode: CaseMode, rules: &CaseRules) -> String {
    let out = match mode {
        CaseMode::Lower => s.to_lowercase(),
        CaseMode::Upper => s.to_uppercase(),
        CaseMode::CapitalizeEachWord => {
            let mut out = String::with_capacity(s.len());
            let mut cap_next = true;
            for ch in s.chars() {
                if cap_next {
                    out.extend(ch.to_uppercase());
                } else {
                    out.extend(ch.to_lowercase());
                }
                cap_next = rules.symbols.contains(ch);
            }
            out
        }
        CaseMode::CapitalizeFirstWord => {
            let mut out = String::with_capacity(s.len());
            let mut done = false;
            for ch in s.chars() {
                if !done && ch.is_alphabetic() {
                    out.extend(ch.to_uppercase());
                    done = true;
                } else {
                    out.extend(ch.to_lowercase());
                }
            }
            out
        }
    };
    if matches!(mode, CaseMode::CapitalizeEachWord | CaseMode::CapitalizeFirstWord) {
        keep_case_words(&out, &rules.keep_case)
    } else {
        out
    }
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '\''
}

/// Restore the exact case of listed words (whole words, any case in the text).
pub fn keep_case_words(s: &str, words: &[String]) -> String {
    let mut out = s.to_string();
    for w in words.iter().filter(|w| !w.is_empty()) {
        let mut result = String::new();
        let mut i = 0;
        while i < out.len() {
            if let Some(len)=prefix_ci(&out[i..],w) {
                let before_ok = out[..i].chars().last().map(|c| !is_word_char(c) || !w.chars().next().map(is_word_char).unwrap_or(false)).unwrap_or(true);
                let end = i + len;
                let after_ok = out[end..].chars().next().map(|c| !is_word_char(c) || !w.chars().last().map(is_word_char).unwrap_or(false)).unwrap_or(true);
                if before_ok && after_ok {
                    result.push_str(w);
                    i = end;
                    continue;
                }
            }
            let ch = out[i..].chars().next().unwrap();
            result.push(ch);
            i += ch.len_utf8();
        }
        out = result;
    }
    out
}

/// A character Windows does not allow in a file or folder name.
pub fn illegal_char(name: &str) -> Option<char> {
    name.chars().find(|&c| cfg!(windows) && (matches!(c, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/') || (c as u32) < 32))
}

/// Case-insensitive word replacements, used while renaming.
pub fn replace_words(s: &str, pairs: &[(String, String)]) -> String {
    let mut out = s.to_string();
    for (from, to) in pairs.iter().filter(|(f, _)| !f.is_empty()) {
        out = replace_ci(&out, from, to);
    }
    out
}

pub fn replace_ci(s: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return s.to_string();
    }
    let mut out=String::with_capacity(s.len());
    let mut rest=s;
    while let Some((start,len))=find_ci(rest,from) {
        out.push_str(&rest[..start]);
        out.push_str(to);
        rest=&rest[start+len..];
    }
    out.push_str(rest);
    out
}

// Always advance by bytes consumed from the original string.
fn prefix_ci(s:&str, needle:&str)->Option<usize>{
    let mut chars=s.chars();
    for b in needle.chars(){
        let a=chars.next()?;
        if a!=b && !a.to_lowercase().eq(b.to_lowercase()){return None;}
    }
    Some(s.len()-chars.as_str().len())
}
fn find_ci(s:&str,needle:&str)->Option<(usize,usize)>{
    if !needle.chars().any(char::is_alphabetic){
        return s.find(needle).map(|i|(i,needle.len()));
    }
    s.char_indices().find_map(|(i,_)|prefix_ci(&s[i..],needle).map(|len|(i,len)))
}

/// Characters Windows doesn't allow in a name are replaced.
pub fn sanitize_component(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            ':' => out.push('-'),
            '/' | '\\' => out.push('-'),
            '*' | '?' | '"' | '<' | '>' | '|' => {}
            c if (c as u32) < 32 => {}
            c => out.push(c),
        }
    }
    let t = out.trim_end_matches(['.', ' ']).trim_start();
    t.to_string()
}

pub struct MaskContext<'a> {
    pub track: &'a Track,
    pub file_number: usize,
    pub number_width: usize,
    pub remove_disc_leading_zero: bool,
}

/// Every variable a rename mask understands, longest first so `%aa` wins over a shorter one.
pub fn rename_variables() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = crate::fields::ALL.iter().filter_map(|f| f.variable()).collect();
    v.extend(crate::fields::RENAME_ONLY_VARS.iter().map(|(k, _)| *k));
    v.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    v.dedup();
    v
}

fn field_for_var(var: &str) -> Option<Field> {
    crate::fields::ALL.iter().copied().find(|f| f.variable() == Some(var))
}

pub fn track_for_name(t: &Track) -> String {
    let n = t.get(Field::Track).split('/').next().unwrap_or("").trim().to_string();
    match n.parse::<u32>() {
        Ok(v) => format!("{:02}", v),
        Err(_) => n,
    }
}

pub fn var_value(var: &str, ctx: &MaskContext) -> String {
    let t = ctx.track;
    match var {
        "%6" => track_for_name(t),
        "%#" => {
            let d = t.get(Field::Disc).split('/').next().unwrap_or("").trim().to_string();
            if ctx.remove_disc_leading_zero {
                d.trim_start_matches('0').to_string()
            } else {
                d
            }
        }
        "%7" => t.stem(),
        "%8" => format!("{:0width$}", ctx.file_number, width = ctx.number_width.max(2)),
        "%0" => {
            if t.bitrate > 0 {
                t.bitrate.to_string()
            } else {
                String::new()
            }
        }
        "%t" => t.play_time().replace(':', "."),
        "%rnd" => format!("{:06}", rand::random::<u32>() % 1_000_000),
        "%ext" => t.ext(),
        "%khz" => {
            if t.sample_rate > 0 {
                format!("{}", t.sample_rate as f64 / 1000.0)
            } else {
                String::new()
            }
        }
        "%dbit" => {
            if t.bit_depth > 0 {
                t.bit_depth.to_string()
            } else {
                String::new()
            }
        }
        "%enc" => t.encoder.clone(),
        _ => field_for_var(var).map(|f| t.get(f).to_string()).unwrap_or_default(),
    }
}

/// Expand a mask such as `%1 - %2` for one file. Values are made safe for file names.
pub fn expand_mask(mask: &str, ctx: &MaskContext, vars: &[&str]) -> String {
    expand_with(mask, vars, |v| sanitize_component(&var_value(v, ctx)))
}

/// False when the mask has variables but all of them are empty for this file:
/// the name would be only the separators, such as `-`.
pub fn mask_has_value(mask: &str, ctx: &MaskContext, vars: &[&str]) -> bool {
    let (mut any, mut filled) = (false, false);
    expand_with(mask, vars, |v| {
        any = true;
        filled |= !sanitize_component(&var_value(v, ctx)).is_empty();
        String::new()
    });
    filled || !any
}

/// Replace each variable of the mask once (values that look like variables stay as they are).
pub fn expand_with(mask: &str, vars: &[&str], mut value: impl FnMut(&str) -> String) -> String {
    let mut out = String::new();
    let mut i = 0;
    let b = mask.as_bytes();
    'outer: while i < mask.len() {
        if b[i] == b'%' {
            for v in vars {
                // `get` (not slicing): a multi-byte character right after `%` must not panic.
                if mask.get(i..i + v.len()).map(|x| x.eq_ignore_ascii_case(v)).unwrap_or(false) {
                    out.push_str(&value(v));
                    i += v.len();
                    continue 'outer;
                }
            }
        }
        let ch = mask[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Does the track have the tag data a mask needs? (Files without a tag can't be renamed.)
pub fn has_needed_data(mask: &str, t: &Track) -> bool {
    let lm = mask.to_lowercase();
    if !t.has_tag {
        // Only masks made purely of file-based variables work without a tag.
        let tag_vars = crate::fields::ALL.iter().filter_map(|f| f.variable());
        return !tag_vars.into_iter().any(|v| lm.contains(v));
    }
    true
}

pub struct RenameStyle<'a> {
    pub case: Option<CaseMode>,
    pub rules: &'a CaseRules,
    pub spaces_to_underscores: bool,
    pub replacements: &'a [(String, String)],
}

/// Turn an expanded mask into the final relative path parts (folders + file stem).
pub fn styled_name(expanded: &str, st: &RenameStyle) -> String {
    let mut s = replace_words(expanded, st.replacements);
    if let Some(c) = st.case {
        s = apply_case(&s, c, st.rules);
    }
    if st.spaces_to_underscores {
        s = s.replace(' ', "_");
    }
    // Clean every path part.
    s.split('\\')
        .map(|p| p.split('/').map(|q| q.trim().trim_end_matches('.').to_string()).collect::<Vec<_>>().join("\\"))
        .collect::<Vec<_>>()
        .join("\\")
}

#[derive(Clone, Debug)]
enum Tok {
    Lit(String),
    Var(Option<Field>),
}

fn tokenize_parse_mask(seg: &str) -> Vec<Tok> {
    let mut vars: Vec<(&str, Option<Field>)> = crate::fields::ALL.iter().filter_map(|f| f.variable().map(|v| (v, Some(*f)))).collect();
    vars.push(("%d", None));
    vars.sort_by(|a, b| b.0.len().cmp(&a.0.len()));
    let mut toks = vec![];
    let mut lit = String::new();
    let mut i = 0;
    'outer: while i < seg.len() {
        if seg.as_bytes()[i] == b'%' {
            for (v, f) in &vars {
                if seg.get(i..i + v.len()).map(|x| x.eq_ignore_ascii_case(v)).unwrap_or(false) {
                    if !lit.is_empty() {
                        toks.push(Tok::Lit(std::mem::take(&mut lit)));
                    }
                    toks.push(Tok::Var(*f));
                    i += v.len();
                    continue 'outer;
                }
            }
        }
        let ch = seg[i..].chars().next().unwrap();
        lit.push(ch);
        i += ch.len_utf8();
    }
    if !lit.is_empty() {
        toks.push(Tok::Lit(lit));
    }
    toks
}

fn match_segment(text: &str, toks: &[Tok], out: &mut Vec<(Field, String)>) -> bool {
    let mut pos = 0;
    let mut k = 0;
    while k < toks.len() {
        match &toks[k] {
            Tok::Lit(l) => {
                let Some(len)=prefix_ci(&text[pos..],l) else{return false};
                pos+=len;
            }
            Tok::Var(f) => {
                let end = match toks.get(k + 1) {
                    Some(Tok::Lit(l)) => match find_ci(&text[pos..],l).map(|(i,_)|i+pos) {
                        Some(e) => e,
                        None => return false,
                    },
                    Some(Tok::Var(_)) => {
                        // Two variables side by side: split at the first space.
                        text[pos..].find(' ').map(|e| e + pos).unwrap_or(text.len())
                    }
                    None => text.len(),
                };
                if let Some(f) = f {
                    out.push((*f, text[pos..end].trim().to_string()));
                }
                pos = end;
            }
        }
        k += 1;
    }
    pos == text.len()
}

/// Read tag values out of a file's name (and parent folders when the mask has `\`).
pub fn parse_file_name(mask: &str, t: &Track, underscores_to_spaces: bool) -> Option<Vec<(Field, String)>> {
    ParseMask::new(mask).parse(t,underscores_to_spaces)
}
pub struct ParseMask(Vec<Vec<Tok>>);
impl ParseMask {
    pub fn new(mask:&str)->Self{Self(mask.split('\\').map(tokenize_parse_mask).collect())}
    pub fn parse(&self,t:&Track,underscores_to_spaces:bool)->Option<Vec<(Field,String)>>{
    let segs=&self.0;
    let mut parts: Vec<String> = vec![t.stem()];
    let mut p = t.path.parent();
    while parts.len() < segs.len() {
        let d = p?;
        parts.insert(0, d.file_name()?.to_string_lossy().to_string());
        p = d.parent();
    }
    let mut out = vec![];
    for (toks, part) in segs.iter().zip(parts) {
        let text = if underscores_to_spaces && part.contains('_') { part.replace('_', " ") } else { part };
        if !match_segment(&text, toks, &mut out) {
            return None;
        }
    }
    Some(out)
}

}

/// Filter wildcards: `*` any text, `?` one character; case-insensitive.
pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.to_lowercase().chars().collect();
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut pi, mut ti, mut star, mut mark) = (0usize, 0usize, None::<usize>, 0usize);
    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star = Some(pi);
            mark = ti;
            pi += 1;
        } else if let Some(s) = star {
            pi = s + 1;
            mark += 1;
            ti = mark;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackFormat {
    X,
    ZeroX,
    ZeroZeroX,
    XxOfXx,
    Xx,
}

/// Reformat a track value. `total` is the number of tracks in the group (for xx/xx).
pub fn format_track(v: &str, fmt: TrackFormat, total: usize) -> String {
    let mut it = v.split('/');
    let n: Option<u32> = it.next().and_then(|s| s.trim().parse().ok());
    let tot: Option<u32> = it.next().and_then(|s| s.trim().parse().ok());
    let Some(n) = n else { return v.to_string() };
    match fmt {
        TrackFormat::X => n.to_string(),
        TrackFormat::ZeroX => format!("{:02}", n),
        TrackFormat::ZeroZeroX => format!("{:03}", n),
        TrackFormat::Xx => format!("{:02}", n),
        TrackFormat::XxOfXx => {
            let t = tot.unwrap_or(total as u32);
            format!("{:02}/{:02}", n, t)
        }
    }
}

/// "The Artist" -> "Artist, The" and back; "Name Surname" <-> "Surname, Name".
pub fn the_to_suffix(s: &str) -> String {
    let t = s.trim();
    if t.len() > 4 && t.get(..4).map(|x| x.eq_ignore_ascii_case("the ")).unwrap_or(false) {
        format!("{}, {}", t[4..].trim(), &t[..3])
    } else {
        s.to_string()
    }
}
pub fn suffix_to_the(s: &str) -> String {
    let t = s.trim();
    let lt = t.to_lowercase();
    if lt.ends_with(", the") {
        format!("{} {}", &t[t.len() - 3..], t[..t.len() - 5].trim())
    } else {
        s.to_string()
    }
}
pub fn remove_leading_the(s: &str) -> String {
    let t = s.trim_start();
    if t.len() > 4 && t.get(..4).map(|x| x.eq_ignore_ascii_case("the ")).unwrap_or(false) {
        t[4..].trim_start().to_string()
    } else {
        s.to_string()
    }
}
pub fn name_surname_to_surname_name(s: &str) -> String {
    let t = s.trim();
    if t.contains(',') {
        return s.to_string();
    }
    match t.rsplit_once(' ') {
        Some((first, last)) if !first.is_empty() => format!("{}, {}", last, first),
        _ => s.to_string(),
    }
}
pub fn surname_name_to_name_surname(s: &str) -> String {
    match s.split_once(',') {
        Some((last, first)) if !first.trim().is_empty() => format!("{} {}", first.trim(), last.trim()),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn caps() {
        let r = CaseRules { symbols: DEFAULT_CAPITALIZE_SYMBOLS.into(), keep_case: vec![".mp3".into()] };
        assert_eq!(apply_case("hello WORLD (live)", CaseMode::CapitalizeEachWord, &r), "Hello World (Live)");
        assert_eq!(apply_case("hello world", CaseMode::CapitalizeFirstWord, &r), "Hello world");
    }
    #[test]
    fn multibyte_no_panic() {
        let mut t = Track::default();
        t.path = r"C:\m\Sơn Tùng - Lạc Trôi.mp3".into();
        t.set(Field::Artist, "Sơn Tùng".into());
        let ctx = MaskContext { track: &t, file_number: 1, number_width: 2, remove_disc_leading_zero: false };
        assert_eq!(expand_mask("%1 – Bài %6ệ", &ctx, &rename_variables()), "Sơn Tùng – Bài ệ");
        assert!(parse_file_name("%1 – %2", &t, false).is_none());
        assert_eq!(the_to_suffix("日本語の歌"), "日本語の歌");
        assert_eq!(remove_leading_the("Ầầ"), "Ầầ");
        assert_eq!(the_to_suffix("The Beatles"), "Beatles, The");
    }
    #[test]
    fn wild() {
        assert!(wildcard_match("b*", "Blue"));
        assert!(wildcard_match("*ue*", "Blue sky"));
        assert!(!wildcard_match("*x", "Blue"));
    }
    #[test]
    fn parse() {
        let mut t = Track::default();
        t.path = "C:\\m\\Artist - Album\\01 Someone - Song.mp3".into();
        let r = parse_file_name("%6 %1 - %2", &t, false).unwrap();
        assert_eq!(r, vec![(Field::Track, "01".into()), (Field::Artist, "Someone".into()), (Field::Title, "Song".into())]);
        let r = parse_file_name("%1 - %3\\%6 %d - %2", &t, false).unwrap();
        assert_eq!(r[0], (Field::Artist, "Artist".into()));
        assert_eq!(r[1], (Field::Album, "Album".into()));
    }
}
