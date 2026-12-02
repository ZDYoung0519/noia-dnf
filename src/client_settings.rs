use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSettings {
    pub client_path: Option<PathBuf>,
}

impl ClientSettings {
    pub fn load() -> io::Result<Self> {
        Self::load_from(&crate::settings::path("client.json")?)
    }
    pub fn save(&self) -> io::Result<()> {
        self.save_to(&crate::settings::path("client.json")?)
    }
    fn load_from(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(error) => Err(error),
        }
    }
    fn save_to(&self, path: &Path) -> io::Result<()> {
        crate::settings::save(path, self)
    }
}

/// Accepts the same three directory forms as the resource crate.
pub fn validate_path(path: &Path) -> io::Result<PathBuf> {
    let valid = [
        path.join("DNFC_Data/StreamingAssets/aa"),
        path.join("StreamingAssets/aa"),
        path.to_owned(),
    ]
    .into_iter()
    .any(|aa| {
        aa.join("catalog.bundle").is_file()
            && aa.join("patch_main/sh.bytes").is_file()
            && aa.join("patch_main/dnfatlasbin_header.bytes").is_file()
    });
    if !valid {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "DNFC_Data/StreamingAssets/aa: catalog.bundle / patch_main indexes not found",
        ));
    }
    path.canonicalize()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn persists_unicode_path_and_clear() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings/client.json");
        assert_eq!(
            ClientSettings::load_from(&file).unwrap(),
            ClientSettings::default()
        );
        let value = ClientSettings {
            client_path: Some(PathBuf::from("E:/游戏/经典版")),
        };
        value.save_to(&file).unwrap();
        assert_eq!(ClientSettings::load_from(&file).unwrap(), value);
        ClientSettings::default().save_to(&file).unwrap();
        assert_eq!(ClientSettings::load_from(&file).unwrap().client_path, None);
        fs::write(&file, b"broken").unwrap();
        assert!(ClientSettings::load_from(&file).is_err());
        assert_eq!(fs::read(file).unwrap(), b"broken");
    }
    #[test]
    fn checks_all_supported_directory_forms() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("DNFC_Data");
        let aa = data.join("StreamingAssets/aa");
        fs::create_dir_all(aa.join("patch_main")).unwrap();
        assert!(validate_path(dir.path()).is_err());
        for f in [
            "catalog.bundle",
            "patch_main/sh.bytes",
            "patch_main/dnfatlasbin_header.bytes",
        ] {
            fs::write(aa.join(f), []).unwrap();
        }
        for path in [dir.path(), data.as_path(), aa.as_path()] {
            assert!(validate_path(path).is_ok());
        }
    }
}
