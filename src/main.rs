#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
//! Tag & Rename rebuild: a music tag editor and file organizer.

mod app;
mod asf;
mod history;
mod review;
mod automation;
mod language;
mod provider;
mod audio;
mod analysis;
mod lrc;
mod watch;
mod library;
mod nav;
mod safety;
mod ui_safety;
#[cfg(test)]
mod regression;
mod commands;
mod custom;
mod dialogs;
mod dlg_misc;
mod dlg_rename;
mod dlg_tag;
mod export;
mod fields;
mod file_ops;
mod i18n;
mod i18n_vi;
mod options_ui;
mod player;
mod playlist;
mod settings;
mod text;
mod theme;
mod track;
mod ui_inspector;
mod ui_list;
mod ui_loading;
mod ui_main;
mod ui_menus;
mod ui_modes;
mod ui_panels;
mod web;
mod web_ui;

use eframe::egui;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

struct Shell {
    app: Option<app::App>,
    worker: Option<std::thread::JoinHandle<app::App>>,
    progress: Arc<Mutex<app::FileProgress>>,
    started: std::time::Instant,
    /// The last whole frame, shown behind the progress card.
    frozen: Vec<egui::epaint::ClippedShape>,
    sample: Option<app::FileProgress>,
    applied_font: f32,
    applied_theme: String,
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let candidates = [
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ];
    for (n, p) in candidates.iter().enumerate() {
        if let Ok(data) = std::fs::read(p) {
            let name = format!("system{n}");
            fonts.font_data.insert(name.clone(), Arc::new(egui::FontData::from_owned(data)));
            if let Some(f) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                f.insert(0, name.clone());
            }
            if let Some(f) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                f.push(name);
            }
            break;
        }
    }
    // Symbols used by the toolbar (Segoe UI Symbol on Windows) as a last fallback.
    if let Ok(data) = std::fs::read("C:\\Windows\\Fonts\\seguisym.ttf") {
        fonts.font_data.insert("symbols".into(), Arc::new(egui::FontData::from_owned(data)));
        for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            if let Some(f) = fonts.families.get_mut(&fam) {
                f.push("symbols".into());
            }
        }
    }
    // Resolve missing CJK glyphs after the primary Latin and symbol fonts.
    for path in [
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/YuGothR.ttc",
        "C:/Windows/Fonts/malgun.ttf",
        "/System/Library/Fonts/PingFang.ttc",
        "/System/Library/Fonts/AppleSDGothicNeo.ttc",
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    ] {
        if let Ok(data) = std::fs::read(path) {
            fonts.font_data.insert(path.into(), Arc::new(egui::FontData::from_owned(data)));
            for family in fonts.families.values_mut() {
                family.push(path.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}

impl eframe::App for Shell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(worker) = &self.worker {
            if !worker.is_finished() {
                if ctx.input(|i| i.viewport().close_requested()) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                }
                let progress = self.progress.lock().unwrap().clone();
                ui_loading::show_snapshot(&ctx, &self.frozen);
                ui_loading::file_progress_popup(&ctx, &progress, self.started.elapsed());
                ctx.request_repaint_after(std::time::Duration::from_millis(40));
                return;
            }
            self.app = Some(self.worker.take().unwrap().join().expect("file worker terminated"));
        }
        let app = self.app.as_mut().expect("UI owns the application");
        // Both themes are styled up front; the light/dark choice can then follow Windows.
        if self.applied_font != app.s.font_size {
            self.applied_font = app.s.font_size;
            theme::apply(&ctx, app.s.font_size);
        }
        let want = app.s.theme_name().to_string();
        if self.applied_theme != want {
            ctx.set_theme(theme::preference(&want));
            self.applied_theme = want;
        }
        if app.screenshot.is_none() && ctx.input(|i| i.viewport().close_requested()) && !app.allow_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        // `--mode custom` with a folder: show the fields of its first file.
        if app.screenshot.is_some() && app.insp.tab == 6 && app.loading.is_none() && app.highlighted.is_empty() && !app.tracks.is_empty() {
            app.highlighted.insert(0);
        }
        app.draw(ui);
        if app.file_job.is_none() {
            self.frozen = ui_loading::snapshot(&ctx);
        }
        if let Some(p) = &self.sample {
            ui_loading::file_progress_popup(&ctx, p, std::time::Duration::from_secs(3));
        }
        app.frame_no += 1;
        if app.close_ready() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if let Some(job) = app.file_job.take() {
            let mut state = self.app.take().unwrap();
            self.progress = Default::default();
            self.started = std::time::Instant::now();
            state.safety.active = Some(rand::random());
            state.file_progress = Some(self.progress.clone());
            self.worker = Some(std::thread::spawn(move || {
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| job(&mut state))).is_err() {
                    state.dlg.message = Some(i18n::tr("File operation interrupted").into());
                }
                state.safety.active = None;
                state.file_progress = None;
                state
            }));
            ctx.request_repaint();
            return;
        }

        if let Some(shot) = app.screenshot.as_mut() {
            ctx.request_repaint();
            shot.frames += 1;
            if shot.frames >= 120 && !shot.requested {
                shot.requested = true;
                let path = shot.path.clone();
                let done = shot.done.clone();
                ctx.request_screenshot(move |img| {
                    let [w, h] = img.size;
                    let bytes: Vec<u8> = img.pixels.iter().flat_map(|c| c.to_array()).collect();
                    let r = image::RgbaImage::from_raw(w as u32, h as u32, bytes)
                        .ok_or_else(|| "bad image".to_string())
                        .and_then(|im| {
                            if let Some(d) = path.parent() {
                                let _ = std::fs::create_dir_all(d);
                            }
                            im.save(&path).map_err(|e| e.to_string())
                        });
                    *done.lock().unwrap() = Some(r);
                });
            }
            let finished = shot.done.lock().unwrap().clone();
            if let Some(r) = finished {
                if let Err(e) = r {
                    eprintln!("screenshot failed: {e}");
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    /// Panels can leave a one-pixel gap between them; it must not show as a black line.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    fn on_exit(&mut self) {
        if let Some(worker) = self.worker.take() { self.app = worker.join().ok(); }
        let Some(app) = &self.app else { return };
        if app.screenshot.is_none() {
            if let Err(e) = app.s.save() {
                rfd::MessageDialog::new().set_title("Tag & Rename").set_description(e.to_string()).show();
            }
        }
    }
}

fn main() -> eframe::Result {
    // Some Windows Vulkan drivers crash on start; DirectX 12 is the reliable choice there.
    #[cfg(windows)]
    if std::env::var_os("WGPU_BACKEND").map(|v| v.is_empty()).unwrap_or(true) {
        unsafe { std::env::set_var("WGPU_BACKEND", "dx12") };
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut screenshot: Option<PathBuf> = None;
    let mut start: Option<PathBuf> = None;
    let mut mode: Option<String> = None;
    let mut palette = false;
    let mut theme_arg: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--theme" && i + 1 < args.len() {
            // light | dark | system (handy with --screenshot)
            theme_arg = Some(args[i + 1].to_lowercase());
            i += 2;
            continue;
        }
        if args[i] == "--palette" {
            // open the command palette at start (for screenshots)
            palette = true;
            i += 1;
            continue;
        }
        if args[i] == "--mode" && i + 1 < args.len() {
            // tags | rename | parse | album (handy with --screenshot)
            mode = Some(args[i + 1].to_lowercase());
            i += 2;
            continue;
        }
        if args[i] == "--screenshot" && i + 1 < args.len() {
            screenshot = Some(PathBuf::from(&args[i + 1]));
            i += 2;
            continue;
        }
        let p = PathBuf::from(&args[i]);
        if p.is_dir() || (p.is_file() && playlist::is_playlist(&p)) {
            start = Some(p);
        } else if p.is_file() {
            start = p.parent().map(|x| x.to_path_buf());
        }
        i += 1;
    }

    let mut viewport = egui::ViewportBuilder::default().with_title("VT Tag & Rename").with_inner_size([1320.0, 820.0]).with_min_inner_size([800.0, 500.0]).with_drag_and_drop(true);
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    } else {
        viewport = viewport.with_maximized(true);
    }
    #[allow(unused_mut)]
    let icon = image::load_from_memory(include_bytes!("../assets/app-icon.png"))
        .expect("bundled application icon must be a valid PNG")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    viewport = viewport.with_icon(egui::IconData { rgba: icon.into_raw(), width, height });

    let options = eframe::NativeOptions { viewport, ..Default::default() };
    #[cfg(target_os = "macos")]
    let mut options=options;
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    let shot = screenshot.clone();
    let done: Arc<Mutex<()>> = Arc::new(Mutex::new(()));
    let _ = done;
    eframe::run_native(
        "VT Tag & Rename",
        options,
        Box::new(move |cc| {
            install_fonts(&cc.egui_ctx);
            let mut app = app::App::new(start, shot);
            if let Some(m) = mode.as_deref() {
                use ui_modes::Mode;
                let m = match m {
                    "rename" => Mode::Rename,
                    "parse" => Mode::Parse,
                    "album" => Mode::Album,
                    _ => Mode::Tags,
                };
                app.set_mode(m);
            }
            if app.screenshot.is_some() && mode.as_deref()==Some("loading") {app.loading_sample();}
            let sample = (app.screenshot.is_some() && mode.as_deref()==Some("saving")).then(ui_loading::saving_sample);
            if app.screenshot.is_some() && mode.as_deref()==Some("custom") {app.insp.tab=6;}
            if app.screenshot.is_some() && mode.as_deref()==Some("listen") {
                let first=std::fs::read_dir(&app.folder).ok().and_then(|d|d.flatten().map(|e|e.path()).find(|p|track::is_music_file(p)));
                if let Some(p)=first {app.listen(&p);}
            }
            if app.screenshot.is_some() && mode.as_deref()==Some("backup-options") {app.open_options(9);}
            if app.screenshot.is_some() && matches!(mode.as_deref(),Some("journal"|"backups")) {app.open_safety(mode.as_deref()==Some("backups"));}
            if app.screenshot.is_some() && app.folder==PathBuf::from(r"C:\Music\Examples") {
                if let Some(m)=mode.as_deref(){app.stage_two_sample(m); if m=="actions"{app.find_replace();}if m=="language"{app.language_action();}if m=="analysis"{app.analysis_sample();}if m=="lookup"{app.set_mode(ui_modes::Mode::Album);app.open_web(false,vec![0],false);}if m=="lrc"{app.open_lrc();if let Some(d)=app.dlg.lrc.as_mut(){d.text="[00:10.00][01:20.00] Mưa trên phố\n[00:15.50] Đường về".into();}}}
            }
            if palette {
                app.open_palette();
            }
            if let Some(t) = theme_arg {
                app.s.set_theme(&t);
            }
            theme::install(&cc.egui_ctx, &app.s);
            let (applied_font, applied_theme) = (app.s.font_size, app.s.theme_name().to_string());
            Ok(Box::new(Shell { app: Some(app), worker: None, progress: Default::default(), started: std::time::Instant::now(), frozen: vec![], sample, applied_font, applied_theme }))
        }),
    )
}

#[cfg(test)]
mod audit6;
#[cfg(test)]
mod audit7;
#[cfg(test)]
mod audit8;
#[cfg(test)]
mod audit9;
