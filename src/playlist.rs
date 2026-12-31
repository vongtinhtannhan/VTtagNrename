//! M3U / M3U8 playlists (same layout as the original's writer at 0xc9a72c).

use crate::text::{expand_with, rename_variables, var_value, MaskContext};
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
            // A title, not a file name: only line breaks have to go.
            let title = expand_with(&o.extinf_mask, &vars, |v| var_value(v, &ctx).lines().collect::<Vec<_>>().join(" "));
            out.push_str(&format!("#EXTINF:{},{}\r\n", t.seconds, title));
        }
        let p = if o.full_path { t.path.clone() } else { relative_path(&t.path, base) };
        // Players take a line starting with `#` for a comment.
        if p.to_string_lossy().starts_with('#') {
            out.push('.');
            out.push(std::path::MAIN_SEPARATOR);
        }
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

pub fn is_playlist(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("m3u") || e.eq_ignore_ascii_case("m3u8"))
}

/// The local files named in a playlist, in its order and once each. They may not exist.
pub fn read(playlist: &Path) -> Result<Vec<PathBuf>, String> {
    let bytes = std::fs::read(playlist).map_err(|e| e.to_string())?;
    // `.m3u` files may be UTF-8 too; anything else is one byte per letter, as `write` makes them.
    let text = String::from_utf8(bytes).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect());
    let base = playlist.parent().unwrap_or(Path::new(""));
    let mut seen = std::collections::HashSet::new();
    let lines = text.trim_start_matches('\u{feff}').lines().map(str::trim);
    Ok(lines
        .filter(|l| !l.is_empty() && !l.starts_with('#') && !l.contains("://"))
        .map(|l| {
            let mut p = PathBuf::new();
            for c in base.join(l).components() {
                match c {
                    Component::CurDir => {}
                    Component::ParentDir => {
                        p.pop();
                    }
                    c => p.push(c),
                }
            }
            p
        })
        .filter(|p| seen.insert(p.to_string_lossy().to_lowercase()))
        .collect())
}

pub fn extension(utf8: bool) -> &'static str {
    if utf8 {
        "m3u8"
    } else {
        "m3u"
    }
}
