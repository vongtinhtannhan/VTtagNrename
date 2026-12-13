//! Export tag data to CSV, tab-delimited text, HTML, XML and XLSX; import edited XLSX back.

use crate::fields::{Field, ALL};
use crate::track::Track;
use std::collections::BTreeMap;
use std::path::Path;

pub const FORMATS: &[&str] = &["XLSX (Excel)", "CSV", "HTML", "XML", "Text (tab delimited)"];
pub const FORMAT_EXT: &[&str] = &["xlsx", "csv", "html", "xml", "txt"];

pub const EXTRA_COLUMNS: &[&str] = &[
    "Path", "File name", "Folder", "Bitrate", "Play time", "Size", "Sample rate", "Bit depth", "Channels", "Cover size",
    "Cover dimensions", "Cover format", "Tag version", "File type", "Encoder", "Codec", "Bitrate mode",
];

pub fn all_columns() -> Vec<String> {
    let mut v: Vec<String> = EXTRA_COLUMNS.iter().map(|s| s.to_string()).collect();
    v.extend(ALL.iter().map(|f| f.label().to_string()));
    v
}

pub fn default_export_columns() -> Vec<String> {
    ["Path", "Artist", "Title", "Album", "Year", "Track #", "Genre", "Comment", "Bitrate", "Play time"].iter().map(|s| s.to_string()).collect()
}

pub fn size_text(b: u64) -> String {
    if b >= 1 << 20 {
        format!("{:.2} MB", b as f64 / (1u64 << 20) as f64)
    } else {
        format!("{} KB", (b + 1023) / 1024)
    }
}

pub fn column_value(t: &Track, col: &str) -> String {
    match col {
        "Path" => t.path.to_string_lossy().to_string(),
        "File name" => t.file_name(),
        "Folder" => t.folder().to_string_lossy().to_string(),
        "Bitrate" => if t.bitrate > 0 { t.bitrate.to_string() } else { String::new() },
        "Play time" => t.play_time(),
        "Size" => size_text(t.size),
        "Sample rate" => if t.sample_rate > 0 { t.sample_rate.to_string() } else { String::new() },
        "Bit depth" => if t.bit_depth > 0 { t.bit_depth.to_string() } else { String::new() },
        "Channels" => if t.channels > 0 { t.channels.to_string() } else { String::new() },
        "Cover size" => if t.cover.count > 0 { size_text(t.cover.bytes as u64) } else { String::new() },
        "Cover dimensions" => if t.cover.width > 0 { format!("{}x{}", t.cover.width, t.cover.height) } else { String::new() },
        "Cover format" => if t.cover.count > 0 { t.cover.format.clone() } else { String::new() },
        "Tag version" => t.tag_types.join(", "),
        "File type" => t.file_type.clone(),
        "Codec"=>t.codec.clone(),
        "Bitrate mode"=>t.bitrate_mode.clone(),
        "Encoder" => t.encoder.clone(),
        _ => match Field::from_key_name(col) {
            Some(f) => t.get(f).to_string(),
            None => String::new(),
        },
    }
}

fn csv_escape(s: &str, sep: char) -> String {
    if s.contains(sep) || s.contains('"') || s.contains('\n') || s.contains('\r') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn xml_tag(col: &str) -> String {
    let mut s: String = col.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    if s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        s.insert(0, '_');
    }
    s
}

pub fn export(tracks: &[&Track], cols: &[String], format: usize, path: &Path) -> Result<(), String> {
    if format == 0 { return export_xlsx(tracks, cols, path); }
    let temp = tempfile::NamedTempFile::new_in(path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))
        .map_err(|e| e.to_string())?;
    write_text(temp.as_file(), tracks, cols, format).map_err(|e| e.to_string())?;
    temp.persist(path).map_err(|e| e.to_string())?;
    Ok(())
}

