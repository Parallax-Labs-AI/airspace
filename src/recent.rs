use serde_json::{Value, json};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Debug)]
pub(super) struct ClosedTab {
    pub url: String,
    pub space: u32,
    pub pin: Option<String>,
}
#[derive(Default)]
pub(super) struct RecentlyClosed {
    entries: Vec<Vec<ClosedTab>>,
}
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("recently-closed.json"),
    )
}
fn valid(url: &str) -> bool {
    url.len() <= 4096
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && url::Url::parse(url).is_ok_and(|u| {
            if matches!(u.scheme(), "http" | "https") {
                return u.host_str().is_some();
            }
            u.scheme() == "file"
                && u.to_file_path()
                    .ok()
                    .and_then(|p| {
                        p.extension()
                            .and_then(|e| e.to_str())
                            .map(str::to_ascii_lowercase)
                    })
                    .is_some_and(|e| matches!(e.as_str(), "htm" | "html" | "xhtml" | "xht" | "pdf"))
        })
}
impl RecentlyClosed {
    pub fn load() -> Self {
        let Some(data) = path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        else {
            return Self::default();
        };
        let entries = data
            .as_array()
            .into_iter()
            .flatten()
            .take(32)
            .filter_map(|entry| {
                let tabs = entry
                    .as_array()?
                    .iter()
                    .take(100)
                    .filter_map(|tab| {
                        let url = tab["url"].as_str()?;
                        if !valid(url) {
                            return None;
                        }
                        Some(ClosedTab {
                            url: url.into(),
                            space: tab["space"]
                                .as_u64()
                                .and_then(|v| u32::try_from(v).ok())
                                .unwrap_or(1),
                            pin: tab["pin"].as_str().filter(|p| valid(p)).map(str::to_owned),
                        })
                    })
                    .collect::<Vec<_>>();
                (!tabs.is_empty()).then_some(tabs)
            })
            .collect();
        Self { entries }
    }
    pub fn push(&mut self, tabs: Vec<ClosedTab>) {
        let tabs = tabs
            .into_iter()
            .filter(|t| valid(&t.url))
            .take(100)
            .collect::<Vec<_>>();
        if tabs.is_empty() {
            return;
        }
        self.entries.insert(0, tabs);
        self.entries.truncate(32);
    }
    pub fn pop(&mut self) -> Option<Vec<ClosedTab>> {
        if self.entries.is_empty() {
            None
        } else {
            Some(self.entries.remove(0))
        }
    }
    pub fn clear(&mut self) {
        self.entries.clear();
    }
    pub fn save(&self) -> io::Result<()> {
        let p = path().ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?;
        fs::create_dir_all(p.parent().unwrap())?;
        let value = self
            .entries
            .iter()
            .map(|entry| {
                entry
                    .iter()
                    .map(|t| json!({"url":t.url,"space":t.space,"pin":t.pin}))
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let temporary = p.with_extension("tmp");
        fs::write(&temporary, serde_json::to_vec(&value)?)?;
        fs::rename(temporary, p)
    }
    pub fn clear_file() -> io::Result<()> {
        if let Some(p) = path() {
            match fs::remove_file(p) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => (),
            }
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unsupported_local_paths_are_not_remembered() {
        let mut r = RecentlyClosed::default();
        r.push(vec![
            ClosedTab {
                url: "file:///secret".into(),
                space: 1,
                pin: None,
            },
            ClosedTab {
                url: "https://example.com".into(),
                space: 2,
                pin: None,
            },
        ]);
        let entry = r.pop().unwrap();
        assert_eq!(entry.len(), 1);
        assert_eq!(entry[0].space, 2);
        assert!(r.pop().is_none());
    }
}
