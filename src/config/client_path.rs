use std::{
    io,
    path::{Path, PathBuf},
};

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
    #[test]
    fn accepts_client_directory_forms_and_rejects_incomplete_indexes() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().join("DNFC_Data");
        let aa = data.join("StreamingAssets/aa");
        std::fs::create_dir_all(aa.join("patch_main")).unwrap();
        for file in ["catalog.bundle", "patch_main/sh.bytes"] {
            std::fs::write(aa.join(file), []).unwrap();
        }
        assert!(super::validate_path(dir.path()).is_err());
        std::fs::write(aa.join("patch_main/dnfatlasbin_header.bytes"), []).unwrap();
        for path in [dir.path(), data.as_path(), aa.as_path()] {
            assert_eq!(
                super::validate_path(path).unwrap(),
                path.canonicalize().unwrap()
            );
        }
    }
}
