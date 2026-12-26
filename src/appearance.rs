use std::fs;
use std::path::PathBuf;

#[derive(Clone, Copy)]
pub(super) enum Choice {
    // Keep slot zero for existing preference indices.
    LegacyTabs,
    Theme,
    Accent,
    Density,
    Wallpaper,
    Clock,
    Navigation,
    Backdrop,
    Search,
    Welcome,
    Startup,
    LastWallpaper,
    LastClock,
    AskDownload,
    HomeButton,
    Motion,
    PageZoom,
    HistorySuggestions,
    HomeSearch,
    HighContrast,
    UiTextSize,
    FocusStyle,
    RecordHistory,
    SuggestedSites,
    AiEnabled,
    AiActions,
    AiPageContext,
    AiWebSearch,
    HomeDate,
    HomeOverlay,
    ClockPosition,
    Scrollbars,
    ClearHistoryOnExit,
    ClearSiteDataOnExit,
    ClockSeconds,
    SurfaceStyle,
    TintStrength,
    SidebarFinish,
    MemoryControl,
}

impl Choice {
    pub(super) const ALL: [Self; 39] = [
        Self::LegacyTabs,
        Self::Theme,
        Self::Accent,
        Self::Density,
        Self::Wallpaper,
        Self::Clock,
        Self::Navigation,
        Self::Backdrop,
        Self::Search,
        Self::Welcome,
        Self::Startup,
        Self::LastWallpaper,
        Self::LastClock,
        Self::AskDownload,
        Self::HomeButton,
        Self::Motion,
        Self::PageZoom,
        Self::HistorySuggestions,
        Self::HomeSearch,
        Self::HighContrast,
        Self::UiTextSize,
        Self::FocusStyle,
        Self::RecordHistory,
        Self::SuggestedSites,
        Self::AiEnabled,
        Self::AiActions,
        Self::AiPageContext,
        Self::AiWebSearch,
        Self::HomeDate,
        Self::HomeOverlay,
        Self::ClockPosition,
        Self::Scrollbars,
        Self::ClearHistoryOnExit,
        Self::ClearSiteDataOnExit,
        Self::ClockSeconds,
        Self::SurfaceStyle,
        Self::TintStrength,
        Self::SidebarFinish,
        Self::MemoryControl,
    ];

