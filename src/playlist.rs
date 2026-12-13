//! M3U / M3U8 playlists (same layout as the original's writer at 0xc9a72c).

use crate::text::{expand_mask, rename_variables, MaskContext};
use crate::track::Track;
use std::path::{Component, Path, PathBuf};

pub struct PlaylistOpts {
    pub extinf: bool,
    pub extinf_mask: String,
    pub full_path: bool,
    pub utf8: bool,
}

/// A path relative to `base` when both are on the same drive, otherwise the full path.
pub fn relative_path(target: &Path, base: &Path) -> PathBuf {
    let t: Vec<Component> = target.components().collect();
    let b: Vec<Component> = base.components().collect();
    if t.first() != b.first() {
        return target.to_path_buf();
    }
    let common = t.iter().zip(b.iter()).take_while(|(a, b)| a == b).count();
    let mut out = PathBuf::new();
    for _ in common..b.len() {
        out.push("..");
    }
    for c in &t[common..] {
        out.push(c.as_os_str());
    }
    out
}

pub fn build(tracks: &[&Track], playlist_path: &Path, o: &PlaylistOpts) -> String {
    let base = playlist_path.parent().unwrap_or(Path::new(""));
    let vars = rename_variables();
    let mut out = String::new();
    if o.extinf {
        out.push_str("#EXTM3U\r\n");
    }
    for (i, t) in tracks.iter().enumerate() {
        if o.extinf {
            let ctx = MaskContext { track: t, file_number: i + 1, number_width: 2, remove_disc_leading_zero: false };
            let title = expand_mask(&o.extinf_mask, &ctx, &vars);
            out.push_str(&format!("#EXTINF:{},{}\r\n", t.seconds, title));
        }
        let p = if o.full_path { t.path.clone() } else { relative_path(&t.path, base) };
        out.push_str(&p.to_string_lossy());
        out.push_str("\r\n");
    }
    out
}

pub fn write(tracks: &[&Track], playlist_path: &Path, o: &PlaylistOpts) -> Result<(), String> {
    let text = build(tracks, playlist_path, o);
    if let Some(d) = playlist_path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    let bytes: Vec<u8> = if o.utf8 {
        let mut b = vec![0xEF, 0xBB, 0xBF];
        b.extend_from_slice(text.as_bytes());
        b
    } else {
        // Windows-1252 style: characters that don't fit become '?'.
        text.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect()
    };
    std::fs::write(playlist_path, bytes).map_err(|e| e.to_string())
}

pub fn extension(utf8: bool) -> &'static str {
    if utf8 {
        "m3u8"
    } else {
        "m3u"
    }
}
