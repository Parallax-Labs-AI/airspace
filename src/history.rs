use std::{fs, io, path::PathBuf};

use serde_json::{Value, json};

const MAX_ENTRIES: usize = 50_000;
const MAX_SUGGESTIONS: usize = 500;
const MAX_URL_BYTES: usize = 4096;
const MAX_ICON_BYTES: usize = 16 * 1024;

#[derive(Default)]
pub(super) struct History {
    entries: Vec<Visit>,
}

struct Visit {
    url: String,
    title: String,
    count: u32,
    favicon: Option<String>,
}

fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("history.json"),
    )
}

fn eligible(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty()
        && !authority.contains(['@', '\\'])
        && url.len() <= MAX_URL_BYTES
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
}

fn origin(url: &str) -> &str {
    let Some((scheme, rest)) = url.split_once("://") else {
        return "";
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    &url[..scheme.len() + 3 + authority.len()]
}

fn valid_icon(icon: &str) -> bool {
    icon.len() <= MAX_ICON_BYTES && icon.starts_with("data:image/png;base64,")
}

impl History {
    pub(super) fn load() -> Self {
        let entries = path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<Value>>(&bytes).ok())
            .unwrap_or_default()
            .into_iter()
            .filter_map(|item| {
                let url = item["url"].as_str()?;
                if !eligible(url) {
                    return None;
                }
                Some(Visit {
                    url: url.to_owned(),
                    title: item["title"]
                        .as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(160)
                        .collect(),
                    count: item["count"].as_u64()?.clamp(1, u32::MAX as u64) as u32,
                    favicon: item["favicon"]
                        .as_str()
                        .filter(|icon| valid_icon(icon))
                        .map(str::to_owned),
                })
            })
            .take(MAX_ENTRIES)
            .collect();
        Self { entries }
    }

    pub(super) fn record(&mut self, url: &str, title: &str) -> bool {
        if !eligible(url) {
            return false;
        }
        let previous = self
            .entries
            .iter()
            .position(|visit| visit.url == url)
            .map(|index| self.entries.remove(index));
        self.entries.insert(
            0,
            Visit {
                url: url.to_owned(),
                title: title.chars().take(160).collect(),
                count: previous
                    .as_ref()
                    .map_or(1, |visit| visit.count.saturating_add(1)),
                favicon: previous.and_then(|visit| visit.favicon),
            },
        );
        self.entries.truncate(MAX_ENTRIES);
        true
    }

    pub(super) fn suggestions(&self) -> Value {
        self.entries_json(MAX_SUGGESTIONS)
    }
    pub(super) fn all_entries(&self) -> Value {
        self.entries_json(MAX_ENTRIES)
    }
    fn entries_json(&self, limit: usize) -> Value {
        json!(
            self.entries
                .iter()
                .take(limit)
                .map(|visit| json!({
                    "url": visit.url, "title": visit.title, "count": visit.count,
                }))
                .collect::<Vec<_>>()
        )
    }

    pub(super) fn remember_favicon(&mut self, url: &str, icon: &str) -> bool {
        if !eligible(url) || !valid_icon(icon) {
            return false;
        }
        let site = origin(url);
        let mut visits = self
            .entries
            .iter_mut()
            .filter(|visit| origin(&visit.url) == site);
        let Some(latest) = visits.next() else {
            return false;
        };
        if latest.favicon.as_deref() == Some(icon) {
            return false;
        }
        latest.favicon = Some(icon.to_owned());
        for visit in visits {
            visit.favicon = None;
        }
        true
    }

    pub(super) fn favicons(&self) -> Value {
        Value::Object(
            self.entries
                .iter()
                .filter_map(|visit| {
                    Some((
                        origin(&visit.url).to_owned(),
                        json!(visit.favicon.as_ref()?),
                    ))
                })
                .collect(),
        )
    }

    pub(super) fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension("tmp");
        let data = self.entries.iter().map(|visit| json!({
            "url": visit.url, "title": visit.title, "count": visit.count, "favicon": visit.favicon,
        })).collect::<Vec<_>>();
        fs::write(&temporary, json!(data).to_string())?;
        fs::rename(temporary, path)
    }

    pub(super) fn clear(&mut self) -> io::Result<()> {
        if let Some(path) = path() {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        self.entries.clear();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn favicons_are_available_per_origin_after_revisiting() {
        let mut history = History::default();
        let icon = "data:image/png;base64,AA==";
        history.record("https://example.org/docs", "Docs");
        history.record("https://example.org/", "Home");
        assert!(history.remember_favicon("https://example.org/docs", icon));
        assert!(!history.remember_favicon("http://example.org/", icon));
        history.record("https://example.org/", "Home");
        assert_eq!(history.favicons(), json!({"https://example.org": icon}));
    }

    #[test]
    fn repeated_visits_move_up_and_private_urls_are_excluded() {
        let mut history = History::default();
        assert!(history.record("https://example.org/", "Example"));
        assert!(history.record("https://other.org/", "Other"));
        assert!(history.record("https://example.org/", "Updated"));
        for url in [
            "airspace://home/",
            "file:///private",
            "https://user:pass@example.org/",
        ] {
            assert!(!history.record(url, ""));
        }
        assert_eq!(
            history.suggestions(),
            json!([
                {"url":"https://example.org/","title":"Updated","count":2},
                {"url":"https://other.org/","title":"Other","count":1},
            ])
        );
    }
}
