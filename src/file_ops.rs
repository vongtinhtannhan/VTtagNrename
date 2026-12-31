use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[cfg(windows)]
fn wide(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let mut words: Vec<_> = path.as_os_str().encode_wide().collect();
    if words.contains(&0) {
        return Err(io::Error::from(io::ErrorKind::InvalidInput));
    }
    words.push(0);
    Ok(words)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FileId(u64, u64, Option<std::time::SystemTime>);

pub fn file_id(path: &Path) -> io::Result<FileId> {
    let mut open = fs::OpenOptions::new();
    open.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Needed to open a folder.
        open.custom_flags(windows_sys::Win32::Storage::FileSystem::FILE_FLAG_BACKUP_SEMANTICS);
    }
    let file = open.open(path)?;
    id_from_file(&file,&file.metadata()?)
}
pub(crate) fn id_from_file(file:&fs::File,meta:&fs::Metadata)->io::Result<FileId>{
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        };
        let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
        if unsafe { GetFileInformationByHandle(file.as_raw_handle(), &mut info) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let index = (u64::from(info.nFileIndexHigh) << 32) | u64::from(info.nFileIndexLow);
        Ok(FileId(
            info.dwVolumeSerialNumber.into(),
            index,
            meta.created().ok(),
        ))
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        Ok(FileId(meta.dev(), meta.ino(), meta.created().ok()))
    }
    #[cfg(not(any(windows, unix)))]
    Err(io::ErrorKind::Unsupported.into())
}

pub fn verify(path: &Path, expected: Option<FileId>) -> Result<(), String> {
    let actual = file_id(path).map_err(|e| e.to_string())?;
    if Some(actual) != expected {
        return Err(crate::i18n::tr("Cannot verify the original file. Operation skipped.").into());
    }
    Ok(())
}

// Publish a complete sibling without replacing a competing destination.
pub fn copy_new(source: &Path, target: &Path) -> io::Result<()> {
    let temp = tempfile::Builder::new()
        .prefix(".tagrename-")
        .tempfile_in(target.parent().unwrap_or(Path::new(".")))?
        .into_temp_path();
    fs::copy(source, &temp)?;
    rename_new(&temp, target)
}

pub fn move_new(source: &Path, target: &Path) -> io::Result<()> {
    match rename_new(source, target) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            let id = file_id(source)?;
            copy_new(source, target)?;
            if file_id(source)? != id {
                return Err(io::Error::other(crate::i18n::tr(
                    "Cannot verify the original file. Operation skipped.",
                )));
            }
            fs::remove_file(source)
        }
        result => result,
    }
}

pub fn rename_new(source: &Path, target: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let (src, dst) = (wide(source)?, wide(target)?);
        // No REPLACE_EXISTING flag. The filesystem decides case-only renames.
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::MoveFileExW(src.as_ptr(), dst.as_ptr(), 0)
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    }
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        renameat_with(CWD, source, CWD, target, RenameFlags::NOREPLACE).map_err(Into::into)
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        Err(io::Error::from(io::ErrorKind::Unsupported))
    }
}

/// Names used for a file on its way to another name; never shown or left behind.
pub const TEMP_PREFIX: &str = ".tagrename-";

pub fn is_temp(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(TEMP_PREFIX))
}

pub fn create_parents(path: &Path, created: &mut Vec<PathBuf>) -> io::Result<()> {
    if path.is_dir() || path.as_os_str().is_empty() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        create_parents(parent, created)?;
    }
    match fs::create_dir(path) {
        Ok(()) => created.push(path.to_owned()),
        Err(_) if path.is_dir() => (),
        Err(e) => return Err(e),
    }
    Ok(())
}

/// Apply a multi-step tag edit to a private sibling, publishing only on success.
pub fn edit_copy(
    path: &Path,
    keep_time: bool,
    edit: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let err = |e: io::Error| e.to_string();
    let path = fs::canonicalize(path).map_err(err)?;
    let original = file_id(&path).map_err(err)?;
    let meta = fs::metadata(&path).map_err(err)?;
    if meta.permissions().readonly() {
        return Err(io::Error::from(io::ErrorKind::PermissionDenied).to_string());
    }
    let temp = tempfile::Builder::new()
        .prefix(".tagrename-")
        .suffix(
            &path
                .extension()
                .and_then(|s| s.to_str())
                .map(|s| format!(".{s}"))
                .unwrap_or_default(),
        )
        .tempfile_in(path.parent().ok_or("Missing parent directory")?)
        .map_err(err)?
        .into_temp_path();
    fs::copy(&path, &temp).map_err(err)?;
    edit(&temp)?;
    crate::track::check(&temp)?;
    let f = fs::OpenOptions::new()
        .write(true)
        .open(&temp)
        .map_err(err)?;
    if keep_time {
        f.set_times(
            fs::FileTimes::new()
                .set_modified(meta.modified().map_err(err)?)
                .set_accessed(meta.accessed().map_err(err)?),
        )
        .map_err(err)?;
    }
    f.sync_all().map_err(err)?;
    drop(f);
    let current = fs::metadata(&path).map_err(err)?;
    if file_id(&path).map_err(err)? != original
        || current.len() != meta.len()
        || current.modified().map_err(err)? != meta.modified().map_err(err)?
    {
        return Err("File changed during edit".into());
    }
    #[cfg(windows)]
    {
        let (dst, src) = (wide(&path).map_err(err)?, wide(&temp).map_err(err)?);
        // ReplaceFile preserves the original creation time, ACL and named streams.
        if unsafe {
            windows_sys::Win32::Storage::FileSystem::ReplaceFileW(
                dst.as_ptr(),
                src.as_ptr(),
                std::ptr::null(),
                0,
                std::ptr::null(),
                std::ptr::null(),
            )
        } == 0
        {
            return Err(io::Error::last_os_error().to_string());
        }
    }
    #[cfg(not(windows))]
    temp.persist(&path).map_err(|e| e.to_string())?;
    Ok(())
}

/// Put `data` at `path`. A different file already there is first handed to `trash`;
/// if that fails it stays untouched.
pub fn replace_file(path: &Path, data: &[u8], trash: impl FnOnce(&Path) -> Result<(), String>) -> Result<(), String> {
    if path.exists() {
        if fs::read(path).is_ok_and(|old| old == data) {
            return Ok(());
        }
        trash(path)?;
    }
    write_new(path, data)
}

pub fn write_new(path:&Path,data:&[u8])->Result<(),String>{
 use std::io::Write;
 let mut tmp=tempfile::Builder::new().prefix(".tagrename-").tempfile_in(path.parent().ok_or("Missing parent")?).map_err(|e|e.to_string())?;
 tmp.write_all(data).map_err(|e|e.to_string())?;
 tmp.persist_noclobber(path).map_err(|e|format!("{} · {}",path.display(),e.error))?;
 Ok(())
}
