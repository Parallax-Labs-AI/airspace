use std::{
    fs, io,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
};

pub(super) fn root() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Airspace"))
}

pub(super) const ITEMS: [&str; 7] = [
    "preferences",
    "history",
    "siteData",
    "workspaces",
    "wallpaper",
    "ai",
    "downloads",
];

pub(super) fn parse(value: &str) -> Option<Vec<String>> {
    let items: Vec<String> = serde_json::from_str(value).ok()?;
    if items.is_empty()
        || items.len() > ITEMS.len()
        || items.iter().any(|item| !ITEMS.contains(&item.as_str()))
    {
        return None;
    }
    let mut unique = Vec::new();
    for item in items {
        if !unique.contains(&item) {
            unique.push(item);
        }
    }
    Some(unique)
}

fn reject_reparse_directory(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_attributes() & 0x400 != 0 => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "Refusing to clear a redirected data directory",
        )),
        Ok(_) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

pub(super) fn queue_site_data(root: &Path) -> io::Result<()> {
    fs::create_dir_all(root)?;
    let _ = fs::remove_file(root.join("reset-site-data.failed"));
    fs::write(root.join("reset-site-data.pending"), b"1")
}

pub(super) fn note_site_data_failure(root: &Path) {
    let _ = fs::write(root.join("reset-site-data.failed"), b"1");
}
pub(super) fn site_data_failed(root: &Path) -> bool {
    root.join("reset-site-data.failed").is_file()
}

pub(super) fn site_data_pending(root: &Path) -> bool {
    root.join("reset-site-data.pending").is_file()
}

// This runs before CEF starts. Do not remove a live Chromium profile.
pub(super) fn apply_pending_site_data(root: &Path) -> io::Result<bool> {
    let marker = root.join("reset-site-data.pending");
    if !marker.is_file() {
        return Ok(false);
    }
    reject_reparse_directory(root)?;
    reject_reparse_directory(&root.join("CEF"))?;
    match fs::remove_dir_all(root.join("CEF")) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    fs::remove_file(marker)?;
    let _ = fs::remove_file(root.join("reset-site-data.failed"));
    Ok(true)
}

pub(super) fn clear_ai_cache(root: &Path) -> io::Result<()> {
    const MODELS: [&str; 4] = [
        "parallax-2.6-mini.Q4_K_M.gguf",
        "parallax-2.6-mini.Q3_K_M.gguf",
        "parallax-2.6-mini.Q2_K.gguf",
        "parallax-2.5-mini-mmproj.gguf",
    ];
    let cache = root.join("models");
    reject_reparse_directory(root)?;
    reject_reparse_directory(&cache)?;
    match fs::read_dir(&cache) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let owned = MODELS.iter().any(|model| {
                    name == *model
                        || (name.starts_with(&format!("{model}.")) && name.ends_with(".part"))
                });
                if owned && entry.file_type()?.is_file() {
                    fs::remove_file(entry.path())?;
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    // Leave unrelated or user-supplied files alone.
    match fs::remove_dir(cache) {
        Ok(()) => {}
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::DirectoryNotEmpty
            ) => {}
        Err(e) => return Err(e),
    }
    match fs::read_dir(root) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry?;
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with("llama-server-")
                    && name.ends_with(".log")
                    && entry.file_type()?.is_file()
                {
                    fs::remove_file(entry.path())?;
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reset_plan_is_explicit_and_allowlisted() {
        assert_eq!(
            parse(r#"["history","history","siteData"]"#).unwrap(),
            vec!["history", "siteData"]
        );
        assert!(parse("[]").is_none());
        assert!(parse(r#"["../../other"]"#).is_none());
    }
    #[test]
    fn ai_reset_does_not_remove_unrelated_files() {
        let root =
            std::env::temp_dir().join(format!("airspace-ai-reset-test-{}", std::process::id()));
        fs::create_dir_all(root.join("models")).unwrap();
        fs::write(
            root.join("models").join("parallax-2.6-mini.Q4_K_M.gguf"),
            b"x",
        )
        .unwrap();
        fs::write(root.join("models").join("personal-model.gguf"), b"x").unwrap();
        fs::write(root.join("llama-server-test.log"), b"x").unwrap();
        fs::write(root.join("keep"), b"x").unwrap();
        clear_ai_cache(&root).unwrap();
        assert!(
            !root
                .join("models")
                .join("parallax-2.6-mini.Q4_K_M.gguf")
                .exists()
        );
        assert!(root.join("models").join("personal-model.gguf").exists());
        assert!(!root.join("llama-server-test.log").exists());
        assert!(root.join("keep").exists());
        fs::remove_file(root.join("keep")).unwrap();
        fs::remove_file(root.join("models").join("personal-model.gguf")).unwrap();
        fs::remove_dir(root.join("models")).unwrap();
        fs::remove_dir(root).unwrap();
    }

    #[test]
    fn site_data_reset_only_removes_the_managed_profile() {
        let root = std::env::temp_dir().join(format!("airspace-reset-test-{}", std::process::id()));
        fs::create_dir_all(root.join("CEF")).unwrap();
        fs::write(root.join("CEF").join("data"), b"x").unwrap();
        fs::write(root.join("keep"), b"x").unwrap();
        queue_site_data(&root).unwrap();
        assert!(apply_pending_site_data(&root).unwrap());
        assert!(!root.join("CEF").exists());
        assert!(root.join("keep").exists());
        fs::remove_file(root.join("keep")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
