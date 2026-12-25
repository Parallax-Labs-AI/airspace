use std::ffi::c_void;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHGetKnownFolderPath(id: &Guid, flags: u32, token: *mut c_void, path: *mut *mut u16) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoTaskMemFree(memory: *mut c_void);
}

pub(super) fn default_folder() -> PathBuf {
    const DOWNLOADS: Guid = Guid(
        0x374de290,
        0x123f,
        0x4565,
        [0x91, 0x64, 0x39, 0xc4, 0x92, 0x5e, 0x46, 0x7b],
    );
    let mut ptr = std::ptr::null_mut();
    // Windows returns a NUL-terminated UTF-16 path allocated with CoTaskMemAlloc.
    let result = unsafe { SHGetKnownFolderPath(&DOWNLOADS, 0, std::ptr::null_mut(), &mut ptr) };
    if result >= 0 && !ptr.is_null() {
        let mut len = 0;
        unsafe {
            while *ptr.add(len) != 0 {
                len += 1;
            }
            let folder = std::ffi::OsString::from_wide(std::slice::from_raw_parts(ptr, len));
            CoTaskMemFree(ptr.cast());
            return PathBuf::from(folder);
        }
    }
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Downloads")
}

fn config() -> io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?;
    Ok(PathBuf::from(base)
        .join("Airspace")
        .join("download-folder.json"))
}

pub(super) fn load_folder() -> PathBuf {
    config()
        .ok()
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<PathBuf>(&bytes).ok())
        .filter(|path| path.is_absolute())
        .unwrap_or_else(default_folder)
}

pub(super) fn save_folder(folder: &Path) -> io::Result<()> {
    let config = config()?;
    let temporary = config.with_extension("tmp");
    if let Some(parent) = config.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(&temporary, serde_json::to_vec(folder)?)?;
    std::fs::rename(temporary, config)
}

pub(super) fn destination(folder: &Path, suggested: &str) -> PathBuf {
    let name = Path::new(suggested)
        .file_name()
        .and_then(|name| name.to_str())
        .map(|name| name.trim_end_matches([' ', '.']))
        .filter(|name| !name.is_empty() && !name.contains([':', '*', '?', '"', '<', '>', '|']))
        .unwrap_or("download");
    folder.join(name)
}

pub(super) fn unused_destination(
    destination: PathBuf,
    reserved: &mut std::collections::HashSet<PathBuf>,
) -> PathBuf {
    let stem = destination
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy();
    let extension = destination
        .extension()
        .map(|ext| format!(".{}", ext.to_string_lossy()))
        .unwrap_or_default();
    let mut candidate = destination.clone();
    let mut suffix = 1;
    while candidate.exists() || reserved.contains(&candidate) {
        candidate.set_file_name(format!("{stem} ({suffix}){extension}"));
        suffix += 1;
    }
    reserved.insert(candidate.clone());
    candidate
}
