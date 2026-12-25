use std::{fs, path::PathBuf};

pub(super) const SITES: [(&str, &str, &str); 6] = [
    ("youtube", "YouTube", "https://www.youtube.com/"),
    ("x", "X", "https://x.com/"),
    ("tiktok", "TikTok", "https://www.tiktok.com/"),
    ("instagram", "Instagram", "https://www.instagram.com/"),
    ("spotify", "Spotify", "https://open.spotify.com/"),
    ("twitch", "Twitch", "https://www.twitch.tv/"),
];

fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("starter-pins.txt"),
    )
}

pub(super) fn parse(value: &str) -> Vec<&'static str> {
    SITES
        .iter()
        .filter_map(|(id, _, _)| value.split(',').any(|part| part == *id).then_some(*id))
        .collect()
}

pub(super) fn load() -> Option<Vec<&'static str>> {
    Some(parse(&fs::read_to_string(path()?).ok()?))
}

pub(super) fn save(ids: &[&str]) -> std::io::Result<()> {
    let path =
        path().ok_or_else(|| std::io::Error::other("Cannot find the Airspace settings folder"))?;
    fs::create_dir_all(path.parent().expect("settings file has a parent"))?;
    fs::write(path, ids.join(","))
}

pub(super) fn clear() -> std::io::Result<()> {
    if let Some(path) = path() {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

pub(super) fn id_for_url(address: &str) -> Option<&'static str> {
    let url = url::Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let host = url.host_str()?.trim_start_matches("www.");
    SITES.iter().find_map(|(id, _, site)| {
        let site = url::Url::parse(site).ok()?;
        (site.host_str()?.trim_start_matches("www.") == host).then_some(*id)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_sites_are_allowlisted_and_deduplicated() {
        assert_eq!(
            parse("spotify,youtube,youtube,unknown"),
            vec!["youtube", "spotify"]
        );
        assert!(parse("").is_empty());
        assert_eq!(
            id_for_url("https://www.youtube.com/watch?v=1"),
            Some("youtube")
        );
        assert_eq!(id_for_url("https://youtube.com.example.org/"), None);
    }
}
