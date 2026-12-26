use serde_json::{Value, json};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Debug)]
pub(super) struct Workspace {
    pub id: u32,
    pub name: String,
    pub theme: usize,
    pub accent: usize,
    pub custom_accent: u32,
    pub wallpaper: usize,
    pub home: String,
    pub pinned: Vec<String>,
    pub open_pinned_on_startup: bool,
    pub startup: Vec<String>,
}
impl Workspace {
    pub fn new(id: u32, name: String, theme: usize, accent: usize, wallpaper: usize) -> Self {
        Self {
            id,
            name,
            theme,
            accent,
            custom_accent: 0xb0dc86,
            wallpaper,
            home: "airspace://home/".into(),
            pinned: Vec::new(),
            open_pinned_on_startup: false,
            startup: Vec::new(),
        }
    }
    pub fn startup_urls(&self) -> Vec<&str> {
        let mut urls = Vec::new();
        for url in self.startup.iter().chain(
            self.open_pinned_on_startup
                .then_some(self.pinned.iter())
                .into_iter()
                .flatten(),
        ) {
            if !urls.contains(&url.as_str()) {
                urls.push(url.as_str());
            }
        }
        urls
    }
    pub fn json(&self) -> Value {
        json!({"id":self.id,"name":self.name,"theme":self.theme,"accent":self.accent,"customAccent":self.custom_accent,"wallpaper":self.wallpaper,"home":self.home,"pinned":self.pinned,"openPinnedOnStartup":self.open_pinned_on_startup,"startup":self.startup})
    }
    pub fn from_json(v: &Value) -> Option<Self> {
        let id = u32::try_from(v["id"].as_u64()?).ok()?;
        let name = v["name"].as_str()?.trim();
        if name.is_empty() || name.chars().count() > 48 || name.chars().any(char::is_control) {
            return None;
        }
        let home = v["home"]
            .as_str()
            .filter(|s| valid_url(s))
            .unwrap_or("airspace://home/")
            .to_owned();
        let urls = |key: &str| -> Vec<String> {
            v[key]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|x| x.as_str())
                .filter(|s| *s != "airspace://home/" && valid_url(s))
                .take(24)
                .map(str::to_owned)
                .collect()
        };
        Some(Self {
            id,
            name: name.into(),
            theme: v["theme"].as_u64().unwrap_or(0).min(1) as usize,
            accent: v["accent"].as_u64().unwrap_or(0).min(5) as usize,
            custom_accent: v["customAccent"].as_u64().unwrap_or(0xb0dc86).min(0xffffff) as u32,
            wallpaper: v["wallpaper"].as_u64().unwrap_or(0).min(20) as usize,
            home,
            pinned: urls("pinned"),
            open_pinned_on_startup: v["openPinnedOnStartup"].as_bool().unwrap_or(false),
            startup: urls("startup"),
        })
    }
}
pub(super) fn valid_url(s: &str) -> bool {
    if s == "airspace://home/" {
        return true;
    }
    s.len() <= 2048
        && !s.chars().any(|c| c.is_control() || c.is_whitespace())
        && url::Url::parse(s).is_ok_and(|u| {
            matches!(u.scheme(), "http" | "https")
                && u.host().is_some()
                && u.username().is_empty()
                && u.password().is_none()
        })
}
#[derive(Clone)]
pub(super) struct Workspaces {
    pub active: u32,
    pub items: Vec<Workspace>,
    pub loaded: bool,
}
impl Workspaces {
    pub fn fresh(theme: usize, accent: usize, wallpaper: usize) -> Self {
        Self {
            active: 1,
            items: vec![Workspace::new(
                1,
                "Personal".into(),
                theme,
                accent,
                wallpaper,
            )],
            loaded: true,
        }
    }
    pub fn load(theme: usize, accent: usize, wallpaper: usize) -> Self {
        let fallback = || Self {
            active: 1,
            items: vec![Workspace::new(
                1,
                "Personal".into(),
                theme,
                accent,
                wallpaper,
            )],
            loaded: false,
        };
        let Some(v) = path()
            .and_then(|p| fs::read(p).ok())
            .and_then(|v| serde_json::from_slice::<Value>(&v).ok())
        else {
            return fallback();
        };
        let mut items = Vec::new();
        for w in v["workspaces"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Workspace::from_json)
            .take(20)
        {
            if !items.iter().any(|item: &Workspace| item.id == w.id) {
                items.push(w);
            }
        }
        if items.is_empty() {
            return fallback();
        }
        let active = v["active"]
            .as_u64()
            .and_then(|id| u32::try_from(id).ok())
            .filter(|id| items.iter().any(|w| w.id == *id))
            .unwrap_or(items[0].id);
        Self {
            active,
            items,
            loaded: true,
        }
    }
    pub fn current(&self) -> &Workspace {
        self.items
            .iter()
            .find(|w| w.id == self.active)
            .expect("active workspace exists")
    }
    pub fn current_mut(&mut self) -> &mut Workspace {
        self.items
            .iter_mut()
            .find(|w| w.id == self.active)
            .expect("active workspace exists")
    }
    pub fn json(&self) -> Value {
        json!({"active":self.active,"workspaces":self.items.iter().map(Workspace::json).collect::<Vec<_>>()})
    }
    pub fn save(&self) -> io::Result<()> {
        let path = path().ok_or_else(|| io::Error::other("Cannot find settings directory"))?;
        fs::create_dir_all(path.parent().expect("workspace file has parent"))?;
        let temp = path.with_extension("tmp");
        fs::write(&temp, self.json().to_string())?;
        fs::rename(temp, path)
    }
}
fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("workspaces.json"),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pinned_shortcuts_only_open_at_startup_when_enabled() {
        let mut workspace = Workspace::new(1, "Personal".into(), 0, 0, 0);
        workspace.pinned = vec!["https://example.com/".into(), "https://example.org/".into()];
        workspace.startup = vec!["https://example.com/".into()];
        assert!(!workspace.open_pinned_on_startup);
        assert_eq!(workspace.startup_urls(), vec!["https://example.com/"]);
        workspace.open_pinned_on_startup = true;
        assert_eq!(
            workspace.startup_urls(),
            vec!["https://example.com/", "https://example.org/"]
        );
        let restored = Workspace::from_json(&workspace.json()).unwrap();
        assert!(restored.open_pinned_on_startup);
        assert_eq!(
            Workspace::from_json(&json!({"id":1,"name":"old"}))
                .unwrap()
                .open_pinned_on_startup,
            false
        );
    }

    #[test]
    fn workspace_rejects_untrusted_addresses_and_invalid_fields() {
        assert!(valid_url("https://example.com/"));
        assert!(!valid_url("javascript:alert(1)"));
        assert!(!valid_url("https://user@example.com/"));
        let w=Workspace::from_json(&json!({"id":4,"name":" Work ","theme":9,"pinned":["https://example.com/","file:///x"]})).unwrap();
        assert_eq!(w.name, "Work");
        assert_eq!(w.theme, 1);
        assert_eq!(w.pinned, vec!["https://example.com/"]);
    }
}
