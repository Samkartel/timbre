//! Réglages persistants : `%APPDATA%\Timbre\reglages.txt`, six à douze lignes lisibles.

use crate::i18n::Lang;
use crate::qr::Level;
use std::path::PathBuf;

pub const SCALES: [u16; 4] = [90, 100, 115, 130];
pub const PNG_SIZES: [u32; 4] = [256, 512, 1024, 2048];

#[derive(Clone, Debug)]
pub struct Settings {
    pub lang: Lang,
    pub level: Level,
    pub png_size: u32,
    pub auto_open: bool,
    pub scale: u16,
    pub cols: u32,
    pub rows: u32,
    pub margin: f64,
    pub gap: f64,
    pub qr_mm: f64,
    pub caption: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            lang: system_lang(),
            level: Level::M,
            png_size: 512,
            auto_open: true,
            scale: 100,
            cols: 3,
            rows: 8,
            margin: 10.0,
            gap: 3.0,
            qr_mm: 25.0,
            caption: true,
        }
    }
}

impl Settings {
    pub fn reset_keeping_lang(&self) -> Settings {
        Settings {
            lang: self.lang,
            ..Settings::default()
        }
    }

    pub fn zoom(&self) -> f32 {
        self.scale as f32 / 100.0
    }

    pub fn load() -> Settings {
        let mut settings = Settings::default();
        let Some(text) = dir_file("reglages.txt").and_then(|p| std::fs::read_to_string(p).ok())
        else {
            return settings;
        };

        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "lang" => settings.lang = Lang::from_code(value),
                "level" => settings.level = Level::from_code(value),
                "png_size" => {
                    if let Ok(size) = value.parse::<u32>() {
                        if PNG_SIZES.contains(&size) {
                            settings.png_size = size;
                        }
                    }
                }
                "auto_open" => settings.auto_open = value != "0",
                "scale" => {
                    if let Ok(scale) = value.parse::<u16>() {
                        if (80..=150).contains(&scale) {
                            settings.scale = scale;
                        }
                    }
                }
                "cols" => {
                    if let Ok(v) = value.parse::<u32>() {
                        settings.cols = v.clamp(1, 10);
                    }
                }
                "rows" => {
                    if let Ok(v) = value.parse::<u32>() {
                        settings.rows = v.clamp(1, 20);
                    }
                }
                "margin" => {
                    if let Ok(v) = value.parse::<f64>() {
                        settings.margin = v.clamp(0.0, 40.0);
                    }
                }
                "gap" => {
                    if let Ok(v) = value.parse::<f64>() {
                        settings.gap = v.clamp(0.0, 20.0);
                    }
                }
                "qr_mm" => {
                    if let Ok(v) = value.parse::<f64>() {
                        settings.qr_mm = v.clamp(10.0, 120.0);
                    }
                }
                "caption" => settings.caption = value != "0",
                _ => {}
            }
        }
        settings
    }

    pub fn save(&self) {
        let Some(path) = dir_file("reglages.txt") else {
            return;
        };
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let text = format!(
            "lang={}\nlevel={}\npng_size={}\nauto_open={}\nscale={}\ncols={}\nrows={}\nmargin={}\ngap={}\nqr_mm={}\ncaption={}\n",
            self.lang.code(),
            self.level.code(),
            self.png_size,
            self.auto_open as u8,
            self.scale,
            self.cols,
            self.rows,
            self.margin,
            self.gap,
            self.qr_mm,
            self.caption as u8,
        );
        let _ = std::fs::write(path, text);
    }
}

pub fn dir_file(name: &str) -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
    Some(base.join("Timbre").join(name))
}

fn system_lang() -> Lang {
    for key in ["LANG", "LANGUAGE", "LC_ALL"] {
        if let Ok(value) = std::env::var(key) {
            let code = value.split(['_', '.', '-']).next().unwrap_or("");
            if !code.is_empty() {
                return Lang::from_code(code);
            }
        }
    }
    Lang::Fr
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_lisible() {
        let mut settings = Settings::default();
        settings.scale = 130;
        assert!((settings.zoom() - 1.3).abs() < f32::EPSILON);
    }
}
