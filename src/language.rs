//! Explicit language rules. Never guess a legacy encoding from Unicode text.
use crate::{fields::Field, i18n::tr, track::Track};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, SeekFrom};
use unicode_normalization::{char::is_combining_mark, UnicodeNormalization};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
enum Encoding {
    #[default]
    Unicode,
    Vni,
    Tcvn,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Rules {
    encoding: Encoding,
    raw: bool,
    plain: bool,
    spaces: [bool; 4],
    punctuation: [bool; 4],
    split: [bool; 4],
    exceptions: String,
    versions: bool,
    suffix: String,
    profile: usize,
    dictionaries: [String; 4],
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            encoding: Encoding::Unicode,
            raw: false,
            plain: false,
            spaces: [true; 4],
            punctuation: [true; 4],
            split: [false; 4],
            exceptions: "Earth, Wind & Fire".into(),
            versions: false,
            suffix: String::new(),
            profile: 0,
            dictionaries: Default::default(),
        }
    }
}

// Vietnamese code points grouped by vowel, then tone. Longest sequence first.
// Character mapping reference: https://github.com/anhskohbo/u-convert
fn decode(input: &str, vni: bool) -> Result<String, String> {
    if input.contains(['?', '�']) {
        return Err(tr("Lost characters cannot be recovered. Check the original bytes.").into());
    }
    const ROWS: [(&str, &str, &str); 13] = [
        ("áàảãạ", "aùaøaûaõaï", "¸µ¶·¹"),
        ("ăắằẳẵặ", "aêaéaèaúaüaë", "¨¾»¼½Æ"),
        ("âấầẩẫậ", "aâaáaàaåaãaä", "©ÊÇÈÉË"),
        ("éèẻẽẹ", "eùeøeûeõeï", "ÐÌÎÏÑ"),
        ("êếềểễệ", "eâeáeàeåeãeä", "ªÕÒÓÔÖ"),
        ("íìỉĩị", "íìæóò", "Ý×ØÜÞ"),
        ("óòỏõọ", "oùoøoûoõoï", "ãßáâä"),
        ("ôốồổỗộ", "oâoáoàoåoãoä", "«èåæçé"),
        ("ơớờởỡợ", "ôôùôøôûôõôï", "¬íêëìî"),
        ("úùủũụ", "uùuøuûuõuï", "óïñòô"),
        ("ưứừửữự", "ööùöøöûöõöï", "\u{ad}øõö÷ù"),
        ("ýỳỷỹỵ", "yùyøyûyõî", "ýúûüþ"),
        ("đ", "ñ", "®"),
    ];
    static TABLE: std::sync::OnceLock<[std::collections::HashMap<(char, Option<char>), char>; 2]> =
        std::sync::OnceLock::new();
    let table = &TABLE.get_or_init(|| {
        let mut maps = [
            std::collections::HashMap::new(),
            std::collections::HashMap::new(),
        ];
        for ((letters, code, abc), upper) in ROWS.into_iter().zip("A¡¢E£IO¤¥U¦Y§".chars()) {
            let mut seq = code.chars();
            for (c, b) in letters.chars().zip(abc.chars()) {
                let a = seq.next().unwrap();
                let next = if "aeouy".contains(a) || ("ôö".contains(a) && !"ơư".contains(c)) {
                    seq.next()
                } else {
                    None
                };
                let cap = |x: char| x.to_uppercase().next().unwrap();
                maps[0].insert((a, next), c);
                maps[0].insert((cap(a), next.map(cap)), cap(c));
                maps[1].insert((b, None), c);
                maps[1].insert((upper, (!"ăâêôơưđ".contains(c)).then_some(b)), cap(c));
            }
        }
        maps
    })[usize::from(!vni)];
    let mut it = input.chars().peekable();
    let mut out = String::new();
    while let Some(c) = it.next() {
        if let Some(ch) = it.peek().and_then(|&n| table.get(&(c, Some(n)))) {
            out.push(*ch);
            it.next();
        } else {
            out.push(*table.get(&(c, None)).unwrap_or(&c))
        }
    }
    Ok(out)
}
fn raw_field(t: &Track, f: Option<Field>) -> Result<String, String> {
    let bad = || tr("Original ID3v1 bytes unavailable for this field").to_string();
    let mut file = std::fs::File::open(&t.path).map_err(|_| bad())?;
    let mut buf = [0; 128];
    file.seek(SeekFrom::End(-128))
        .and_then(|_| file.read_exact(&mut buf))
        .map_err(|_| bad())?;
    if &buf[..3] != b"TAG" || !matches!(crate::track::short_ape(&mut file), Ok(None)) {
        return Err(bad());
    }
    let range = match f {
        Some(Field::Title) => 3..33,
        Some(Field::Artist) => 33..63,
        Some(Field::Album) => 63..93,
        Some(Field::Comment) => 97..127,
        _ => return Err(bad()),
    };
    let s: String = buf[range]
        .iter()
        .take_while(|&&b| b != 0)
        .map(|&b| char::from(b))
        .collect();
    if s.trim().is_empty() {
        return Err(bad());
    }
    Ok(s.trim_end().into())
}
fn plain(s: &str) -> String {
    let mut latin = false;
    s.nfd()
        .filter_map(|c| {
            if is_combining_mark(c) {
                return (!latin).then_some(c);
            }
            latin = c.is_ascii_alphabetic();
            Some(match c {
                'Đ' => 'D',
                'đ' => 'd',
                _ => c,
            })
        })
        .nfc()
        .collect()
}
const SEP: [&str; 4] = ["ft.", "feat.", "x", "&"];
fn version(s: &str) -> Option<&'static str> {
    ["Remix", "Cover", "Live", "Karaoke", "Beat"]
        .into_iter()
        .find(|v| {
            s.split(|c: char| !c.is_alphanumeric())
                .any(|w| v.eq_ignore_ascii_case(w))
        })
}
impl Rules {
    pub fn apply(&self, t: &Track, f: Option<Field>, input: &str) -> Result<String, String> {
        let mut s = if self.encoding == Encoding::Unicode {
            input.into()
        } else {
            let source = if self.raw {
                raw_field(t, f)?
            } else {
                input.into()
            };
            decode(&source, self.encoding == Encoding::Vni)?
        };
        if s.len() > 65536 {
            return Err(tr("Result exceeds 64 KiB").into());
        }
        s = s.nfc().collect();
        if self.profile >= 4 {
            return Err(tr("Invalid language profile").into());
        }
        if self.spaces[self.profile] {
            s = s.split_whitespace().collect::<Vec<_>>().join(" ")
        }
        if self.punctuation[self.profile] {
            if self.profile == 0 || self.profile == 3 {
                s = s
                    .replace(['‘', '’'], "'")
                    .replace(['“', '”'], "\"")
                    .replace(['–', '—'], "-");
            }
            let marks = match self.profile {
                1 => "，。！？：；、",
                2 => "、。！？",
                _ => ",.!:;?",
            };
            let mut clean = String::new();
            for c in s.chars() {
                if marks.contains(c) {
                    while clean.ends_with(' ') {
                        clean.pop();
                    }
                }
                clean.push(c)
            }
            s = clean;
        }
        if !self.suffix.trim().is_empty() {
            if let Some(rest) = s.strip_suffix(&self.suffix) {
                s = rest.trim_end().into()
            }
        }
        if s.is_empty() && !input.is_empty() {
            return Err(tr("The name is empty").into());
        }
        let dict = self
            .dictionaries
            .get(self.profile)
            .ok_or_else(|| tr("Invalid language profile").to_string())?;
        let correct = |name: &str| -> String {
            if !dict.trim().is_empty() {
                let key = name.to_lowercase();
                for line in dict.lines() {
                    let (from, to) = line.split_once('=').unwrap_or((line, line));
                    if !to.trim().is_empty()
                        && (from.trim().to_lowercase() == key
                            || (self.profile == 0
                                && name.is_ascii()
                                && plain(from.trim()).to_lowercase() == key))
                    {
                        return to.trim().nfc().collect();
                    }
                }
            }
            name.into()
        };
        if f == Some(Field::Artist) && self.split.iter().any(|x| *x) {
            let mut names = vec![];
            let mut size = 0;
            for group in s.split(';') {
                let mut remaining = group.trim();
                while !remaining.is_empty() {
                    let protected = self
                        .exceptions
                        .lines()
                        .map(str::trim)
                        .filter(|n| {
                            !n.is_empty()
                                && remaining
                                    .get(..n.len())
                                    .is_some_and(|p| p.to_lowercase() == n.to_lowercase())
                        })
                        .map(str::len)
                        .max()
                        .unwrap_or(0);
                    let boundary = remaining
                        .char_indices()
                        .skip_while(|(i, _)| *i < protected)
                        .find_map(|(i, c)| {
                            if c != ' ' {
                                return None;
                            }
                            SEP.iter().zip(self.split).find_map(|(sep, on)| {
                                let end = i + sep.len() + 2;
                                (on && remaining
                                    .get(i..end)?
                                    .eq_ignore_ascii_case(&format!(" {sep} ")))
                                .then_some((i, end))
                            })
                        });
                    let (part, next) = if let Some((i, j)) = boundary {
                        (&remaining[..i], &remaining[j..])
                    } else {
                        (remaining, "")
                    };
                    let corrected = correct(part.trim());
                    size += corrected.len();
                    if size > 65536 {
                        return Err(tr("Result exceeds 64 KiB").into());
                    }
                    names.push(corrected);
                    remaining = next.trim();
                }
            }
            if !names.is_empty() {
                s = names.join("; ");
            }
        } else {
            s = correct(&s)
        }
        if f.is_none() && self.plain {
            s = plain(&s)
        }
        if s.len() > 65536 {
            return Err(tr("Result exceeds 64 KiB").into());
        }
        Ok(s)
    }
    pub fn classification(&self, t: &Track, f: Option<Field>) -> Option<String> {
        if !self.versions || f != Some(Field::Title) || !t.get(Field::Grouping).is_empty() {
            return None;
        }
        version(t.get(Field::Title)).map(String::from)
    }
    pub fn ui(&mut self, ui: &mut Ui, f: Option<Field>) {
        ui.horizontal_wrapped(|ui| {
            for (v, label) in [
                (Encoding::Unicode, "Unicode NFC"),
                (Encoding::Vni, "VNI Windows"),
                (Encoding::Tcvn, "TCVN3"),
            ] {
                ui.selectable_value(&mut self.encoding, v, label);
            }
            if self.encoding != Encoding::Unicode {
                ui.checkbox(&mut self.raw, tr("Read original ID3v1 bytes"));
                if !self.raw {
                    ui.small(tr("Decode displayed text"));
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            self.profile = self.profile.min(3);
            ui.checkbox(&mut self.spaces[self.profile], tr("Normalize spaces"));
            ui.checkbox(
                &mut self.punctuation[self.profile],
                tr("Normalize punctuation"),
            );
            if f.is_none() {
                ui.checkbox(&mut self.plain, tr("Remove accents from file name"));
            }
            if f == Some(Field::Title) {
                ui.checkbox(&mut self.versions, tr("Classify version in empty Grouping"));
            }
        });
        if f == Some(Field::Artist) {
            ui.horizontal_wrapped(|ui| {
                ui.label(tr("Split artists"));
                for (sep, v) in SEP.iter().zip(&mut self.split) {
                    ui.checkbox(v, *sep);
                }
            });
            ui.label(tr("Group exceptions, one per line"));
            ui.add(egui::TextEdit::multiline(&mut self.exceptions).desired_rows(1));
        }
        ui.add(
            egui::TextEdit::singleline(&mut self.suffix).hint_text(tr("Exact suffix to remove")),
        );
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Việt", "中文", "日本語", "한국어"].iter().enumerate() {
                ui.selectable_value(&mut self.profile, i, *name);
            }
        });
        if let Some(d) = self.dictionaries.get_mut(self.profile) {
            ui.label(tr("Dictionary, one name or original=correction per line"));
            ui.add(egui::TextEdit::multiline(d).desired_rows(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::{app_for, fixture};
    #[test]
    fn legacy_text_and_bytes() {
        assert_eq!(decode("Ñöôøng Veà", true).unwrap(), "Đường Về");
        assert_eq!(decode("§\u{ad}êng VÒ", false).unwrap(), "Đường Về");
        assert_eq!(decode("Tieáng Vieät", true).unwrap(), "Tiếng Việt");
        assert_eq!(decode("TiÕng ViÖt", false).unwrap(), "Tiếng Việt");
        assert!(decode("Vi?t", false).is_err());
        let tmp = tempfile::tempdir().unwrap();
        let mut t = Track::default();
        t.path = tmp.path().join("legacy.mp3");
        let mut tag = [0u8; 128];
        tag[..3].copy_from_slice(b"TAG");
        for (i, c) in "Tieáng Vieät".chars().enumerate() {
            tag[3 + i] = c as u8;
        }
        std::fs::write(&t.path, tag).unwrap();
        let mut r = Rules::default();
        r.raw = true;
        r.encoding = Encoding::Vni;
        assert_eq!(
            r.apply(&t, Some(Field::Title), "???").unwrap(),
            "Tiếng Việt"
        );
        assert!(r.apply(&t, None, "???").is_err());
    }
    #[test]
    fn a_short_ape_tag_has_no_id3v1_bytes() {
        let tmp = tempfile::tempdir().unwrap();
        let t = Track { path: crate::audit9::with_short_ape(tmp.path(), "mp3"), ..Default::default() };
        let r = Rules { raw: true, encoding: Encoding::Vni, ..Default::default() };
        let e = r.apply(&t, Some(Field::Title), "x").unwrap_err();
        assert_eq!(e, tr("Original ID3v1 bytes unavailable for this field"));
    }
    #[test]
    fn nfc_dictionary_and_profiles() {
        let t = Track::default();
        let mut r = Rules::default();
        r.plain = true;
        let run = |s: &str| r.apply(&t, Some(Field::Title), s).unwrap();
        let a = run("  Đường   Về  !");
        assert_eq!(a, "Đường Về!");
        assert_eq!(run(&a), a);
        assert_eq!(run("son tung mtp"), "son tung mtp");
        assert_eq!(r.apply(&t, None, "Đường Về").unwrap(), "Duong Ve");
        r.dictionaries[0] = "Sơn Tùng MTP".into();
        assert_eq!(
            r.apply(&t, Some(Field::Artist), "son tung mtp").unwrap(),
            "Sơn Tùng MTP"
        );
        for (i, s) in [(1, "周杰倫"), (2, "がくと"), (3, "아이유")] {
            r.profile = i;
            assert_eq!(r.apply(&t, None, s).unwrap(), s);
            r.dictionaries[i] = format!("alias={s}");
            assert_eq!(r.apply(&t, Some(Field::Artist), "alias").unwrap(), s);
        }
    }
    #[test]
    fn artists_exceptions_versions_and_suffix() {
        let mut t = Track::default();
        let mut r = Rules::default();
        r.split = [true; 4];
        r.versions = true;
        assert_eq!(
            r.apply(
                &t,
                Some(Field::Artist),
                "A feat. B x Earth, Wind & Fire ft. C & D"
            )
            .unwrap(),
            "A; B; Earth, Wind & Fire; C; D"
        );
        r.split[1] = false;
        assert_eq!(
            r.apply(&t, Some(Field::Artist), "A feat. B").unwrap(),
            "A feat. B"
        );
        for v in ["Remix", "Cover", "Live", "Karaoke", "Beat"] {
            t.set(Field::Title, format!("Tên bài ({v})"));
            assert_eq!(r.classification(&t, Some(Field::Title)).unwrap(), v);
        }
        r.suffix = " [Promo]".into();
        assert_eq!(
            r.apply(&t, Some(Field::Title), "Tên bài (Live) [Promo]")
                .unwrap(),
            "Tên bài (Live)"
        );
        assert_eq!(
            r.apply(&t, Some(Field::Title), "Tên bài [Other]").unwrap(),
            "Tên bài [Other]"
        );
    }
    #[test]
    fn parsed_artists_and_live_round_trip() {
        let tmp = tempfile::tempdir().unwrap();
        let path = fixture(tmp.path(), "A feat. B - Tên bài (Live)", "mp3");
        let mut app = app_for(std::slice::from_ref(&path));
        let parsed = crate::text::parse_file_name("%1 - %2", &app.tracks[0], false).unwrap();
        app.save_changes(0, parsed.into_iter().collect()).unwrap();
        app.language_action();
        let a = app.dlg.actions.take().unwrap().list.pop().unwrap();
        let mut json = serde_json::to_value(a).unwrap();
        json["steps"][0]["language"]["versions"] = true.into();
        let mut artist = json["steps"][0].clone();
        artist["field"] = "Artist".into();
        artist["language"]["split"][1] = true.into();
        json["steps"].as_array_mut().unwrap().push(artist);
        app.preview_action(serde_json::from_value(json).unwrap(), vec![0], true);
        let plan = app.action_plan.take().unwrap();
        app.apply_action(plan).unwrap();
        let saved = crate::track::read_track(&path);
        assert_eq!(saved.get(Field::Artist), "A; B");
        assert_eq!(saved.get(Field::Title), "Tên bài (Live)");
        assert_eq!(saved.get(Field::Grouping), "Live");
    }
    #[test]
    fn collision_after_accent_removal() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = [
            fixture(tmp.path(), "Đường Về", "mp3"),
            fixture(tmp.path(), "Duong Ve", "mp3"),
        ];
        let mut app = app_for(&paths);
        app.language_action();
        let a = app.dlg.actions.take().unwrap().list.pop().unwrap();
        let mut json = serde_json::to_value(a).unwrap();
        json["steps"][0]["field"] = serde_json::Value::Null;
        json["steps"][0]["language"]["plain"] = true.into();
        app.preview_action(serde_json::from_value(json).unwrap(), vec![0, 1], true);
        assert!(app.action_plan.is_none() && app.dlg.message.is_some());
        assert!(paths.iter().all(|p| p.exists()));
    }
}