fn write_text(file: &std::fs::File, tracks: &[&Track], cols: &[String], format: usize) -> std::io::Result<()> {
    use std::io::{BufWriter, Write};
    let mut out = BufWriter::new(file);
    match format {
        1 | 4 => {
            let sep = if format == 1 { ',' } else { '\t' };
            write!(out, "\u{feff}")?;
            for row in std::iter::once(None).chain(tracks.iter().copied().map(Some)) {
                for (i, c) in cols.iter().enumerate() {
                    if i > 0 { write!(out, "{sep}")?; }
                    let value = row.map(|t| column_value(t, c));
                    write!(out, "{}", csv_escape(value.as_deref().unwrap_or(c), sep))?;
                }
                write!(out, "\r\n")?;
            }
        }
        2 => {
            out.write_all(b"<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><title>Music files</title>\n<style>body{font-family:Segoe UI,Arial,sans-serif;font-size:13px}table{border-collapse:collapse}th{background:#dde6f5}td,th{border:1px solid #b8c4d8;padding:3px 6px;text-align:left}tr:nth-child(even){background:#f4f7fc}</style></head><body>\n")?;
            write!(out, "<p>{} files</p>\n<table>\n<tr>", tracks.len())?;
            for c in cols { write!(out, "<th>{}</th>", xml_escape(c))?; }
            writeln!(out, "</tr>")?;
            for t in tracks {
                write!(out, "<tr>")?;
                for c in cols { write!(out, "<td>{}</td>", xml_escape(&column_value(t, c)))?; }
                writeln!(out, "</tr>")?;
            }
            writeln!(out, "</table></body></html>")?;
        }
        3 => {
            writeln!(out, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<files>")?;
            for t in tracks {
                writeln!(out, "  <file>")?;
                for c in cols { writeln!(out, "    <{0}>{1}</{0}>", xml_tag(c), xml_escape(&column_value(t, c)))?; }
                writeln!(out, "  </file>")?;
            }
            writeln!(out, "</files>")?;
        }
        _ => return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, "Unknown export format")),
    }
    out.flush()
}

fn export_xlsx(tracks: &[&Track], cols: &[String], path: &Path) -> Result<(), String> {
    use rust_xlsxwriter::{Format, Workbook};
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet();
    let bold = Format::new().set_bold();
    for (c, name) in cols.iter().enumerate() {
        ws.write_string_with_format(0, c as u16, name, &bold).map_err(|e| e.to_string())?;
    }
    for (r, t) in tracks.iter().enumerate() {
        for (c, name) in cols.iter().enumerate() {
            ws.write_string((r + 1) as u32, c as u16, column_value(t, name)).map_err(|e| e.to_string())?;
        }
    }
    let _ = ws.autofit();
    wb.save(path).map_err(|e| e.to_string())
}

/// Rows read back from an XLSX file: each row's file path and the tag fields it sets.
pub struct ImportRow {
    pub path: String,
    pub file_name: String,
    pub values: BTreeMap<Field, String>,
}

pub fn import_xlsx(path: &Path) -> Result<Vec<ImportRow>, String> {
    if path.extension().is_some_and(|e|e.eq_ignore_ascii_case("csv")){
        let mut reader=csv::Reader::from_path(path).map_err(|e|e.to_string())?;
        let header=reader.headers().map_err(|e|e.to_string())?.clone();
        if !header.iter().any(|h|matches!(h,"Path"|"File name")) {return Err(crate::i18n::tr("CSV needs a Path or File name column.").into());}
        let mut rows=vec![];
        for line in reader.records(){
            let line=line.map_err(|e|e.to_string())?;
            let mut r=ImportRow{path:String::new(),file_name:String::new(),values:BTreeMap::new()};
            for (key,v) in header.iter().zip(line.iter()){
                match key{"Path"=>r.path=v.into(),"File name"=>r.file_name=v.into(),_=>if let Some(f)=Field::from_key_name(key){r.values.insert(f,v.into());}}
            }
            if !r.path.is_empty()||!r.file_name.is_empty(){rows.push(r);}
        }
        return Ok(rows)
    }
    use calamine::{open_workbook_auto, Data, Reader};
    let mut wb = open_workbook_auto(path).map_err(|e| e.to_string())?;
    let name = wb.sheet_names().first().cloned().ok_or("The file has no sheets")?;
    let range = wb.worksheet_range(&name).map_err(|e| e.to_string())?;
    let mut rows = range.rows();
    let header: Vec<String> = rows.next().ok_or("The sheet is empty")?.iter().map(|c| c.to_string()).collect();
    let cell = |d: &Data| -> String {
        match d {
            Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
            other => other.to_string(),
        }
    };
    let mut out = vec![];
    for row in rows {
        let mut r = ImportRow { path: String::new(), file_name: String::new(), values: BTreeMap::new() };
        for (i, h) in header.iter().enumerate() {
            let v = row.get(i).map(cell).unwrap_or_default();
            match h.as_str() {
                "Path" => r.path = v,
                "File name" => r.file_name = v,
                _ => {
                    if let Some(f) = Field::from_key_name(h) {
                        r.values.insert(f, v);
                    }
                }
            }
        }
        if !r.path.is_empty() || !r.file_name.is_empty() {
            out.push(r);
        }
    }
    Ok(out)
}