    fn key(self) -> &'static str {
        match self {
            Self::AskDownload => "ask_download",
            Self::HomeButton => "home_button",
            Self::Motion => "motion",
            Self::PageZoom => "page_zoom",
            Self::HistorySuggestions => "history_suggestions",
            Self::HomeSearch => "home_search",
            Self::HighContrast => "high_contrast",
            Self::UiTextSize => "ui_text_size",
            Self::FocusStyle => "focus_style",
            Self::RecordHistory => "record_history",
            Self::SuggestedSites => "suggested_sites",
            Self::AiEnabled => "ai_enabled",
            Self::AiActions => "ai_actions",
            Self::AiPageContext => "ai_page_context",
            Self::AiWebSearch => "ai_web_search",
            Self::HomeDate => "home_date",
            Self::HomeOverlay => "home_overlay",
            Self::ClockPosition => "clock_position",
            Self::Scrollbars => "scrollbars",
            Self::ClearHistoryOnExit => "clear_history_on_exit",
            Self::ClearSiteDataOnExit => "clear_site_data_on_exit",
            Self::ClockSeconds => "clock_seconds",
            Self::SurfaceStyle => "surface_style",
            Self::TintStrength => "tint_strength",
            Self::SidebarFinish => "sidebar_finish",
            Self::MemoryControl => "memory_control",
            Self::LegacyTabs => "tabs",
            Self::Theme => "theme",
            Self::Accent => "accent",
            Self::Density => "density",
            Self::Wallpaper => "wallpaper",
            Self::LastWallpaper => "last_wallpaper",
            Self::LastClock => "last_clock",
            Self::Clock => "clock",
            Self::Navigation => "navigation",
            Self::Startup => "startup",
            Self::Welcome => "welcome",
            Self::Search => "search",
            Self::Backdrop => "backdrop",
        }
    }

    pub(super) fn options(self) -> &'static [&'static str] {
        match self {
            Self::AskDownload => &["Ask where to save", "Save to folder"],
            Self::HomeButton => &["Hidden", "Shown"],
            Self::Motion => &["Follow system", "Reduce motion"],
            Self::PageZoom => &["100%", "80%", "90%", "110%", "125%", "150%", "175%", "200%"],
            Self::HistorySuggestions
            | Self::RecordHistory
            | Self::SuggestedSites
            | Self::AiEnabled
            | Self::AiActions
            | Self::AiPageContext
            | Self::AiWebSearch => &["On", "Off"],
            Self::HomeSearch => &["Hidden", "Shown"],
            Self::HighContrast => &["Standard", "High"],
            Self::UiTextSize => &["Standard", "Large", "Larger"],
            Self::FocusStyle => &["Standard", "Strong"],
            Self::HomeDate => &["Shown", "Hidden"],
            Self::HomeOverlay => &["Subtle", "Dim", "None"],
            Self::ClockPosition => &["Center", "Upper", "Lower"],
            Self::Scrollbars => &["Visible", "Hidden"],
            Self::ClearHistoryOnExit | Self::ClearSiteDataOnExit => &["Off", "On"],
            Self::ClockSeconds => &["Hidden", "Shown"],
            Self::SurfaceStyle => &["Blend", "Accent", "Wallpaper"],
            Self::TintStrength => &["Soft", "Balanced", "Vibrant"],
            Self::SidebarFinish => &["Gradient", "Solid"],
            Self::MemoryControl => &["On", "Off"],
            Self::LegacyTabs => &["Vertical"],
            Self::Theme => &["Dark", "Light"],
            Self::Accent => &["Jade", "Citrus", "Rose", "Pine", "Slate", "Custom"],
            Self::Density => &["Comfortable", "Compact"],
            Self::Wallpaper | Self::LastWallpaper => &[
                "Daily fields",
                "Rolling hills",
                "Sunset",
                "Alpine meadow",
                "Golden wheat",
                "Plain",
                "My photo",
                "Quiet Mountains",
                "Mountain Tree",
                "Mountain Peaks",
                "Lake Reflection",
                "Misty Mountains",
                "Sunlit Forest",
                "Sunset Hills",
                "Desert Dunes",
                "Mountain Path",
                "Golden Countryside",
                "Alpine Forest",
                "Coastal Sunset",
                "Irish Lake",
                "Mountain Reflection",
            ],
            Self::Clock | Self::LastClock => &["Local time", "24-hour", "Hidden"],
            Self::Navigation => &["Shown", "Hidden"],
            Self::Startup => &["New tab", "Settings", "New tab picker"],
            Self::Welcome => &["Pending", "Done"],
            Self::Search => &["DuckDuckGo", "Google", "Bing", "Brave"],
            Self::Backdrop => &["Mica", "Mica Alt", "Solid"],
        }
    }

    pub(super) fn title(self) -> &'static str {
        match self {
            Self::AskDownload => "Download behavior",
            Self::HomeButton => "Home button",
            Self::Motion => "Interface motion",
            Self::PageZoom => "Default page zoom",
            Self::HistorySuggestions => "History suggestions",
            Self::HomeSearch => "Google search on home",
            Self::HighContrast => "Interface contrast",
            Self::UiTextSize => "Interface text size",
            Self::FocusStyle => "Focus outlines",
            Self::RecordHistory => "Save browsing history",
            Self::SuggestedSites => "Suggested sites",
            Self::AiEnabled => "Airspace AI",
            Self::AiActions => "AI browser actions",
            Self::AiPageContext => "Page context for AI",
            Self::AiWebSearch => "AI background search",
            Self::HomeDate => "Home date",
            Self::HomeOverlay => "Wallpaper overlay",
            Self::ClockPosition => "Clock position",
            Self::Scrollbars => "Interface scrollbars",
            Self::ClearHistoryOnExit => "Clear history on exit",
            Self::ClearSiteDataOnExit => "Clear site data on exit",
            Self::ClockSeconds => "Clock seconds",
            Self::SurfaceStyle => "Browser color source",
            Self::TintStrength => "Color intensity",
            Self::SidebarFinish => "Sidebar finish",
            Self::MemoryControl => "Background memory cleanup",
            Self::LegacyTabs => "Tab layout",
            Self::Theme => "Theme",
            Self::Accent => "Accent",
            Self::Density => "Density",
            Self::Wallpaper | Self::LastWallpaper => "Background",
            Self::Clock | Self::LastClock => "Clock",
            Self::Navigation => "Navigation buttons",
            Self::Startup => "On startup",
            Self::Welcome => "Welcome",
            Self::Search => "Search engine",
            Self::Backdrop => "Window material",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Preferences([usize; 39], u32);

impl Default for Preferences {
    fn default() -> Self {
        let mut values = [0; 39];
        values[Choice::AiEnabled as usize] = 1;
        values[Choice::TintStrength as usize] = 1;
        Self(values, 0xb0dc86)
    }
}

impl Preferences {
    pub(super) fn load() -> Self {
        let mut prefs = Self::default();
        let Some(text) = path().and_then(|path| fs::read_to_string(path).ok()) else {
            return prefs;
        };
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            if key == "custom_accent" {
                if let Ok(rgb) = u32::from_str_radix(value.trim_start_matches('#'), 16) {
                    if rgb <= 0xffffff {
                        prefs.1 = rgb;
                    }
                }
                continue;
            }
            if let Some(choice) = Choice::ALL.into_iter().find(|choice| choice.key() == key) {
                if let Some(index) = choice.options().iter().position(|option| *option == value) {
                    prefs.0[choice as usize] = index;
                }
            }
        }
        prefs
    }

    pub(super) fn save(self) -> std::io::Result<()> {
        let path = path().ok_or_else(|| std::io::Error::other("LOCALAPPDATA is unavailable"))?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let mut text = Choice::ALL
            .map(|choice| format!("{}={}\n", choice.key(), self.label(choice)))
            .concat();
        text.push_str(&format!("custom_accent={:06x}\n", self.1));
        let temporary = path.with_extension("tmp");
        fs::write(&temporary, text)?;
        fs::rename(temporary, path)
    }

    pub(super) fn set(&mut self, choice: Choice, index: usize) {
        if index < choice.options().len() {
            let previous = self.get(choice);
            match choice {
                Choice::Wallpaper if index == 5 && previous != 5 => {
                    self.0[Choice::LastWallpaper as usize] = previous;
                }
                Choice::Clock if index == 2 && previous != 2 => {
                    self.0[Choice::LastClock as usize] = previous;
                }
                _ => {}
            }
            self.0[choice as usize] = index;
        }
    }
    pub(super) fn get(self, choice: Choice) -> usize {
        self.0[choice as usize]
    }
    pub(super) fn custom_accent(self) -> u32 {
        self.1
    }
    pub(super) fn set_custom_accent(&mut self, rgb: u32) {
        self.1 = rgb & 0xffffff;
    }

    pub(super) fn label(self, choice: Choice) -> &'static str {
        choice.options()[self.get(choice)]
    }

    pub(super) fn zoom_level(self) -> f64 {
        let scale: f64 = [1.0, 0.8, 0.9, 1.1, 1.25, 1.5, 1.75, 2.0][self.get(Choice::PageZoom)];
        scale.ln() / 1.2_f64.ln()
    }

    pub(super) fn palette(self) -> Palette {
        let dark = self.get(Choice::Theme) == 0;
        let base = if dark { 0xff222423 } else { 0xffecf0ef };
        let colors = if dark {
            [0xff83dac2, 0xffffba76, 0xffffa4b5, 0xffb0dc86, 0xffd6dbdf]
        } else {
            [0xff087c69, 0xffaa510b, 0xffbd4561, 0xff477330, 0xff535e63]
        };
        let accent = if self.get(Choice::Accent) == 5 {
            0xff000000 | self.1
        } else {
            colors[self.get(Choice::Accent)]
        };
        Palette { base, accent }
    }
}

fn path() -> Option<PathBuf> {
    Some(
        PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
            .join("Airspace")
            .join("appearance.txt"),
    )
}

#[derive(Clone, Copy)]
pub(super) struct Palette {
    pub(super) base: u32,
    pub(super) accent: u32,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wallpaper_and_home_settings_have_stable_defaults() {
        let mut prefs = Preferences::default();
        assert_eq!(prefs.get(Choice::HomeSearch), 0);
        assert_eq!(prefs.get(Choice::AiEnabled), 1);
        prefs.set_custom_accent(0xff55aa);
        prefs.set(Choice::Accent, 5);
        assert_eq!(prefs.palette().accent & 0xffffff, 0xff55aa);
        assert_eq!(prefs.get(Choice::ClearHistoryOnExit), 0);
        assert_eq!(prefs.get(Choice::ClearSiteDataOnExit), 0);
        assert_eq!(Choice::Wallpaper.options().len(), 21);
        prefs.set(Choice::Wallpaper, 16);
        prefs.set(Choice::Wallpaper, 5);
        assert_eq!(prefs.get(Choice::LastWallpaper), 16);
    }
}
