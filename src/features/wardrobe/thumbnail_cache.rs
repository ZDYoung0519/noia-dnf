use super::preview_pixels;
use noia_dnf_resources::{DnfResources, Outfit};
use std::{
    fs,
    path::{Path, PathBuf},
};

const VERSION: &str = "available-rest-fit-v3";
const MAX_FILES: usize = 256;

#[derive(Clone)]
pub struct ThumbnailCache {
    directory: Option<PathBuf>,
    _session: Option<std::sync::Arc<tempfile::TempDir>>,
}

/// Delete only files owned by the old cache format; never traverse links or
/// recursively remove a computed directory containing unrelated files.
pub fn purge_legacy(base: &Path) -> std::io::Result<()> {
    let Ok(meta) = fs::symlink_metadata(base) else {
        return Ok(());
    };
    if !meta.is_dir() || meta.file_type().is_symlink() {
        return Ok(());
    }
    let base = base.canonicalize()?;
    let hex_name = |path: &Path| {
        path.file_name()
            .and_then(|s| s.to_str())
            .is_some_and(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
    };
    for entry in fs::read_dir(&base)? {
        let entry = entry?;
        let dir = entry.path();
        if !entry.file_type()?.is_dir() || !hex_name(&dir) {
            continue;
        }
        if !dir.canonicalize()?.starts_with(&base) {
            continue;
        }
        for file in fs::read_dir(&dir)? {
            let file = file?;
            let path = file.path();
            if file.file_type()?.is_file()
                && path.extension().is_some_and(|s| s == "png")
                && hex_name(&path.with_extension(""))
            {
                fs::remove_file(path)?;
            }
        }
        // Fails harmlessly if the directory contains files that are not our cache.
        let _ = fs::remove_dir(dir);
    }
    Ok(())
}

fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

pub fn key(outfit: &Outfit) -> String {
    format!(
        "{:016x}",
        hash(&serde_json::to_vec(&(VERSION, outfit)).expect("serializable outfit"))
    )
}

fn fingerprint(root: &Path) -> std::io::Result<String> {
    let mut files = vec![root.join("catalog.bundle")];
    for directory in ["patch_main", "StandaloneWindows64"] {
        for entry in fs::read_dir(root.join(directory))? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                files.push(entry.path());
            }
        }
    }
    files.sort();
    let mut signature = format!("{VERSION}:{}", root.display());
    for path in files {
        let meta = fs::metadata(&path)?;
        let modified = meta
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        signature.push_str(&format!(
            "\n{}:{}:{}",
            path.display(),
            meta.len(),
            modified.as_nanos()
        ));
    }
    Ok(format!("{:016x}", hash(signature.as_bytes())))
}

impl ThumbnailCache {
    #[cfg(test)]
    pub fn directory_for_test(&self) -> Option<PathBuf> {
        self.directory.clone()
    }
    /// Each wardrobe window owns a disposable PNG cache. In-flight work shares
    /// its lifetime, so closing cannot race a writer and recreate a deleted cache.
    pub fn session(resources: &DnfResources) -> Self {
        let session = tempfile::Builder::new()
            .prefix("noia-wardrobe-")
            .tempdir()
            .ok()
            .map(std::sync::Arc::new);
        let mut cache = Self::new(
            resources,
            session.as_ref().map(|dir| dir.path().to_path_buf()),
        );
        cache._session = session;
        cache
    }
    /// Metadata only: no texture decoding. A client update or parser revision changes the namespace.
    pub fn new(resources: &DnfResources, base: Option<PathBuf>) -> Self {
        let directory = base.and_then(|base| {
            fingerprint(&resources.info().resources_path)
                .ok()
                .map(|stamp| base.join(stamp))
        });
        Self {
            directory,
            _session: None,
        }
    }

    /// True means a validated PNG cache hit. Unwritable/corrupt cache never blocks the wardrobe.
    pub fn load(
        &self,
        resources: &DnfResources,
        outfit: &Outfit,
    ) -> Result<(image::RgbaImage, bool), String> {
        let path = self
            .directory
            .as_ref()
            .map(|d| d.join(format!("{}.png", key(outfit))));
        if let Some(path) = &path
            && let Ok(meta) = fs::metadata(path)
            && meta.len() <= 512 * 1024
            && let Ok(bytes) = fs::read(path)
            && let Ok(reader) =
                image::ImageReader::new(std::io::Cursor::new(&bytes)).with_guessed_format()
            && reader.into_dimensions().ok()
                == Some((preview_pixels::WIDTH, preview_pixels::HEIGHT))
            && let Ok(image) = image::load_from_memory(&bytes)
        {
            return Ok((image.to_rgba8(), true));
        }
        let mut preview = resources
            .prepare_available_preview(outfit, "rest")
            .map_err(|e| e.to_string())?;
        preview.frames.truncate(1);
        let animation = resources
            .render_animation(&preview)
            .map_err(|e| e.to_string())?;
        let image = preview_pixels::fit(&animation)?.remove(0);
        if let Some(path) = path {
            let _ = self.save(&path, &image);
        }
        Ok((image, false))
    }

