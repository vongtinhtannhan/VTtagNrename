//! A local, UTF-8, timed lyrics editor. Never edits the audio tag.
use crate::{
    app::App,
    i18n::{tr, trf},
    theme,
};
use eframe::egui::{self, Context};
use std::{
    io::Read,
    path::{Path, PathBuf},
};
const LIMIT: usize = 2 << 20;
#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub path: PathBuf,
    error: String,
    dirty: bool,
    confirm: bool,
}
fn validate(input: &str) -> Result<usize, String> {
    if input.len() > LIMIT {
        return Err(tr("LRC exceeds 2 MiB").into());
    }
    let re = regex::Regex::new(r"^\[\d{1,4}:[0-5]\d(?:\.\d{1,3})?\]").unwrap();
    let meta = regex::Regex::new(
        r"(?i)^\[(?:(?:ar|al|ti|au|by|re|ve|length|lang):[^\]]*|offset:[+-]?[0-9]+)\]$",
    )
    .unwrap();
    let mut count = 0;
    for (i, line) in input.trim_start_matches('\u{feff}').lines().enumerate() {
        let mut tail = line.trim();
        if tail.is_empty() || meta.is_match(tail) {
            continue;
        }
        let mut timed = false;
        while let Some(m) = re.find(tail) {
            count += 1;
            timed = true;
            tail = tail[m.end()..].trim_start();
        }
        if !timed
            || tail
                .strip_prefix('[')
                .is_some_and(|s| s.starts_with(|c: char| c.is_ascii_digit()))
        {
            return Err(trf("Invalid LRC timestamp on line {}", &[&(i + 1)]));
        }
    }
    if count == 0 {
        return Err(tr("Add a timestamp such as [00:12.34]").into());
    }
    Ok(count)
}
fn read(path: &Path) -> Result<String, String> {
    let mut text = String::new();
    std::fs::File::open(path)
        .and_then(|f| f.take((LIMIT + 1) as u64).read_to_string(&mut text))
        .map_err(|e| e.to_string())?;
    if text.len() > LIMIT {
        return Err(tr("LRC exceeds 2 MiB").into());
    }
    Ok(text.trim_start_matches('\u{feff}').to_string())
}
impl App {
    pub fn open_lrc(&mut self) {
        let Some(&i) = self.selection_or_focus().first() else {
            return;
        };
        self.dlg.lrc = Some(Editor {
            path: self.tracks[i].path.with_extension("lrc"),
            ..Default::default()
        });
    }
    pub fn lrc_window(&mut self, ctx: &Context) {
        let Some(mut d) = self.dlg.lrc.take() else {
            return;
        };
        let mut open = true;
        egui::Window::new(tr("Timed lyrics · LRC"))
            .default_width(570.)
            .collapsible(false)
            .show(ctx, |ui| {
                ui.small(tr(
                    "UTF-8 sidecar only. Existing files and plain lyrics tags stay unchanged.",
                ));
                ui.label(d.path.display().to_string());
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!d.dirty, egui::Button::new(tr("Import LRC")))
                        .clicked()
                    {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("LRC", &["lrc"])
                            .set_directory(d.path.parent().unwrap_or(Path::new(".")))
                            .pick_file()
                        {
                            match read(&p) {
                                Ok(text) => {
                                    d.text = text;
                                    d.path = p;
                                    d.error.clear()
                                }
                                Err(e) => d.error = e,
                            }
                        }
                    }
                    if ui.button(tr("Add timestamp")).clicked() {
                        if !d.text.is_empty() && !d.text.ends_with('\n') {
                            d.text.push('\n')
                        }
                        d.text.push_str("[00:00.00] ");
                        d.dirty = true;
                    }
                });
                egui::ScrollArea::vertical()
                    .max_height(350.)
                    .show(ui, |ui| {
                        if ui
                            .add(
                                egui::TextEdit::multiline(&mut d.text)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(14)
                                    .hint_text("[00:12.34][01:45.67] …"),
                            )
                            .changed()
                        {
                            d.dirty = true;
                            d.error.clear();
                        }
                    });
                let check = validate(&d.text);
                match &check {
                    Ok(n) => {
                        ui.label(trf("{} timestamps", &[n]));
                    }
                    Err(e) => {
                        ui.colored_label(theme::pal(ui).warn, e);
                    }
                }
                if !d.error.is_empty() {
                    ui.colored_label(theme::pal(ui).err, &d.error);
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(check.is_ok(), theme::primary(ui, tr("Export LRC...")))
                        .clicked()
                    {
                        if let Some(p) = rfd::FileDialog::new()
                            .add_filter("LRC", &["lrc"])
                            .set_directory(d.path.parent().unwrap_or(Path::new(".")))
                            .set_file_name(d.path.file_name().unwrap_or_default().to_string_lossy())
                            .save_file()
                        {
                            let dest = p.with_extension("lrc");
                            match crate::file_ops::write_new(&dest, d.text.as_bytes()) {
                                Ok(()) => {
                                    d.path = dest;
                                    d.dirty = false;
                                    d.confirm = false;
                                    d.error.clear();
                                    self.status = d.path.display().to_string()
                                }
                                Err(e) => d.error = e,
                            }
                        }
                    }
                    if ui.button(tr("Close")).clicked() {
                        if d.dirty {
                            d.confirm = true
                        } else {
                            open = false
                        }
                    }
                    if d.confirm && ui.add(theme::danger(ui, tr("Discard LRC edits"))).clicked() {
                        open = false
                    }
                });
            });
        if open {
            self.dlg.lrc = Some(d)
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let p = tmp.path().join("Mưa.lrc");
        let data = "[ar:Đan]\r\n[00:01.23][02:34.567] Mưa 🌧";
        assert_eq!(validate(data), Ok(2));
        crate::file_ops::write_new(&p, data.as_bytes()).unwrap();
        assert!(crate::file_ops::write_new(&p, b"").is_err());
        assert_eq!(read(&p).unwrap(), data);
        for s in ["[00:60]bad", "[00:01][01:99]bad", "plain", "[offset:0]"] {
            assert!(validate(s).is_err())
        }
    }
}
