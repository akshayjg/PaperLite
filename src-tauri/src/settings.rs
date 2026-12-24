use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Image,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Fill,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Corner {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Whether a widget shows, and in which corner of the screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WidgetPlace {
    pub enabled: bool,
    pub corner: Corner,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub wallpaper_path: Option<String>,
    pub kind: Option<Kind>,
    pub fit: Fit,
    pub muted: bool,
    pub clock: WidgetPlace,
    pub stats: WidgetPlace,
    /// Off: widgets only on the main monitor.
    pub widgets_all_monitors: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            wallpaper_path: None,
            kind: None,
            fit: Fit::Cover,
            muted: true,
            clock: WidgetPlace { enabled: true, corner: Corner::TopRight },
            stats: WidgetPlace { enabled: true, corner: Corner::BottomRight },
            widgets_all_monitors: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WallpaperError {
    NotFound(String),
    Unsupported(String),
}

impl std::fmt::Display for WallpaperError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound(p) => write!(f, "Wallpaper file not found: {p}"),
            Self::Unsupported(ext) => write!(
                f,
                "PaperLite can't use .{ext} files. Use MP4, WebM, GIF, PNG, JPG or WebP."
            ),
        }
    }
}

pub const VIDEO_EXTS: [&str; 3] = ["mp4", "m4v", "webm"];
pub const IMAGE_EXTS: [&str; 5] = ["png", "jpg", "jpeg", "webp", "gif"];

pub fn kind_for_path(path: &Path) -> Result<Kind, WallpaperError> {
    if !path.is_file() {
        return Err(WallpaperError::NotFound(path.display().to_string()));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if VIDEO_EXTS.contains(&ext.as_str()) {
        Ok(Kind::Video)
    } else if IMAGE_EXTS.contains(&ext.as_str()) {
        Ok(Kind::Image)
    } else {
        Err(WallpaperError::Unsupported(ext))
    }
}

pub fn resolve(s: &Settings) -> Result<Option<Kind>, WallpaperError> {
    s.wallpaper_path
        .as_deref()
        .map(|p| kind_for_path(Path::new(p)))
        .transpose()
}

const STORE_FILE: &str = "settings.json";
const STORE_KEY: &str = "settings";

pub fn load(app: &tauri::AppHandle) -> Settings {
    use tauri_plugin_store::StoreExt;
    app.store(STORE_FILE)
        .ok()
        .and_then(|s| s.get(STORE_KEY))
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default()
}

pub fn save(app: &tauri::AppHandle, s: &Settings) -> Result<(), String> {
    use tauri_plugin_store::StoreExt;
    let store = app.store(STORE_FILE).map_err(|e| e.to_string())?;
    store.set(STORE_KEY, serde_json::to_value(s).map_err(|e| e.to_string())?);
    store.save().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn touch(name: &str) -> PathBuf {
        let dir = tempfile::tempdir().unwrap().keep();
        let p = dir.join(name);
        std::fs::write(&p, b"x").unwrap();
        p
    }

    #[test]
    fn upper_case_mp4_is_video() {
        assert_eq!(kind_for_path(&touch("a.MP4")), Ok(Kind::Video));
    }

    #[test]
    fn webm_m4v_are_video() {
        for n in ["a.webm", "a.m4v"] {
            assert_eq!(kind_for_path(&touch(n)), Ok(Kind::Video), "{n}");
        }
    }

    #[test]
    fn gif_png_jpg_jpeg_webp_are_image() {
        for n in ["a.gif", "a.png", "a.jpg", "a.jpeg", "a.webp"] {
            assert_eq!(kind_for_path(&touch(n)), Ok(Kind::Image), "{n}");
        }
    }

    #[test]
    fn mkv_is_unsupported() {
        assert_eq!(
            kind_for_path(&touch("a.mkv")),
            Err(WallpaperError::Unsupported("mkv".into()))
        );
    }

    #[test]
    fn no_extension_is_unsupported() {
        assert_eq!(
            kind_for_path(&touch("noext")),
            Err(WallpaperError::Unsupported("".into()))
        );
    }

    #[test]
    fn missing_file_is_not_found() {
        assert!(matches!(
            kind_for_path(Path::new("Z:/nope/x.mp4")),
            Err(WallpaperError::NotFound(_))
        ));
    }

    // Review Focus 3
    #[test]
    fn odd_characters_in_path_ok() {
        assert_eq!(kind_for_path(&touch("my #1 100% ü.mp4")), Ok(Kind::Video));
    }

    #[test]
    fn resolve_without_path_is_none() {
        assert_eq!(resolve(&Settings::default()), Ok(None));
    }

    // Review Focus 1
    #[test]
    fn resolve_missing_is_not_found() {
        let s = Settings {
            wallpaper_path: Some("Z:/gone.mp4".into()),
            kind: Some(Kind::Video),
            ..Default::default()
        };
        assert!(matches!(resolve(&s), Err(WallpaperError::NotFound(_))));
    }

    #[test]
    fn error_messages() {
        assert_eq!(
            WallpaperError::NotFound("C:/a.mp4".into()).to_string(),
            "Wallpaper file not found: C:/a.mp4"
        );
        assert_eq!(
            WallpaperError::Unsupported("mkv".into()).to_string(),
            "PaperLite can't use .mkv files. Use MP4, WebM, GIF, PNG, JPG or WebP."
        );
    }

    #[test]
    fn default_settings_json() {
        assert_eq!(
            serde_json::to_value(Settings::default()).unwrap(),
            serde_json::json!({
                "wallpaperPath": null, "kind": null, "fit": "cover", "muted": true,
                "clock": {"enabled": true, "corner": "top-right"},
                "stats": {"enabled": true, "corner": "bottom-right"},
                "widgetsAllMonitors": false
            })
        );
    }

    // Settings saved before widgets existed keep working and get the widget defaults.
    #[test]
    fn old_settings_get_widget_defaults() {
        let s: Settings = serde_json::from_str(r#"{"wallpaperPath":"C:/a.mp4","kind":"video","fit":"fill","muted":false}"#).unwrap();
        assert_eq!(s.clock, Settings::default().clock);
        assert_eq!(s.stats, Settings::default().stats);
        assert!(!s.widgets_all_monitors);
        assert_eq!(s.fit, Fit::Fill);
    }

    #[test]
    fn empty_json_gives_defaults() {
        assert_eq!(serde_json::from_str::<Settings>("{}").unwrap(), Settings::default());
    }
}