    fn save(
        &self,
        path: &Path,
        image: &image::RgbaImage,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let directory = path.parent().ok_or("cache directory")?;
        fs::create_dir_all(directory)?;
        let mut file = tempfile::NamedTempFile::new_in(directory)?;
        image.write_to(file.as_file_mut(), image::ImageFormat::Png)?;
        file.persist(path)?;
        let mut files = fs::read_dir(directory)?
            .filter_map(Result::ok)
            .filter_map(|e| {
                let p = e.path();
                let stem = p.file_stem()?.to_str()?;
                if p.extension()? != "png"
                    || stem.len() != 16
                    || !stem.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    return None;
                }
                Some((e.metadata().ok()?.modified().ok()?, p))
            })
            .collect::<Vec<_>>();
        files.sort_by_key(|f| f.0);
        let excess = files.len().saturating_sub(MAX_FILES);
        for (_, path) in files.into_iter().take(excess) {
            let _ = fs::remove_file(path);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use noia_dnf_resources::CharacterId;

    #[test]
    fn session_cleanup_waits_for_last_worker_and_preserves_unrelated_files() {
        let dir = std::sync::Arc::new(tempfile::tempdir().unwrap());
        let path = dir.path().to_path_buf();
        let cache = ThumbnailCache {
            directory: Some(path.clone()),
            _session: Some(dir),
        };
        fs::write(path.join("thumbnail.png"), b"owned").unwrap();
        let worker = cache.clone();
        drop(cache);
        assert!(path.exists());
        drop(worker);
        assert!(!path.exists());

        let legacy = tempfile::tempdir().unwrap();
        let namespace = legacy.path().join("0123456789abcdef");
        fs::create_dir(&namespace).unwrap();
        let png = namespace.join("0123456789abcdef.png");
        fs::write(&png, b"owned").unwrap();
        fs::write(namespace.join("notes.txt"), b"unrelated").unwrap();
        purge_legacy(legacy.path()).unwrap();
        assert!(!png.exists());
        assert!(namespace.join("notes.txt").exists());
    }

    #[test]
    fn client_update_changes_namespace() {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir(root.path().join("patch_main")).unwrap();
        fs::create_dir(root.path().join("StandaloneWindows64")).unwrap();
        fs::write(root.path().join("catalog.bundle"), b"catalog").unwrap();
        let first = fingerprint(root.path()).unwrap();
        fs::write(root.path().join("patch_main/patch.bytes"), b"new").unwrap();
        assert_ne!(first, fingerprint(root.path()).unwrap());
    }

    #[test]
    #[ignore = "Requires DNFC_CLIENT; measures actual cold rendering and disk-cache reuse"]
    fn local_client_cache_roundtrip() {
        let resources =
            DnfResources::open(PathBuf::from(std::env::var_os("DNFC_CLIENT").unwrap())).unwrap();
        let temp = tempfile::tempdir().unwrap();
        let cache = ThumbnailCache::new(&resources, Some(temp.path().to_path_buf()));
        assert!(cache.directory.is_some());
        let presets: Vec<super::super::Preset> =
            serde_json::from_str(include_str!("presets.json")).unwrap();
        let outfits = std::iter::once(Outfit::defaults(CharacterId::Swordman))
            .chain(
                presets
                    .into_iter()
                    .filter(|p| p.outfit.character == CharacterId::Swordman)
                    .take(7)
                    .map(|p| p.outfit),
            )
            .collect::<Vec<_>>();
        let start = std::time::Instant::now();
        let images = outfits
            .iter()
            .map(|outfit| {
                let (image, hit) = cache.load(&resources, outfit).unwrap();
                assert!(!hit);
                image
            })
            .collect::<Vec<_>>();
        let cold = start.elapsed();
        // New cache instance, as after reopening the app.
        let cache = ThumbnailCache::new(&resources, Some(temp.path().to_path_buf()));
        let start = std::time::Instant::now();
        for (outfit, expected) in outfits.iter().zip(&images) {
            let (image, hit) = cache.load(&resources, outfit).unwrap();
            assert!(hit);
            assert_eq!(&image, expected);
        }
        eprintln!("8 thumbnails: cold={cold:?}, disk={:?}", start.elapsed());
        let path = cache
            .directory
            .as_ref()
            .unwrap()
            .join(format!("{}.png", key(&outfits[0])));
        fs::write(path, b"corrupt PNG").unwrap();
        let (repaired, hit) = cache.load(&resources, &outfits[0]).unwrap();
        assert!(!hit);
        assert_eq!(repaired, images[0]);
        assert!(cache.load(&resources, &outfits[0]).unwrap().1);
    }
}
