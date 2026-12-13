//! Folder tree, cover art panels and the options bar (Rename / Multi editor / From file name).

use crate::app::App;
use crate::dialogs::*;
use eframe::egui::{self, Context, RichText, Ui};
use std::path::PathBuf;
use crate::i18n::{tr, trf};

fn save_folder_picture(p: &std::path::Path, folder: &std::path::Path) -> Result<(), String> {
    let bytes = std::fs::read(p).map_err(|e| e.to_string())?;
    crate::track::write_folder_picture(folder, "folder", &bytes)
}

impl App {
    pub fn folders_panel(&mut self, ui: &mut Ui) {
        ui.add_space(2.0);
        ui.horizontal(|ui| {
            crate::theme::panel_title(ui, tr("Folders"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.menu_button(tr("New"), |ui| {
                    if ui.button(tr("Create New Subfolder")).clicked() {
                        let mut n = 1;
                        let mut p = self.folder.join(tr("New Folder"));
                        while p.exists() {
                            n += 1;
                            p = self.folder.join(trf("New Folder ({})", &[&n]));
                        }
                        if std::fs::create_dir(&p).is_ok() {
                            self.refresh_tree();
                            self.status = trf("Created {}", &[&p.display()]);
                        }
                        ui.close();
                    }
                });
            });
        });
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.menu_button(format!("★ {}", tr("Favorites")), |ui| self.favorites_menu(ui));
            ui.menu_button(format!("🕘 {}", tr("History")), |ui| self.history_menu(ui));
        });
        ui.add_space(2.0);
        crate::theme::segmented_frame(ui, |ui| {
            ui.horizontal(|ui| {
                let sub = self.s.search_subfolders;
                if crate::theme::add_pill(ui, sub, tr("Subfolders")).on_hover_text(tr("Search subfolders for music files")).clicked() {
                    self.s.search_subfolders = !sub;
                    self.reload();
                }
                let flat = self.s.flat_list;
                if crate::theme::add_pill(ui, flat, tr("Flat")).on_hover_text(tr("Flat file list (hide the folder structure)")).clicked() {
                    self.s.flat_list = !flat;
                    self.rows_dirty = true;
                }
            });
        });
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(2.0);
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let mut open_target: Option<PathBuf> = None;
            for d in crate::app::drives() {
                let label = d.to_string_lossy().to_string();
                self.tree_node(ui, &d, &label, 0, &mut open_target);
            }
            if let Some(t) = open_target {
                self.open_folder(t);
            }
        });
    }

    fn tree_node(&mut self, ui: &mut Ui, p: &PathBuf, label: &str, depth: usize, open_target: &mut Option<PathBuf>) {
        let is_open = self.tree_open.contains(p);
        let selected = *p == self.folder;
        let pal = crate::theme::pal(ui);
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 14.0);
            let arrow = if is_open { "▾" } else { "▸" };
            if ui.add(egui::Button::new(RichText::new(arrow).color(pal.muted)).frame(false).small()).clicked() {
                if is_open {
                    self.tree_open.remove(p);
                } else {
                    self.tree_open.insert(p.clone());
                }
            }
            let text = if selected {
                RichText::new(format!("📁 {label}")).strong().color(pal.accent_fg)
            } else {
                RichText::new(format!("📁 {label}"))
            };
            let r = ui.selectable_label(selected, text);
            if r.clicked() {
                *open_target = Some(p.clone());
            }
            if r.double_clicked() {
                if is_open {
                    self.tree_open.remove(p);
                } else {
                    self.tree_open.insert(p.clone());
                }
            }
            r.context_menu(|ui| {
                if ui.button(tr("Open This Folder")).clicked() {
                    *open_target = Some(p.clone());
                    ui.close();
                }
                if ui.button(tr("Add to Favorites")).clicked() {
                    let s = p.to_string_lossy().to_string();
                    if !self.s.favorites.contains(&s) {
                        self.s.favorites.push(s);
                    }
                    ui.close();
                }
                if ui.button(tr("Open in Explorer")).clicked() {
                    let _ = open::that_detached(p);
                    ui.close();
                }
                if ui.button(tr("Refresh")).clicked() {
                    self.tree_children.remove(p);
                    ui.close();
                }
            });
        });
        if is_open {
            for c in self.children_of(p) {
                let name = c.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                self.tree_node(ui, &c, &name, depth + 1, open_target);
            }
        }
    }

    pub(crate) fn folder_cover_ui(&mut self, ui: &mut Ui, ctx: &Context, folder: &PathBuf) {
        ui.strong(tr("Folder cover art"));
        let any=self.s.show_any_folder_image;
        let key=format!("{any}:{folder:?}");
        if self.folder_cover.key!=key {
            self.folder_cover.path=None;
            self.folder_cover.texture=None;
            self.folder_cover.info.clear();
            self.folder_cover.key.clear();
        }
        if let Some(rx)=&self.folder_pending {
            match rx.try_recv(){
                Err(std::sync::mpsc::TryRecvError::Empty)=>{},
                result=>{
                    self.folder_pending=None;
                    if self.folder_cover.key==key {
                        if let Ok(Some((path,info,image)))=result{
                            self.folder_cover.path=Some(path);
                            self.folder_cover.info=info;
                            self.folder_cover.texture=image.map(|im|ctx.load_texture("folder_cover",im,egui::TextureOptions::LINEAR));
                        }
                    }
                }
            }
        }
        if self.folder_cover.key!=key && self.folder_pending.is_none(){
            self.folder_cover.key=key;
            let (tx,rx)=std::sync::mpsc::channel();
            self.folder_pending=Some(rx);
            let folder=folder.clone();
            let ctx=ctx.clone();
            std::thread::spawn(move ||{
                use std::io::Read;
                let result=Self::find_folder_image(&folder,any).map(|path|{
                    let mut data=Vec::new();
                    let mut info=String::new();
                    let image=(||{
                        const MAX:u64=20*1024*1024;
                        let mut file=std::fs::File::open(&path).ok()?.take(MAX+1);
                        if file.read_to_end(&mut data).ok()? as u64>MAX{return None;}
                        let (w,h)=image::ImageReader::new(std::io::Cursor::new(&data)).with_guessed_format().ok()?.into_dimensions().ok()?;
                        info=format!("{w} x {h} | {}",crate::export::size_text(data.len() as u64));
                        crate::dialogs::image_from_bytes(&data)
                    })();
                    (path,info,image)
                });
                let _=tx.send(result);
                ctx.request_repaint();
            });
        }
        cover_box(ui, self.folder_cover.texture.as_ref(), tr("No folder.jpg"));
        if let Some(p) = &self.folder_cover.path {
            let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            ui.label(RichText::new(format!("{}  {}", name, self.folder_cover.info)).small());
        }
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(tr("Load...")).on_hover_text(tr("Choose an image and save it as folder.jpg")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["jpg", "jpeg", "png"]).set_directory(folder).pick_file() {
                    if let Err(e) = self.logged("cover",&p,Some(folder),||save_folder_picture(&p, folder)) { self.dlg.message = Some(e); }
                    self.folder_cover.key.clear();
                }
            }
            if self.folder_cover.path.is_some() && ui.small_button(tr("Delete")).on_hover_text(tr("Delete folder cover art (to the Recycle Bin)")).clicked() {
                if let Some(p) = self.folder_cover.path.clone() {
                    if let Err(e)=self.logged("delete",&p,None,||trash::delete(&p)){self.dlg.message=Some(e.to_string());}
                    self.folder_cover.key.clear();
                }
            }
            let not_folder_jpg = self
                .folder_cover
                .path
                .as_ref()
                .map(|p| !p.file_name().map(|n| n.to_string_lossy().to_lowercase().starts_with("folder.")).unwrap_or(false))
                .unwrap_or(false);
            if not_folder_jpg && ui.small_button(tr("Set as Folder Cover")).on_hover_text(tr("Set this image as a folder cover art")).clicked() {
                if let Some(p) = self.folder_cover.path.clone() {
                    if let Err(e) = self.logged("cover",&p,Some(folder),||save_folder_picture(&p, folder)) { self.dlg.message = Some(e); }
                    self.folder_cover.key.clear();
                }
            }
            if self.folder_cover.path.is_some() && ui.small_button(tr("Add to Files")).on_hover_text(tr("Add folder cover art to the selected files' tags")).clicked() {
                self.add_folder_cover_to_files();
            }
        });
    }

    /// Load (once per file/cover) the texture and info line of a file's first picture,
    /// decoding the cover on a background thread so clicking a track never blocks the UI.
    pub(crate) fn load_file_cover(&mut self, ctx: &Context, focus_track: Option<&crate::track::Track>) {
        if let Some((pkey, rx)) = &self.file_cover.pending {
            match rx.try_recv() {
                Ok(Some(ci)) if pkey == &self.file_cover.key => {
                    self.file_cover.texture = Some(ctx.load_texture("file_cover", ci, egui::TextureOptions::LINEAR));
                    self.file_cover.pending = None;
                }
                Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.file_cover.pending = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(30));
                }
            }
        }
        let key = focus_track.map(|t| format!("{}|{}|{}", t.path.display(), t.cover.bytes, t.cover.count)).unwrap_or_default();
        if self.file_cover.key != key {
            self.file_cover.key = key.clone();
            self.file_cover.texture = None;
            self.file_cover.info.clear();
            self.file_cover.pending = None;
            if let Some(t) = focus_track {
                if t.cover.count > 0 {
                    self.file_cover.info = format!(
                        "{} x {} | {} | {} | {}",
                        t.cover.width,
                        t.cover.height,
                        t.cover.format,
                        crate::export::size_text(t.cover.bytes as u64),
                        trf("{} picture(s)", &[&t.cover.count])
                    );
                    let path = t.path.clone();
                    let ctx_bg = ctx.clone();
                    let (tx, rx) = std::sync::mpsc::channel();
                    self.file_cover.pending = Some((key, rx));
                    std::thread::spawn(move || {
                        let ci = crate::track::read_cover(&path).and_then(|(d, _)| image_from_bytes(&d));
                        let _ = tx.send(ci);
                        ctx_bg.request_repaint();
                    });
                }
            }
        }
    }

    /// `show_image: false` when the picture is already shown elsewhere (top of the Inspector).
    pub(crate) fn file_cover_ui(&mut self, ui: &mut Ui, ctx: &Context, focus_track: Option<&crate::track::Track>, show_image: bool) {
        ui.strong(tr("File cover art"));
        self.load_file_cover(ctx, focus_track);
        if show_image {
            cover_box(ui, self.file_cover.texture.as_ref(), if focus_track.is_some() { tr("No cover art in tag") } else { tr("No file selected") });
        }
        if !self.file_cover.info.is_empty() {
            ui.label(RichText::new(&self.file_cover.info).small());
        }
        let Some(t) = focus_track else { return };
        let o = self.s.save_opts();
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(tr("Set...")).on_hover_text(tr("Put an image into this file's tag")).clicked() {
                if let Some(p) = rfd::FileDialog::new().add_filter("Images", &["jpg", "jpeg", "png", "gif", "bmp"]).set_directory(t.folder()).pick_file() {
                    if let Ok(mut d) = std::fs::read(p) {
                        if self.s.resize_cover_on_add {
                            if let Some(r) = crate::track::resize_image(&d, self.s.cover_max_dim, self.s.cover_jpeg_quality, self.s.cover_convert_jpeg) {
                                d = r;
                            }
                        }
                        if let Some(i) = self.focus {
                            if let Err(e) = self.guarded_edit(&t.path, "cover", |stage| crate::track::set_covers(stage, &[d], &o)) {
                                self.dlg.message = Some(e);
                            }
                            self.refresh_track(i);
                        }
                    }
                }
            }
            if t.cover.count > 0 {
                if ui.small_button(tr("Remove")).clicked() {
                    if let Some(i) = self.focus {
                        let _ = self.guarded_edit(&t.path, "cover", |stage| crate::track::set_covers(stage, &[], &o));
                        self.refresh_track(i);
                    }
                }
                if ui.small_button(tr("Set as Folder Cover")).on_hover_text(tr("Set tag image as a folder cover art")).clicked() {
                    if let Some((d, ext)) = crate::track::read_cover(&t.path) {
                        let name = if ext == "png" { "folder.png" } else { "folder.jpg" };
                        let dst=t.folder().join(name);
                        if let Err(e)=self.logged("cover",&t.path,Some(&dst),||std::fs::write(&dst,d)){self.dlg.message=Some(e.to_string());}
                        self.folder_cover.key.clear();
                    }
                }
            }
        });
    }

}

pub fn cover_box(ui: &mut Ui, tex: Option<&egui::TextureHandle>, empty: &str) {
    let w = ui.available_width().min(260.0);
    let p = crate::theme::pal(ui);
    match tex {
        Some(t) => {
            ui.add(egui::Image::new(t).max_size(egui::vec2(w, w)).corner_radius(8.0).maintain_aspect_ratio(true));
        }
        None => {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(w, w * 0.72), egui::Sense::hover());
            ui.painter().rect_filled(rect, 8.0, p.surface_alt);
            ui.painter().rect_stroke(rect, 8.0, egui::Stroke::new(1.0, p.border), egui::StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, empty, egui::FontId::proportional(12.0), p.muted);
        }
    }
}
