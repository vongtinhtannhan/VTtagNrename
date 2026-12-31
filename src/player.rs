//! Listening inside the app. A thread of its own holds the sound device, because the app's
//! state moves between threads and the device can't.

use crate::app::App;
use crate::i18n::{tr, trf};
use eframe::egui::{self, RichText, Ui};
use rodio::mixer::Mixer;
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, SampleRate, Source};
use std::any::Any;
use std::fs::File;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// Keeps the sound device open as long as it lives.
pub type Keep = Box<dyn Any>;
type Output = Box<dyn Fn() -> Result<(Keep, Mixer), String> + Send>;
type Sound = Box<dyn Source + Send>;

/// Files up to this size are read whole, so that they can be renamed and edited while playing.
const IN_MEMORY: u64 = 256 << 20;

enum Cmd {
    Play(PathBuf, u64),
    Pause,
    Seek(Duration),
    Stop,
}

#[derive(Default)]
struct Shared {
    /// Counts `play` calls: an older file must not change what is shown for a newer one.
    turn: u64,
    on: bool,
    pos: Duration,
    len: Duration,
    paused: bool,
    can_seek: bool,
    error: Option<String>,
}

pub struct Now {
    pub path: PathBuf,
    pub pos: Duration,
    /// Zero when unknown.
    pub len: Duration,
    pub paused: bool,
    pub can_seek: bool,
}

pub struct Player {
    output: Option<Output>,
    tx: Option<Sender<Cmd>>,
    shared: Arc<Mutex<Shared>>,
    pub path: PathBuf,
    /// Place chosen on the slider and not yet let go, in seconds.
    drag: Option<f32>,
}

impl Default for Player {
    fn default() -> Self {
        Player::with_output(|| {
            let mut sink = DeviceSinkBuilder::open_default_sink().map_err(|e| trf("Could not open the sound device: {}", &[&e]))?;
            sink.log_on_drop(false);
            let mixer = sink.mixer().clone();
            Ok((Box::new(sink), mixer))
        })
    }
}

fn lock(s: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

impl Player {
    pub fn with_output(open: impl Fn() -> Result<(Keep, Mixer), String> + Send + 'static) -> Player {
        Player { output: Some(Box::new(open)), tx: None, shared: Default::default(), path: PathBuf::new(), drag: None }
    }

    pub fn now(&self) -> Option<Now> {
        let s = lock(&self.shared);
        s.on.then(|| Now { path: self.path.clone(), pos: s.pos, len: s.len, paused: s.paused, can_seek: s.can_seek })
    }

    pub fn take_error(&self) -> Option<String> {
        lock(&self.shared).error.take()
    }

    pub fn play(&mut self, path: &Path) {
        self.path = path.to_owned();
        self.drag = None;
        let turn = {
            let mut s = lock(&self.shared);
            *s = Shared { turn: s.turn + 1, on: true, ..Default::default() };
            s.turn
        };
        if let Some(output) = self.output.take() {
            let (tx, rx) = channel();
            let shared = self.shared.clone();
            std::thread::spawn(move || run(&rx, &shared, &output));
            self.tx = Some(tx);
        }
        self.send(Cmd::Play(path.to_owned(), turn));
    }
    pub fn pause(&self) {
        self.send(Cmd::Pause);
    }
    pub fn seek(&self, to: Duration) {
        self.send(Cmd::Seek(to));
    }
    pub fn stop(&mut self) {
        let mut s = lock(&self.shared);
        s.turn += 1;
        s.on = false;
        drop(s);
        self.send(Cmd::Stop);
    }
    fn send(&self, c: Cmd) {
        if let Some(tx) = &self.tx {
            let _ = tx.send(c);
        }
    }
}

struct Playing {
    player: rodio::Player,
    turn: u64,
    _device: Keep,
}

fn start(path: &Path, turn: u64, shared: &Mutex<Shared>, output: &Output) -> Result<Playing, String> {
    let (sound, can_seek) = open(path)?;
    let len = sound.total_duration().unwrap_or_default();
    let (device, mixer) = output()?;
    let player = rodio::Player::connect_new(&mixer);
    player.append(sound);
    let mut s = lock(shared);
    if s.turn == turn {
        (s.len, s.can_seek) = (len, can_seek);
    }
    Ok(Playing { player, turn, _device: device })
}

fn run(rx: &Receiver<Cmd>, shared: &Mutex<Shared>, output: &Output) {
    let mut playing: Option<Playing> = None;
    loop {
        // Nothing to do until the next command when no file is playing.
        let cmd = if playing.is_some() {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(c) => Some(c),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        } else {
            match rx.recv() {
                Ok(c) => Some(c),
                Err(_) => return,
            }
        };
        match (cmd, &playing) {
            (Some(Cmd::Play(path, turn)), _) => {
                // Close the device first: some allow one user at a time.
                drop(playing.take());
                if lock(shared).turn != turn {
                    continue;
                }
                match start(&path, turn, shared, output) {
                    Ok(p) => playing = Some(p),
                    Err(e) => {
                        let mut s = lock(shared);
                        if s.turn == turn {
                            s.on = false;
                            s.error = Some(e);
                        }
                    }
                }
            }
            (Some(Cmd::Stop), _) => playing = None,
            (Some(Cmd::Pause), Some(p)) if p.player.is_paused() => p.player.play(),
            (Some(Cmd::Pause), Some(p)) => p.player.pause(),
            (Some(Cmd::Seek(to)), Some(p)) => {
                let _ = p.player.try_seek(to);
            }
            _ => {}
        }
        if let Some(p) = &playing {
            let mut s = lock(shared);
            let done = p.player.empty();
            if s.turn == p.turn {
                (s.pos, s.paused, s.on) = (p.player.get_pos(), p.player.is_paused(), !done);
            }
            drop(s);
            if done {
                playing = None;
            }
        }
    }
}

/// The sound of a file: decoded here when the format is known, otherwise by FFmpeg.
#[cfg(test)]
pub fn decode(path: &Path) -> Result<Sound, String> {
    open(path).map(|x| x.0)
}

/// The sound, and whether it can jump to another place.
fn open(path: &Path) -> Result<(Sound, bool), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    let own = if ["wma", "asf", "wmv", "ape", "wv", "mpc", "opus", "spx", "tta", "dsf", "aif", "aiff", "aifc"].contains(&ext.as_str()) {
        None
    } else if len <= IN_MEMORY {
        drop(file);
        let data = std::fs::read(path).map_err(|e| e.to_string())?;
        Decoder::builder().with_data(Cursor::new(data)).with_byte_len(len).with_hint(&ext).build().ok().map(|d| Box::new(d) as Sound)
    } else {
        Decoder::builder().with_data(std::io::BufReader::new(file)).with_byte_len(len).with_hint(&ext).build().ok().map(|d| Box::new(d) as Sound)
    };
    match own {
        Some(s) => Ok((s, true)),
        None => Ok((Box::new(Pipe::open(path)?), false)),
    }
}

