use serde::{Deserialize, Serialize};
use std::{
    io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreference {
    Dark,
    Light,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "en")]
    English,
}
impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Chinese => "zh-CN",
            Self::English => "en",
        }
    }
}

/// Application-wide preferences. Feature-specific settings belong to each feature.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub language: Language,
    pub autostart: bool,
    pub client_path: Option<PathBuf>,
}
impl AppSettings {
    pub fn load() -> io::Result<Self> {
        Self::load_from(&super::store::path("general.json")?)
    }
    pub fn save(&self) -> io::Result<()> {
        self.save_to(&super::store::path("general.json")?)
    }
    pub fn load_from(path: &Path) -> io::Result<Self> {
        super::store::read_or_create(path, Self::default())
    }
    pub fn save_to(&self, path: &Path) -> io::Result<()> {
        super::store::save(path, self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn general_roundtrip_defaults_and_invalid_values() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings/general.json");
        assert_eq!(
            AppSettings::load_from(&path).unwrap(),
            AppSettings::default()
        );
        let settings = AppSettings {
            theme: ThemePreference::Dark,
            language: Language::English,
            autostart: true,
            client_path: Some(PathBuf::from("E:/游戏/经典版")),
        };
        settings.save_to(&path).unwrap();
        assert_eq!(AppSettings::load_from(&path).unwrap(), settings);
        std::fs::write(&path, br#"{"theme":"purple"}"#).unwrap();
        assert!(AppSettings::load_from(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), br#"{"theme":"purple"}"#);
    }
}
