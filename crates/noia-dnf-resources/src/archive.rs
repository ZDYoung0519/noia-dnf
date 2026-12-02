use crate::{Error, Result, binary::Reader, compression};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs::{self, File},
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, Copy, Serialize)]
pub struct RecordLocation {
    pub chunk: u32,
    pub offset: u32,
    pub size: u32,
}
#[derive(Debug, Clone, Serialize)]
pub struct AtlasPage {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub format: i32,
}
#[derive(Debug, Clone, Serialize)]
pub struct AtlasFrame {
    pub name: String,
    pub index: i32,
    pub link: i32,
    pub width: i32,
    pub height: i32,
    pub offset_x: i32,
    pub offset_y: i32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
#[derive(Debug, Clone, Serialize)]
pub struct Atlas {
    pub name: String,
    pub scale: f32,
    pub pages: Vec<AtlasPage>,
    pub frames: Vec<AtlasFrame>,
}

/// Read-only, seek-based access. Compressed chunks are never loaded in full.
pub struct ResourceArchive {
    root: PathBuf,
    scripts: HashMap<(i32, u16), Vec<RecordLocation>>,
    exceptions: HashMap<String, RecordLocation>,
    atlases: HashMap<String, RecordLocation>,
    files: Mutex<HashMap<(bool, u32), File>>,
}

pub fn path_hash(path: &str) -> i32 {
    path.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(c as i32))
}

fn read_index(path: &Path) -> Result<Vec<u8>> {
    if fs::metadata(path)?.len() > compression::MAX_RECORD_BYTES as u64 {
        return Err(Error::invalid(format!(
            "index too large: {}",
            path.display()
        )));
    }
    compression::record(&fs::read(path)?)
        .map_err(|e| Error::invalid(format!("{}: {e}", path.display())))
}
fn location(r: &mut Reader<'_>) -> Result<RecordLocation> {
    let v = RecordLocation {
        chunk: r.u32()?,
        offset: r.u32()?,
        size: r.u32()?,
    };
    if v.chunk > 4096 || v.size < 4 || v.size as usize > compression::MAX_RECORD_BYTES {
        return Err(Error::invalid("script location outside limits"));
    }
    Ok(v)
}
fn canonical_key(path: &str) -> String {
    path.replace('\\', "/").to_ascii_lowercase()
}

impl ResourceArchive {
    pub fn open(aa: &Path) -> Result<Self> {
        let root = aa.join("patch_main");
        let data = read_index(&root.join("sh.bytes"))?;
        let mut r = Reader::new(&data);
        let count = r.u32()? as usize;
        if count > 1_000_000 || count > r.remaining() / 18 {
            return Err(Error::invalid("script index count"));
        }
        let mut scripts: HashMap<_, Vec<_>> = HashMap::new();
        for _ in 0..count {
            let key = (r.i32()?, r.u16()?);
            scripts.entry(key).or_default().push(location(&mut r)?);
        }
        let count = r.u32()? as usize;
        if count > 100_000 {
            return Err(Error::invalid("script collision table count"));
        }
        let mut exceptions = HashMap::new();
        for _ in 0..count {
            let p = canonical_key(&r.str7()?);
            if exceptions.insert(p, location(&mut r)?).is_some() {
                return Err(Error::invalid("duplicate collision path"));
            }
        }
        r.finish()?;
        let data = read_index(&root.join("dnfatlasbin_header.bytes"))?;
        let mut r = Reader::new(&data);
        if r.u32()? != 1 {
            return Err(Error::unsupported("atlas header version"));
        }
        let chunks = r.u32()?;
        if chunks == 0 || chunks > 256 {
            return Err(Error::invalid("atlas chunk count"));
        }
        let count = r.u32()? as usize;
        if count > 1_000_000 || count > r.remaining() / 10 {
            return Err(Error::invalid("atlas index count"));
        }
        let mut atlases = HashMap::new();
        for _ in 0..count {
            let name = canonical_key(&r.str7()?);
            let v = RecordLocation {
                chunk: r.u8()? as u32,
                offset: r.u32()?,
                size: r.u32()?,
            };
            if v.chunk >= chunks || v.size < 4 || v.size as usize > compression::MAX_RECORD_BYTES {
                return Err(Error::invalid("atlas location outside limits"));
            }
            if atlases.insert(name, v).is_some() {
                return Err(Error::invalid("duplicate atlas name"));
            }
        }
        r.finish()?;
        Ok(Self {
            root,
            scripts,
            exceptions,
            atlases,
            files: Mutex::new(HashMap::new()),
        })
    }
    pub fn script_count(&self) -> usize {
        self.scripts.values().map(Vec::len).sum()
    }
    /// Hash/UTF-16-length keys for diagnostics; hashes do not recover original paths.
    pub fn script_keys(&self) -> impl Iterator<Item = (i32, u16)> + '_ {
        self.scripts.keys().copied()
    }
    pub fn atlas_count(&self) -> usize {
        self.atlases.len()
    }
    pub fn contains_atlas(&self, path: &str) -> bool {
        self.atlases.contains_key(&canonical_key(path))
    }
    /// Logical names present in the atlas header; does not load atlas records.
    pub fn atlas_paths(&self) -> impl Iterator<Item = &str> + '_ {
        self.atlases.keys().map(String::as_str)
    }
    pub fn script_location(&self, path: &str) -> Result<RecordLocation> {
        let path = canonical_key(path);
        if let Some(v) = self.exceptions.get(&path) {
            return Ok(*v);
        }
        let len = u16::try_from(path.encode_utf16().count())
            .map_err(|_| Error::invalid("script path too long"))?;
        self.key_location(path_hash(&path), len)
    }
    fn key_location(&self, hash: i32, len: u16) -> Result<RecordLocation> {
        match self.scripts.get(&(hash, len)).map(Vec::as_slice) {
            Some([r]) => Ok(*r),
            Some(_) => Err(Error::Ambiguous(format!("script key {hash}:{len}"))),
            None => Err(Error::missing(format!("script key {hash}:{len}"))),
        }
    }
    pub fn read_key(&self, hash: i32, path_length: u16) -> Result<Vec<u8>> {
        self.read_location(false, self.key_location(hash, path_length)?)
    }
    pub fn read_script(&self, path: &str) -> Result<Vec<u8>> {
        self.read_location(false, self.script_location(path)?)
            .map_err(|e| Error::invalid(format!("script {path}: {e}")))
    }
    pub fn atlas(&self, path: &str) -> Result<Atlas> {
        let loc = *self
            .atlases
            .get(&canonical_key(path))
            .ok_or_else(|| Error::missing(format!("atlas {path}")))?;
        parse_atlas(&self.read_location(true, loc)?)
            .map_err(|e| Error::invalid(format!("atlas {path}: {e}")))
    }
    fn read_location(&self, atlas: bool, loc: RecordLocation) -> Result<Vec<u8>> {
        let name = if atlas {
            format!("dnfatlasbin{}.bytes", loc.chunk)
        } else {
            format!("{}_u_p.bytes", loc.chunk)
        };
        let path = self.root.join(&name);
        let mut bytes = vec![0; loc.size as usize];
        {
            let mut files = self
                .files
                .lock()
                .map_err(|_| Error::invalid("archive lock poisoned"))?;
            if let std::collections::hash_map::Entry::Vacant(e) = files.entry((atlas, loc.chunk)) {
                e.insert(File::open(&path)?);
            }
            let file = files
                .get_mut(&(atlas, loc.chunk))
                .ok_or_else(|| Error::missing(name.clone()))?;
            let end = u64::from(loc.offset) + u64::from(loc.size);
            if end > file.metadata()?.len() {
                return Err(Error::invalid(format!("{name}: record exceeds file")));
            }
            file.seek(SeekFrom::Start(loc.offset.into()))?;
            file.read_exact(&mut bytes)?;
        }
        compression::record(&bytes)
            .map_err(|e| Error::invalid(format!("{name}@{}: {e}", loc.offset)))
    }
}