/// Sound coming from FFmpeg piece by piece.
struct Pipe {
    rx: Receiver<Vec<f32>>,
    part: std::vec::IntoIter<f32>,
    stop: Arc<AtomicBool>,
}

const PIPE_RATE: SampleRate = SampleRate::new(44_100).unwrap();
const PIPE_CHANNELS: ChannelCount = ChannelCount::new(2).unwrap();

impl Pipe {
    fn open(path: &Path) -> Result<Pipe, String> {
        let (tx, rx) = sync_channel::<Vec<f32>>(8);
        let stop = Arc::new(AtomicBool::new(false));
        let (seen, path) = (stop.clone(), path.to_owned());
        let worker = std::thread::spawn(move || {
            let send = |b: &[f32]| tx.send(b.to_vec()).map_err(|_| String::new());
            crate::audio::stream(&path, PIPE_CHANNELS.get().into(), PIPE_RATE.get(), || seen.load(Ordering::Relaxed), send)
        });
        // The first piece tells whether FFmpeg is there and knows the file.
        match rx.recv() {
            Ok(first) => Ok(Pipe { rx, part: first.into_iter(), stop }),
            Err(_) => {
                let e = worker.join().ok().and_then(Result::err);
                Err(e.unwrap_or_else(|| tr("Audio too short or unsupported").into()))
            }
        }
    }
}
impl Drop for Pipe {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Iterator for Pipe {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        loop {
            if let Some(x) = self.part.next() {
                return Some(x);
            }
            self.part = self.rx.recv().ok()?.into_iter();
        }
    }
}
impl Source for Pipe {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        PIPE_CHANNELS
    }
    fn sample_rate(&self) -> SampleRate {
        PIPE_RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

fn clock(seconds: f32) -> String {
    let s = seconds as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

impl App {
    /// Play a file here; the file already playing is paused or goes on.
    pub fn listen(&mut self, path: &Path) {
        if self.player.now().is_some_and(|n| n.path == path) {
            self.player.pause();
        } else {
            self.player.play(path);
        }
    }

    pub fn cmd_listen(&mut self) {
        let file = self.focus.filter(|i| *i < self.tracks.len()).or_else(|| self.selection().first().copied());
        if let Some(t) = file.and_then(|i| self.tracks.get(i)) {
            let p = t.path.clone();
            self.listen(&p);
        }
    }

    /// Report a problem of the player, and keep its clock moving.
    pub fn poll_player(&mut self, ctx: &egui::Context) {
        if let Some(e) = self.player.take_error() {
            self.notify(trf("Could not play: {}", &[&e]), true);
        }
        if self.player.now().is_some_and(|n| !n.paused) {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
    }

    pub fn player_bar(&mut self, ui: &mut Ui, now: &Now) {
        let pal = crate::theme::pal(ui);
        let known = self.tracks.iter().find(|t| t.path == now.path).map_or(0, |t| t.seconds);
        let len = if now.len.is_zero() { known as f32 } else { now.len.as_secs_f32() };
        ui.horizontal_centered(|ui| {
            let button = |ui: &mut Ui, icon: &str, tip: &str| ui.add(egui::Button::new(icon).min_size(egui::vec2(28.0, 24.0))).on_hover_text(tip).clicked();
            if button(ui, if now.paused { "▶" } else { "⏸" }, tr("Listen / pause (Ctrl+Space)")) {
                self.player.pause();
            }
            if button(ui, "⏹", tr("Stop listening")) {
                self.player.stop();
            }
            let mut at = self.player.drag.unwrap_or(now.pos.as_secs_f32()).min(len.max(0.0));
            ui.label(RichText::new(clock(at)).monospace());
            ui.spacing_mut().slider_width = (ui.available_width() * 0.45).clamp(80.0, 500.0);
            let slider = egui::Slider::new(&mut at, 0.0..=len.max(0.1)).show_value(false).trailing_fill(true);
            let r = ui.add_enabled(now.can_seek && len > 0.0, slider);
            let r = r.on_disabled_hover_text(tr("This format can't be moved through while listening"));
            if r.dragged() {
                self.player.drag = Some(at);
            } else if r.drag_stopped() || r.changed() {
                self.player.drag = None;
                self.player.seek(Duration::from_secs_f32(at));
            }
            ui.label(RichText::new(clock(len)).monospace().color(pal.muted));
            let name = now.path.file_name().unwrap_or_default().to_string_lossy();
            ui.add(egui::Label::new(name).truncate()).on_hover_text(now.path.to_string_lossy());
        });
    }
}
