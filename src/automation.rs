use crate::{
    app::{paths_equal, App, RenameStep},
    fields::{Field, ALL},
    history::Values,
    i18n::{tr, tr_any, trf},
    review::{version, Version},
    settings::RenameAction,
    text::{self, MaskContext},
    theme, track,
};
use eframe::egui::{self, Ui};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Step {
    enabled: bool,
    field: Option<Field>,
    kind: Kind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<crate::language::Rules>,
    find: String,
    value: String,
    regex: bool,
    case: bool,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
enum Kind {
    Replace,
    Trim,
    Set,
    Mask,
    Language,
}
const LIMIT: usize = 65536;
impl Step {
    fn new(kind: Kind) -> Self {
        Self {
            enabled: true,
            field: Some(Field::Title),
            kind,
            language: (kind == Kind::Language).then(Default::default),
            find: String::new(),
            value: String::new(),
            regex: false,
            case: false,
        }
    }
    fn compile(&self) -> Result<Option<Regex>, String> {
        if !self.enabled {
            return Ok(None);
        }
        if self.kind == Kind::Language && self.language.is_none() {
            return Err(tr("Invalid language profile").into());
        }
        if self.kind == Kind::Mask && self.value.trim().is_empty() {
            return Err(tr("The name is empty").into());
        }
        if self.kind != Kind::Replace {
            return Ok(None);
        }
        if self.find.is_empty() || self.find.len() > 4096 || self.value.len() > 4096 {
            return Err(tr("Enter a search pattern. Maximum 4096 bytes per input.").into());
        }
        let pattern = if self.regex {
            self.find.clone()
        } else {
            regex::escape(&self.find)
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case)
            .size_limit(2 << 20)
            .build()
            .map(Some)
            .map_err(|e| e.to_string())
    }
    fn transform(&self, input: &str, re: Option<&Regex>) -> Result<String, String> {
        let limit = || tr("Result exceeds 64 KiB").to_string();
        if input.len() > LIMIT || self.value.len() > LIMIT {
            return Err(limit());
        }
        match self.kind {
            Kind::Trim => Ok(input.trim().to_owned()),
            Kind::Set => Ok(self.value.clone()),
            Kind::Mask | Kind::Language => unreachable!(),
            Kind::Replace => {
                let mut out = String::new();
                let mut pos = 0;
                for c in re.unwrap().captures_iter(input) {
                    let m = c.get(0).unwrap();
                    out.push_str(&input[pos..m.start()]);
                    if self.regex {
                        // Bound expansion even for repeated references to long captures.
                        let mut tail = self.value.as_str();
                        while let Some((before, after)) = tail.split_once('$') {
                            out.push_str(before);
                            if let Some(rest) = after.strip_prefix('$') {
                                out.push('$');
                                tail = rest;
                                continue;
                            }
                            let (key, rest) = if let Some((k, r)) =
                                after.strip_prefix('{').and_then(|s| s.split_once('}'))
                            {
                                (k, r)
                            } else {
                                after.split_at(
                                    after
                                        .find(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_')
                                        .unwrap_or(after.len()),
                                )
                            };
                            if key.is_empty() {
                                out.push('$')
                            } else if let Some(v) = key
                                .parse()
                                .map(|i| c.get(i))
                                .unwrap_or_else(|_: std::num::ParseIntError| c.name(key))
                            {
                                out.push_str(v.as_str())
                            }
                            if out.len() > LIMIT {
                                return Err(limit());
                            }
                            tail = rest;
                        }
                        out.push_str(tail);
                    } else {
                        out.push_str(&self.value)
                    }
                    if out.len() > LIMIT {
                        return Err(limit());
                    }
                    pos = m.end();
                }
                out.push_str(&input[pos..]);
                if out.len() > LIMIT {
                    return Err(limit());
                }
                Ok(out)
            }
        }
    }
}
#[derive(Serialize, Deserialize)]
struct Bundle {
    version: u32,
    action: RenameAction,
}
pub fn validate(list: &[RenameAction]) -> Result<(), String> {
    for a in list {
        for (k, s) in a.steps.iter().enumerate() {
            s.compile()
                .map_err(|e| trf("Step {} · {}", &[&(k + 1), &e]))?;
        }
    }
    Ok(())
}
fn parse(data: &[u8]) -> Result<RenameAction, String> {
    if data.len() > 1048576 {
        return Err(tr("Result exceeds 1 MiB").into());
    }
    let b: Bundle = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    if b.version != 1 || b.action.steps.len() > 128 {
        return Err(tr("Unsupported action version or too many steps").into());
    }
    for s in &b.action.steps {
        s.compile()?;
    }
    Ok(b.action)
}
struct Row {
    i: usize,
    source: PathBuf,
    v: Option<Version>,
    values: Values,
    dest: PathBuf,
}
pub struct Plan {
    pub editor: Option<crate::dialogs::ActionsDlg>,
    rows: Vec<Row>,
    folders: BTreeMap<PathBuf, PathBuf>,
    name: String,
    steps: Vec<usize>,
    tags: Vec<usize>,
    names: Vec<usize>,
}
fn leaving(rows: &[Row]) -> HashSet<String> {
    rows.iter()
        .filter(|r| r.source != r.dest)
        .map(|r| r.source.to_string_lossy().to_lowercase())
        .collect()
}
fn check_name(s: &str) -> Result<String, String> {
    let name = text::sanitize_component(s);
    if name.is_empty() || name == "." || name == ".." || name.encode_utf16().count() > 255 {
        return Err(tr("Invalid file or folder name").into());
    }
    Ok(name)
}
/// `leaving`: files that get another name in the same command, so their names become free.
fn reserve(
    src: &PathBuf,
    dest: &PathBuf,
    seen: &mut HashSet<String>,
    leaving: &HashSet<String>,
) -> Result<(), String> {
    let key = dest.to_string_lossy().to_lowercase();
    if (dest.exists() && !paths_equal(src, dest) && !leaving.contains(&key)) || !seen.insert(key)
    {
        return Err(format!(
            "{} · {}",
            dest.display(),
            tr("A file with this name already exists")
        ));
    }
    Ok(())
}
impl App {
    fn simulate(
        &self,
        a: &RenameAction,
        files: &[usize],
        allow_folder: bool,
    ) -> Result<Plan, String> {
        if files.is_empty() {
            return Err(tr("Select files first").into());
        }
        let mut steps = a.steps.clone();
        if a.use_file_mask && !a.file_mask.is_empty() {
            let mut s = Step::new(Kind::Mask);
            s.value = a.file_mask.clone();
            steps.push(s)
        }
        let mut rules = vec![];
        for (k, s) in steps.iter().enumerate().filter(|(_, s)| s.enabled) {
            rules.push((
                k + 1,
                s,
                s.compile()
                    .map_err(|e| trf("Step {} · {}", &[&(k + 1), &e]))?,
            ));
        }
        let folder_mask = allow_folder && a.use_folder_mask && !a.folder_mask.is_empty();
        let mut plan = Plan {
            editor: None,
            rows: vec![],
            folders: BTreeMap::new(),
            name: a.name.clone(),
            steps: rules.iter().map(|r| r.0).collect(),
            tags: rules
                .iter()
                .filter(|r| r.1.kind != Kind::Mask && r.1.field.is_some())
                .map(|r| r.0)
                .collect(),
            names: rules
                .iter()
                .filter(|r| r.1.kind == Kind::Mask || r.1.field.is_none())
                .map(|r| r.0)
                .collect(),
        };
        if folder_mask {
            plan.steps.push(steps.len() + 1)
        }
        let mut seen = HashSet::new();
        let mut dirs = HashSet::new();
        let vars = text::rename_variables();
        let case = self.s.case_rules();
        let opts = self.s.save_opts();
        for (n, &i) in files.iter().enumerate() {
            let orig = &self.tracks[i];
            let mut t = orig.clone();
            let mut values = Values::new();
            let expand = |mask: &str, t: &track::Track, folder: bool| -> Result<String, String> {
                let ctx = MaskContext {
                    track: t,
                    file_number: if folder { 1 } else { n + 1 },
                    number_width: if folder {
                        2
                    } else {
                        files.len().to_string().len()
                    },
                    remove_disc_leading_zero: self.s.remove_disc_leading_zero,
                };
                if !text::has_needed_data(mask, t) || !text::mask_has_value(mask, &ctx, &vars) {
                    return Err(trf("{}: files have no tag data", &[&orig.file_name()]));
                }
                let style = self.style(
                    (!folder && self.s.rename_case).then_some(self.s.rename_case_mode),
                    &case,
                    a.spaces_to_underscores,
                );
                check_name(
                    &text::styled_name(
                        &text::expand_mask(&mask.replace('\\', " "), &ctx, &vars),
                        &style,
                    )
                    .replace('\\', " "),
                )
            };
            for &(k, s, ref re) in &rules {
                let err = |e: String| {
                    trf(
                        "Step {} · {}",
                        &[&k, &format!("{} · {}", orig.file_name(), e)],
                    )
                };
                if let Some(f) = s.field.filter(|_| s.kind != Kind::Mask) {
                    let v = if s.kind == Kind::Language {
                        s.language.as_ref().unwrap().apply(&t, Some(f), t.get(f))
                    } else {
                        s.transform(t.get(f), re.as_ref())
                    }
                    .map_err(err)?;
                    if v != t.get(f) {
                        let mut change = Values::from([(f, v)]);
                        track::apply_save_rules(&mut change, &t, &opts);
                        for (f, v) in change {
                            t.set(f, v.clone());
                            values.insert(f, v);
                        }
                    }
                } else {
                    let stem = if s.kind == Kind::Mask {
                        expand(&s.value, &t, false)
                    } else {
                        if s.kind == Kind::Language {
                            s.language.as_ref().unwrap().apply(&t, None, &t.stem())
                        } else {
                            s.transform(&t.stem(), re.as_ref())
                        }
                        .and_then(|v| check_name(&v))
                    }
                    .map_err(err)?;
                    t.path.set_file_name(format!("{}.{}", stem, orig.ext()));
                }
                if s.kind == Kind::Language {
                    if let Some(v) = s.language.as_ref().unwrap().classification(&t, s.field) {
                        t.set(Field::Grouping, v.clone());
                        values.insert(Field::Grouping, v);
                    }
                }
            }
            values.retain(|f, v| orig.get(*f) != v);
            if folder_mask && !plan.folders.contains_key(&orig.folder()) {
                let src = orig.folder();
                let dest = src.with_file_name(expand(&a.folder_mask, &t, true)?);
                reserve(&src, &dest, &mut dirs, &HashSet::new())
                    .map_err(|e| trf("Step {} · {}", &[&(steps.len() + 1), &e]))?;
                plan.folders.insert(src, dest);
            }
            if self.s.long_name_warning && t.path.to_string_lossy().encode_utf16().count() > 259 {
                return Err(tr("the new name is longer than 259 characters").into());
            }
            plan.rows.push(Row {
                i,
                source: orig.path.clone(),
                v: orig.version.clone(),
                values,
                dest: t.path,
            });
        }
        let leaving = leaving(&plan.rows);
        for r in &plan.rows {
            reserve(&r.source, &r.dest, &mut seen, &leaving)
                .map_err(|e| trf("Step {} · {}", &[&format!("{:?}", plan.names), &e]))?;
        }
        plan.folders.retain(|a, b| a != b);
        Ok(plan)
    }
    pub fn preview_action(&mut self, a: RenameAction, files: Vec<usize>, folder: bool) {
        if !self.insp.dirty.is_empty() {
            self.dlg.message = Some(tr("Save or discard pending edits first.").into());
            return;
        }
        match self.simulate(&a, &files, folder) {
            Ok(p) => self.action_plan = Some(p),
            Err(e) => self.dlg.message = Some(e),
        }
    }
    pub(crate) fn apply_action(&mut self, p: Plan) -> Result<(), String> {
        let failure = |steps: &[usize], done: &[usize], error: String| {
            format!(
                "{}\n{}",
                trf("Step {} · {}", &[&format!("{:?}", steps), &error]),
                trf("Completed steps: {}", &[&format!("{:?}", done)])
            )
        };
        let mut done = vec![];
        let mut targets = HashSet::new();
        let stale = || tr("File changed since review. Compare again.").to_string();
        for (src, dest) in &p.folders {
            reserve(src, dest, &mut targets, &HashSet::new())?;
        }
        let leaving = leaving(&p.rows);
        for r in &p.rows {
            reserve(&r.source, &r.dest, &mut targets, &leaving)?;
            if r.v.is_none()
                || self.tracks.get(r.i).is_none_or(|t| t.path != r.source)
                || version(&r.source) != r.v
            {
                return Err(format!("{} · {}", r.source.display(), stale()));
            }
        }
        self.progress_init(p.name.clone(), String::new(), p.rows.len());
        let mut moves = vec![];
        for (n, r) in p.rows.iter().enumerate() {
            if self.progress_cancelled() {
                return Err(tr("Cancelled").into());
            }
            self.progress_file(self.tracks[r.i].file_name());
            if !r.values.is_empty() {
                self.save_approved(r.i, r.values.clone(), None, r.v.as_ref())
                    .map_err(|e| {
                        self.progress_result(Some(false));
                        failure(&p.tags, &done, format!("{n}/{} · {e}", p.rows.len()))
                    })?
            }
            self.progress_result(Some(true));
            if r.source != r.dest {
                moves.push(RenameStep {
                    file: r.i,
                    requested: Some(r.dest.clone()),
                    target: Ok(Some(r.dest.clone())),
                })
            }
        }
        done.extend_from_slice(&p.tags);
        if !moves.is_empty() {
            for m in &moves {
                let t = &self.tracks[m.file];
                if t.version.is_none() || version(&t.path) != t.version {
                    return Err(stale());
                }
            }
            self.do_rename(moves);
            if p.rows.iter().any(|r| self.tracks[r.i].path != r.dest) {
                return Err(failure(
                    &p.names,
                    &done,
                    self.dlg
                        .message
                        .take()
                        .unwrap_or_else(|| tr("Cancelled").into()),
                ));
            }
        }
        done.extend_from_slice(&p.names);
        let undo_key = rand::random();
        for (src, dest) in p.folders.into_iter().rev() {
            if self.progress_cancelled() {
                return Err(tr("Cancelled").into());
            }
            self.logged("rename", &src, Some(&dest), || {
                crate::file_ops::rename_new(&src, &dest)
            })
            .map_err(|e| failure(&p.steps[done.len()..], &done, e.to_string()))?;
            self.renamed_folder(&src, &dest, undo_key);
            self.refresh_tree();
        }
        self.status = trf("Completed steps: {}", &[&format!("{:?}", p.steps)]);
        Ok(())
    }
    pub fn language_action(&mut self) {
        self.find_replace();
        let a = self.dlg.actions.as_mut().unwrap().list.last_mut().unwrap();
        a.name = tr("Language rules...").into();
        a.steps = vec![Step::new(Kind::Language)];
    }
    pub fn find_replace(&mut self) {
        self.cmd_actions();
        let d = self.dlg.actions.as_mut().unwrap();
        d.sel = Some(d.list.len());
        d.list.push(RenameAction {
            name: tr("Find and replace...").into(),
            steps: vec![Step::new(Kind::Replace)],
            file_mask: String::new(),
            folder_mask: String::new(),
            use_file_mask: false,
            use_folder_mask: false,
            spaces_to_underscores: false,
        });
    }
    pub fn action_window(&mut self, ctx: &egui::Context) {
        let Some(p) = self.action_plan.take() else {
            return;
        };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(tr("Action preview"))
            .open(&mut open)
            .default_width(640.)
            .show(ctx, |ui| {
                ui.heading(&p.name);
                ui.label(trf("Steps: {}", &[&format!("{:?}", p.steps)]));
                egui::ScrollArea::vertical()
                    .max_height(410.)
                    .show(ui, |ui| {
                        for r in &p.rows {
                            ui.strong(r.source.display().to_string());
                            for (f, v) in &r.values {
                                ui.label(format!(
                                    "{} · {} → {}",
                                    tr_any(f.label()),
                                    self.tracks[r.i].get(*f),
                                    v
                                ));
                            }
                            if r.dest != r.source {
                                ui.label(format!("→ {}", r.dest.display()));
                            }
                            ui.separator();
                        }
                        for (src, dest) in &p.folders {
                            ui.label(format!("{} → {}", src.display(), dest.display()));
                        }
                    });
                ui.horizontal(|ui| {
                    apply = theme::add_primary_enabled(ui, !p.steps.is_empty(), tr("Apply"))
                        .clicked();
                    cancel = ui.button(tr("Cancel")).clicked();
                });
            });
        if apply {
            self.file_job = Some(Box::new(move |app| {
                if let Err(e) = app.apply_action(p) {
                    app.dlg.message = Some(e)
                }
            }))
        } else if open && !cancel {
            self.action_plan = Some(p)
        } else {
            self.dlg.actions = p.editor;
        }
    }
}
pub fn edit_steps(ui: &mut Ui, a: &mut RenameAction) {
    let mut op = None;
    egui::ScrollArea::vertical()
        .max_height((ui.ctx().content_rect().height() - 455.).clamp(150., 320.))
        .show(ui, |ui| {
            let len = a.steps.len();
            for (k, s) in a.steps.iter_mut().enumerate() {
                ui.push_id(k, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let title = match s.kind {
                            Kind::Replace => tr("Replace"),
                            Kind::Set => tr("Set value"),
                            Kind::Trim => tr("Trim"),
                            Kind::Language => tr("Language rules"),
                            Kind::Mask => tr("File name mask:"),
                        };
                        ui.checkbox(&mut s.enabled, format!("{}. {}", k + 1, title));
                        if s.kind != Kind::Mask {
                            egui::ComboBox::from_id_salt("field")
                                .selected_text(
                                    s.field
                                        .map(|f| tr_any(f.label()))
                                        .unwrap_or(tr("File stem")),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut s.field, None, tr("File stem"));
                                    for &f in ALL {
                                        ui.selectable_value(
                                            &mut s.field,
                                            Some(f),
                                            tr_any(f.label()),
                                        );
                                    }
                                });
                        }
                        for (id, label, enabled) in [
                            (0, "↑", k > 0),
                            (1, "↓", k + 1 < len),
                            (2, tr("Duplicate"), len < 128),
                            (3, "×", true),
                        ] {
                            if ui.add_enabled(enabled, egui::Button::new(label)).clicked() {
                                op = Some((k, id))
                            }
                        }
                    });
                    if s.kind == Kind::Replace {
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut s.regex, "Regex");
                            ui.checkbox(&mut s.case, tr("Case sensitive"));
                        });
                        ui.add(egui::TextEdit::singleline(&mut s.find).hint_text(tr("Find")));
                    }
                    if s.kind == Kind::Language {
                        s.language.get_or_insert_default().ui(ui, s.field);
                    } else if s.kind != Kind::Trim {
                        ui.add(
                            egui::TextEdit::singleline(&mut s.value).hint_text(if s.regex {
                                "$1, ${name}, $$"
                            } else {
                                tr("New value")
                            }),
                        );
                    }
                    if let Err(e) = s.compile() {
                        ui.colored_label(theme::pal(ui).err, e);
                    }
                    ui.separator();
                });
            }
        });
    if let Some((k, id)) = op {
        match id {
            0 => a.steps.swap(k, k - 1),
            1 => a.steps.swap(k, k + 1),
            2 => a.steps.insert(k + 1, a.steps[k].clone()),
            _ => {
                a.steps.remove(k);
            }
        }
    }
    ui.horizontal_wrapped(|ui| {
        for (kind, title) in [
            (Kind::Replace, tr("Replace")),
            (Kind::Trim, tr("Trim")),
            (Kind::Set, tr("Set value")),
            (Kind::Language, tr("Language rules")),
            (Kind::Mask, tr("File name mask:")),
        ] {
            if ui
                .add_enabled(
                    a.steps.len() < 128,
                    egui::Button::new(format!("+ {}", title)),
                )
                .clicked()
            {
                a.steps.push(Step::new(kind))
            }
        }
    });
}
pub fn exchange(ui: &mut Ui, d: &mut crate::dialogs::ActionsDlg) -> Result<(), String> {
    let dialog = || rfd::FileDialog::new().add_filter("JSON", &["json"]);
    if ui.button(tr("Import JSON")).clicked() {
        if let Some(p) = dialog().pick_file() {
            use std::io::Read;
            let mut data = vec![];
            std::fs::File::open(p)
                .and_then(|f| f.take(1048577).read_to_end(&mut data))
                .map_err(|e| e.to_string())?;
            if data.len() > 1048576 {
                return Err(tr("Result exceeds 1 MiB").into());
            }
            let a = parse(&data)?;
            d.sel = Some(d.list.len());
            d.list.push(a);
        }
    }
    if let Some(a) = d.sel.and_then(|i| d.list.get(i)) {
        if ui.button(tr("Export JSON")).clicked() {
            let data = serde_json::to_vec_pretty(&Bundle {
                version: 1,
                action: a.clone(),
            })
            .map_err(|e| e.to_string())?;
            parse(&data)?;
            if let Some(p) = dialog().set_file_name("action.json").save_file() {
                std::fs::write(p, data).map_err(|e| e.to_string())?
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::regression::{app_for, fixture};
    #[test]
    fn unicode_groups_literal_and_limits() {
        let mut s = Step::new(Kind::Replace);
        assert!(s.compile().is_err());
        s.regex = true;
        s.find = "[".into();
        assert!(s.compile().is_err());
        s.find = r"^(\d+) - (?P<song>.+)$".into();
        s.value = "$2 ($1)".into();
        assert_eq!(
            s.transform("01 - Mùa hè", s.compile().unwrap().as_ref())
                .unwrap(),
            "Mùa hè (01)"
        );
        s.regex = false;
        s.find = "HÈ".into();
        s.value = "$1".into();
        assert_eq!(
            s.transform("hè", s.compile().unwrap().as_ref()).unwrap(),
            "$1"
        );
        s.case = true;
        assert_eq!(
            s.transform("hè", s.compile().unwrap().as_ref()).unwrap(),
            "hè"
        );
        s.find = "a".into();
        assert!(s
            .transform(&"a".repeat(LIMIT), s.compile().unwrap().as_ref())
            .is_err());
    }
    #[test]
    fn preview_cancel_collision_and_commit() {
        let tmp = tempfile::tempdir().unwrap();
        let path = fixture(tmp.path(), "01 - Hạ", "mp3");
        let mut app = app_for(std::slice::from_ref(&path));
        app.s.rename_case = false;
        let mut a = app.s.actions[0].clone();
        a.use_folder_mask = false;
        a.spaces_to_underscores = false;
        let mut set = Step::new(Kind::Set);
        set.value = "  Hạ  ".into();
        let mut sub = Step::new(Kind::Replace);
        sub.find = "Hạ".into();
        sub.value = "Mùa hè".into();
        a.steps = vec![set, Step::new(Kind::Trim), sub];
        a.file_mask = "%2".into();
        let before = std::fs::read(&path).unwrap();
        let plan = app.simulate(&a, &[0], true).unwrap();
        assert_eq!(plan.rows[0].dest, tmp.path().join("Mùa hè.mp3"));
        drop(plan);
        assert_eq!(std::fs::read(&path).unwrap(), before);
        let other = fixture(tmp.path(), "02", "mp3");
        app.tracks.push(track::read_track(&other));
        assert!(app.simulate(&a, &[0, 1], true).is_err());
        let plan = app.simulate(&a, &[0], true).unwrap();
        app.apply_action(plan).unwrap();
        assert_eq!(
            track::read_track(&tmp.path().join("Mùa hè.mp3")).get(Field::Title),
            "Mùa hè"
        );
        let mut raw = serde_json::to_value(Bundle {
            version: 1,
            action: a.clone(),
        })
        .unwrap();
        assert_eq!(parse(&serde_json::to_vec(&raw).unwrap()).unwrap(), a);
        raw["version"] = 2.into();
        assert!(parse(&serde_json::to_vec(&raw).unwrap()).is_err());
        raw["action"].as_object_mut().unwrap().remove("steps");
        let old: RenameAction = serde_json::from_value(raw["action"].clone()).unwrap();
        assert!(old.steps.is_empty());
    }
    #[test]
    fn stem_keeps_extension_and_rejects_stale_source() {
        let tmp = tempfile::tempdir().unwrap();
        let path = fixture(tmp.path(), "01 - Mưa", "flac");
        let mut app = app_for(std::slice::from_ref(&path));
        let mut a = app.s.actions[0].clone();
        a.use_folder_mask = false;
        a.use_file_mask = false;
        let mut sub = Step::new(Kind::Replace);
        sub.field = None;
        sub.regex = true;
        sub.find = r"^\d+ - ".into();
        a.steps = vec![sub];
        let plan = app.simulate(&a, &[0], true).unwrap();
        assert_eq!(plan.rows[0].dest, tmp.path().join("Mưa.flac"));
        std::fs::write(&path, b"changed").unwrap();
        assert!(app.apply_action(plan).is_err());
        assert!(path.exists());
    }
}