pub fn parse_atlas(data: &[u8]) -> Result<Atlas> {
    let mut r = Reader::new(data);
    let version = r.u8()?;
    if version != 1 {
        return Err(Error::unsupported(format!(
            "atlas record version {version}"
        )));
    }
    let name = r.str7()?;
    let scale = r.f32()?;
    if !scale.is_finite() || scale <= 0.0 {
        return Err(Error::invalid("atlas scale"));
    }
    let _flags = (r.u8()?, r.u8()?);
    let count = r.u32()? as usize;
    if count > 1000 || count > r.remaining() / 14 {
        return Err(Error::invalid("atlas pages count"));
    }
    let mut pages = Vec::with_capacity(count);
    for _ in 0..count {
        let format = r.i32()?;
        let path = r.str7()?;
        r.u8()?;
        let width = r.u32()?;
        let height = r.u32()?;
        if width > 32768 || height > 32768 {
            return Err(Error::invalid("atlas dimensions"));
        }
        pages.push(AtlasPage {
            format,
            path,
            width,
            height,
        });
    }
    let count = r.u32()? as usize;
    if count > 10000 || count > r.remaining() / 45 {
        return Err(Error::invalid("atlas frame count"));
    }
    let mut frames = Vec::with_capacity(count);
    let mut ids = std::collections::HashSet::new();
    for _ in 0..count {
        let f = AtlasFrame {
            name: r.str7()?,
            index: r.i32()?,
            link: r.i32()?,
            width: r.i32()?,
            height: r.i32()?,
            offset_x: r.i32()?,
            offset_y: r.i32()?,
            x: r.f32()?,
            y: r.f32()?,
            w: r.f32()?,
            h: r.f32()?,
        };
        if f.index < 0
            || f.width < 0
            || f.height < 0
            || ![f.x, f.y, f.w, f.h].iter().all(|n| n.is_finite())
            || f.w < 0.0
            || f.h < 0.0
        {
            return Err(Error::invalid("atlas frame values"));
        }
        if !ids.insert(f.index) {
            return Err(Error::invalid("duplicate atlas frame ID"));
        }
        frames.push(f);
    }
    r.finish()?;
    Ok(Atlas {
        name,
        scale,
        pages,
        frames,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hashing_matches_utf16_and_overflow() {
        assert_eq!(path_hash("script/character/priest/priest.chr"), -1956884060);
        assert_eq!(path_hash("😀"), 1772899);
    }
    #[test]
    fn truncated_or_unknown_atlas_is_rejected() {
        assert!(parse_atlas(&[]).is_err());
        assert!(matches!(parse_atlas(&[255]), Err(Error::Unsupported(_))));
    }
}
