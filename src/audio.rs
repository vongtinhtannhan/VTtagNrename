//! Local decoder for a bounded mono PCM excerpt. No remote input protocols.
use crate::i18n::tr;
use std::{
    io::Read,
    path::Path,
    process::{Command, Stdio},
    time::{Duration, Instant},
};
const RATE: u32 = 11025;
fn decoder(path: &Path) -> Command {
    let mut cmd =
        Command::new(std::env::var_os("TAGRENAME_FFMPEG").unwrap_or_else(|| "ffmpeg".into()));
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    cmd.args([
        "-nostdin",
        "-v",
        "error",
        "-protocol_whitelist",
        "file",
        "-format_whitelist",
        "mp3,flac,mov,mp4,m4a,3gp,3g2,mj2,ogg,wav,ape,asf,aac,wv,matroska,webm",
        "-i",
    ])
    .arg(path)
    .env_remove("ACOUSTID_APP_KEY")
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    cmd
}

/// Deliver bounded blocks of native-rate PCM without buffering a whole song.
pub fn stream(
    path: &Path,
    channels: u32,
    rate: u32,
    stop: impl Fn() -> bool,
    mut process: impl FnMut(&[f32]) -> Result<(), String>,
) -> Result<(), String> {
    use std::sync::mpsc::{sync_channel, RecvTimeoutError};
    let bad = || tr("Audio too short or unsupported").to_string();
    let mut child = decoder(path)
        .args([
            "-xerror",
            "-map",
            "0:a:0",
            "-ac",
            &channels.to_string(),
            "-ar",
            &rate.to_string(),
            "-f",
            "f32le",
            "pipe:1",
        ])
        .spawn()
        .map_err(|_| tr("Install FFmpeg or set TAGRENAME_FFMPEG").to_string())?;
    let mut stdout = child.stdout.take().unwrap();
    let (tx, rx) = sync_channel(3);
    let reader = std::thread::spawn(move || -> std::io::Result<()> {
        let mut buf = [0u8; 32768];
        let mut left = 0;
        loop {
            let n = stdout.read(&mut buf[left..])?;
            if n == 0 {
                return if left == 0 {
                    Ok(())
                } else {
                    Err(std::io::ErrorKind::UnexpectedEof.into())
                };
            }
            let end = n + left;
            let align = channels as usize * 4;
            let count = end - end % align;
            let samples = buf[..count]
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
                .collect::<Vec<_>>();
            if tx.send(samples).is_err() {
                return Ok(());
            }
            buf.copy_within(count..end, 0);
            left = end - count;
        }
    });
    let mut last = Instant::now();
    let result = loop {
        if stop() {
            break Err(tr("Cancelled").into());
        }
        if last.elapsed() > Duration::from_secs(40) {
            break Err(bad());
        }
        match rx.recv_timeout(Duration::from_millis(40)) {
            Ok(samples) => {
                if let Err(e) = process(&samples) {
                    break Err(e);
                }
                // The listener may have paused for a long time.
                last = Instant::now();
            }
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => match child.try_wait() {
                Ok(Some(status)) if status.success() => break Ok(()),
                Ok(None) => std::thread::sleep(Duration::from_millis(10)),
                _ => break Err(bad()),
            },
        }
    };
    drop(rx);
    if result.is_err() {
        let _ = child.kill();
    }
    let _ = child.wait();
    let read = reader.join();
    result?;
    read.map_err(|_| bad())?.map_err(|_| bad())
}
pub fn excerpt(path: &Path) -> Result<Vec<i16>, String> {
    let bad = || tr("Audio too short or unsupported").to_string();
    let mut child = decoder(path)
        .args([
            "-map", "0:a:0", "-t", "120", "-ac", "1", "-ar", "11025", "-f", "s16le", "pipe:1",
        ])
        .spawn()
        .map_err(|_| tr("Install FFmpeg or set TAGRENAME_FFMPEG").to_string())?;
    let pipe = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut data = vec![];
        pipe.take(120 * RATE as u64 * 2 + 2)
            .read_to_end(&mut data)
            .map(|_| data)
    });
    let start = Instant::now();
    loop {
        if crate::provider::cancelled() || start.elapsed() > Duration::from_secs(40) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(tr("Cancelled").into());
        }
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(None) => std::thread::sleep(Duration::from_millis(30)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(bad());
            }
        }
    }
    let data = reader.join().map_err(|_| bad())?.map_err(|_| bad())?;
    if data.len() < RATE as usize * 16 {
        return Err(bad());
    }
    Ok(data
        .chunks_exact(2)
        .map(|p| i16::from_le_bytes([p[0], p[1]]))
        .collect())
}
pub fn fingerprint(path: &Path) -> Result<String, String> {
    use base64::Engine;
    use rusty_chromaprint::{Configuration, FingerprintCompressor, Fingerprinter};
    let samples = excerpt(path)?;
    let config = Configuration::preset_test2();
    let mut fp = Fingerprinter::new(&config);
    fp.start(RATE, 1)
        .map_err(|_| tr("Audio too short or unsupported").to_string())?;
    for block in samples.chunks(8192) {
        if crate::provider::cancelled() {
            return Err(tr("Cancelled").into());
        }
        fp.consume(block);
    }
    fp.finish();
    let data = FingerprintCompressor::from(&config).compress(fp.fingerprint());
    Ok(base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(data))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_pcm() {
        let Some(exe) = std::env::var_os("TAGRENAME_TEST_FFMPEG") else {
            return;
        };
        let tmp = tempfile::tempdir().unwrap();
        for ext in ["mp3", "flac", "m4a"] {
            let p = tmp.path().join(format!("Đường về.{ext}"));
            assert!(Command::new(&exe)
                .args([
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=frequency=523:duration=12"
                ])
                .arg(&p)
                .status()
                .unwrap()
                .success());
            let fp = fingerprint(&p).unwrap();
            assert!(!fp.is_empty());
            assert_eq!(fp, fingerprint(&p).unwrap());
        }
    }
}
