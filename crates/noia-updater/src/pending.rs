use super::*;

const RECORD: &str = "pending.json";

// Keep the receipt with the installer in the per-user cache. Commit it
// only after a complete, verified download; partial downloads cannot be resumed as ready.
pub(super) fn save(dir: &Path, release: &Release) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(
        &mut file,
        &serde_json::json!({
            "schema_version": 1,
            "version": release.version,
            "assets": { "windows-x86_64": release.asset }
        }),
    )?;
    file.as_file().sync_all()?;
    file.persist(dir.join(RECORD))?;
    Ok(())
}

/// Restore a downloaded update after authenticating its metadata with GitHub.
pub fn pending(releases: &str, current: &str) -> Result<Option<Installer>> {
    let dir = cache_dir()?;
    let current = Version::parse(current)?;
    remove_old_installers(&dir, &current);
    load(&dir, releases, &current, |release| {
        routes::verify_cached(releases, release)
    })
}

/// Try a recovered package once per installed copy. Returning false means an
/// earlier automatic attempt was made; the UI should offer a manual retry.
pub fn launch_automatic(installer: &Installer) -> Result<bool> {
    let dir = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("Missing local app data")?)
        .join("Noia DNF")
        .join("update-attempts");
    automatic_in(&dir, &std::env::current_exe()?, installer, || {
        launch(installer)
    })
}

fn automatic_in(
    dir: &Path,
    exe: &Path,
    installer: &Installer,
    start: impl FnOnce() -> Result<()>,
) -> Result<bool> {
    let mut digest = Sha256::new();
    for unit in exe.as_os_str().encode_wide() {
        digest.update(unit.to_le_bytes());
    }
    digest.update([0, 0]);
    digest.update(installer.version.to_string());
    digest.update(installer.sha256.to_ascii_lowercase());
    fs::create_dir_all(dir)?;
    let marker = dir.join(format!("{:x}.attempt", digest.finalize()));
    let file = match fs::File::options()
        .write(true)
        .create_new(true)
        .open(&marker)
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Ok(false),
        Err(error) => return Err(error.into()),
    };
    // Retain even on cancellation/failure: never trap startup in an install loop.
    // This marker grants no trust to a package; pending() still verifies its bytes.
    file.sync_all()?;
    start()?;
    Ok(true)
}

fn load(
    dir: &Path,
    releases: &str,
    current: &Version,
    authenticate: impl FnOnce(&Release) -> Result<()>,
) -> Result<Option<Installer>> {
    let file = match fs::File::open(dir.join(RECORD)) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    (&file).take(MAX_MANIFEST + 1).read_to_end(&mut bytes)?;
    drop(file);
    ensure!(
        bytes.len() as u64 <= MAX_MANIFEST,
        "Pending update record too large"
    );
    let Some(release) = parse_manifest(&bytes, current, releases)?.update else {
        let _ = fs::remove_file(dir.join(RECORD));
        return Ok(None);
    };
    let path = dir.join(filename(&release.version));
    if !path.try_exists()? {
        return Ok(None);
    }
    authenticate(&release)?;
    Installer::open(&path, &release.version, &release.asset).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    const RELEASES: &str = "https://github.com/example/noia/releases";

    fn load(dir: &Path, releases: &str, current: &Version) -> Result<Option<Installer>> {
        super::load(dir, releases, current, |_| Ok(()))
    }

    #[test]
    fn automatic_install_runs_once_and_failed_attempts_still_allow_manual_retry() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("package.exe");
        fs::write(&path, b"abc").unwrap();
        let installer = Installer::open(
            &path,
            &Version::new(0, 2, 0),
            &Asset {
                url: String::new(),
                size: 3,
                sha256: format!("{:x}", Sha256::digest(b"abc")),
            },
        )
        .unwrap();
        let attempts = dir.path().join("attempts");
        let exe = Path::new("C:/Apps/Noia/noia-dnf.exe");
        assert!(automatic_in(&attempts, exe, &installer, || Ok(())).unwrap());
        assert!(!automatic_in(&attempts, exe, &installer, || panic!("must not relaunch")).unwrap());
        let other = Path::new("D:/Apps/Noia/noia-dnf.exe");
        assert!(automatic_in(&attempts, other, &installer, || bail!("cancelled")).is_err());
        assert!(
            !automatic_in(&attempts, other, &installer, || panic!(
                "must offer manual retry"
            ))
            .unwrap()
        );
        // The record neither deletes the package nor blocks its verification/manual use.
        assert!(installer.path.is_file());
    }

    #[test]
    fn restores_verified_downloads_and_skips_old_missing_or_incomplete_packages() {
        let dir = tempfile::tempdir().unwrap();
        let current = Version::new(0, 1, 0);
        assert!(load(dir.path(), RELEASES, &current).unwrap().is_none());
        let release = Release {
            version: Version::new(0, 2, 0),
            asset: Asset {
                url: format!(
                    "{RELEASES}/download/v0.2.0/{}",
                    filename(&Version::new(0, 2, 0))
                ),
                size: 3,
                sha256: format!("{:x}", Sha256::digest(b"abc")),
            },
            downloads: vec!["test".into()],
        };
        assert!(download_from(dir.path(), release.clone(), |_| {}, |_| Ok(&b"ab"[..])).is_err());
        assert!(!dir.path().join(RECORD).exists());
        let installer =
            download_from(dir.path(), release.clone(), |_| {}, |_| Ok(&b"abc"[..])).unwrap();
        let path = installer.path.clone();
        drop(installer);
        let restored = load(dir.path(), RELEASES, &current).unwrap().unwrap();
        assert_eq!(restored.version(), &release.version);
        assert!(fs::write(&path, b"bad").is_err());
        drop(restored);
        assert!(
            super::load(dir.path(), RELEASES, &current, |_| bail!(
                "Unauthenticated metadata"
            ))
            .is_err()
        );
        for current in ["0.2.0", "0.2.0+rebuilt", "0.3.0"] {
            save(dir.path(), &release).unwrap();
            assert!(
                load(dir.path(), RELEASES, &Version::parse(current).unwrap())
                    .unwrap()
                    .is_none()
            );
            assert!(!dir.path().join(RECORD).exists());
        }
        save(dir.path(), &release).unwrap();
        for bytes in [b"ab".as_slice(), b"bad".as_slice(), b"abcd".as_slice()] {
            fs::write(&path, bytes).unwrap();
            assert!(load(dir.path(), RELEASES, &current).is_err());
        }
        fs::remove_file(&path).unwrap();
        assert!(load(dir.path(), RELEASES, &current).unwrap().is_none());
        fs::write(&path, b"abc").unwrap();
        let mut foreign = release;
        foreign.asset.url = "https://example.com/untrusted.exe".into();
        save(dir.path(), &foreign).unwrap();
        assert!(load(dir.path(), RELEASES, &current).is_err());
    }
}
