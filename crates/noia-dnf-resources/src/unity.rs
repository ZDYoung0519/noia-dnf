use crate::{Error, Result, binary::Reader, compression::lz4};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use std::{
    collections::HashMap,
    fs,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
const MAX: usize = 512 * 1024 * 1024;
const MAX_PIXELS: usize = 16 * 1024 * 1024;
fn index<T>(a: &[T], i: usize) -> Result<&T> {
    a.get(i)
        .ok_or_else(|| Error::invalid("index outside resource table"))
}
fn count(r: &mut Reader<'_>, max: usize) -> Result<usize> {
    let n = r.u32()? as usize;
    if n > max {
        return Err(Error::invalid("excessive resource count"));
    }
    Ok(n)
}
fn usize64(v: u64) -> Result<usize> {
    usize::try_from(v).map_err(|_| Error::invalid("offset too large"))
}
fn slice(b: &[u8], p: usize, n: usize) -> Result<&[u8]> {
    b.get(
        p..p.checked_add(n)
            .ok_or_else(|| Error::invalid("range overflow"))?,
    )
    .ok_or_else(|| Error::invalid("resource range outside file"))
}
struct Limited(Vec<u8>, usize);
impl Write for Limited {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if b.len() > self.1 - self.0.len() {
            return Err(std::io::Error::other("decompression limit"));
        }
        self.0.extend_from_slice(b);
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
fn decompress(b: &[u8], n: usize, flags: u32) -> Result<Vec<u8>> {
    if n > MAX {
        return Err(Error::invalid("bundle exceeds decompression limit"));
    }
    let out = match flags & 63 {
        0 => b.to_vec(),
        2 | 3 => lz4(b, n)?,
        1 => {
            if b.len() < 5 {
                return Err(Error::invalid("short LZMA properties"));
            }
            let mut stream = Vec::with_capacity(b.len() + 8);
            stream.extend_from_slice(&b[..5]);
            stream.extend_from_slice(&(n as u64).to_le_bytes());
            stream.extend_from_slice(&b[5..]);
            let mut out = Limited(Vec::new(), n);
            lzma_rs::lzma_decompress_with_options(
                &mut Cursor::new(stream),
                &mut out,
                &lzma_rs::decompress::Options {
                    memlimit: Some(64 * 1024 * 1024),
                    ..Default::default()
                },
            )
            .map_err(|e| Error::invalid(format!("LZMA: {e}")))?;
            out.0
        }
        v => return Err(Error::unsupported(format!("UnityFS compression {v}"))),
    };
    if out.len() != n {
        return Err(Error::invalid("bundle decompressed size mismatch"));
    }
    Ok(out)
}
#[derive(Debug)]
struct Node {
    name: String,
    offset: usize,
    len: usize,
}
struct Bundle {
    compressed: Vec<u8>,
    blocks: Vec<Block>,
    unpacked_len: usize,
    nodes: Vec<Node>,
}
struct Block {
    packed_offset: usize,
    packed_len: usize,
    offset: usize,
    len: usize,
    flags: u32,
}
impl Bundle {
    fn open(path: &Path) -> Result<Self> {
        if fs::metadata(path)?.len() > MAX as u64 {
            return Err(Error::unsupported("compressed bundle exceeds size limit"));
        }
        Self::parse(fs::read(path)?)
    }
    fn parse(b: Vec<u8>) -> Result<Self> {
        let mut r = Reader::new(&b);
        if r.cstring()? != "UnityFS" {
            return Err(Error::unsupported("not UnityFS"));
        }
        let version = r.be_u32()?;
        if !(7..=8).contains(&version) {
            return Err(Error::unsupported(format!("UnityFS version {version}")));
        }
        r.cstring()?;
        let engine = r.cstring()?;
        if engine != "0.0.0" && !engine.starts_with("2022.3.") {
            return Err(Error::unsupported(format!("Unity engine {engine}")));
        }
        if usize64(r.be_u64()?)? != b.len() {
            return Err(Error::invalid("bundle file size mismatch"));
        }
        let cs = r.be_u32()? as usize;
        let us = r.be_u32()? as usize;
        let flags = r.be_u32()?;
        r.align(16)?;
        let info_offset = if flags & 128 != 0 {
            b.len()
                .checked_sub(cs)
                .ok_or_else(|| Error::invalid("block table size"))?
        } else {
            r.position()
        };
        let info = decompress(slice(&b, info_offset, cs)?, us, flags)?;
        if flags & 128 == 0 {
            r.skip(cs)?;
        }
        if flags & 512 != 0 {
            r.align(16)?;
        }
        let mut ir = Reader::new(&info);
        ir.skip(16)?;
        let block_count = ir.be_u32()? as usize;
        if block_count > 1_000_000 {
            return Err(Error::invalid("too many bundle blocks"));
        }
        let mut blocks = Vec::with_capacity(block_count);
        let mut unpacked_len = 0usize;
        for _ in 0..block_count {
            let u = ir.be_u32()? as usize;
            let c = ir.be_u32()? as usize;
            let f = ir.be_u16()?;
            if u > MAX {
                return Err(Error::invalid("bundle block allocation limit"));
            }
            let packed_offset = r.position();
            r.skip(c)?;
            if flags & 128 != 0 && r.position() > info_offset {
                return Err(Error::invalid("bundle block overlaps block table"));
            }
            blocks.push(Block {
                packed_offset,
                packed_len: c,
                offset: unpacked_len,
                len: u,
                flags: u32::from(f),
            });
            unpacked_len = unpacked_len
                .checked_add(u)
                .ok_or_else(|| Error::invalid("bundle size overflow"))?;
        }
        let nc = ir.be_u32()? as usize;
        if nc > 100_000 {
            return Err(Error::invalid("too many bundle nodes"));
        }
        let mut nodes = Vec::new();
        for _ in 0..nc {
            let offset = usize64(ir.be_u64()?)?;
            let len = usize64(ir.be_u64()?)?;
            ir.be_u32()?;
            let name = ir.cstring()?;
            if offset.checked_add(len).is_none_or(|end| end > unpacked_len) {
                return Err(Error::invalid("bundle node outside block data"));
            }
            nodes.push(Node { name, offset, len });
        }
        ir.finish()?;
        Ok(Self {
            compressed: b,
            blocks,
            unpacked_len,
            nodes,
        })
    }
    /// Inflate only blocks intersecting the requested object/texture stream range.
    fn read(&self, offset: usize, len: usize) -> Result<Vec<u8>> {
        let end = offset
            .checked_add(len)
            .filter(|end| *end <= self.unpacked_len)
            .ok_or_else(|| Error::invalid("bundle read outside block data"))?;
        if len > MAX {
            return Err(Error::unsupported("single bundle read exceeds 512 MiB"));
        }
        let mut result = Vec::with_capacity(len);
        for block in self
            .blocks
            .iter()
            .skip_while(|block| block.offset + block.len <= offset)
            .take_while(|block| block.offset < end)
        {
            let bytes = decompress(
                slice(&self.compressed, block.packed_offset, block.packed_len)?,
                block.len,
                block.flags,
            )?;
            let start = offset.saturating_sub(block.offset);
            let stop = (end - block.offset).min(block.len);
            result.extend_from_slice(slice(&bytes, start, stop - start)?);
        }
        if result.len() != len {
            return Err(Error::invalid("incomplete bundle range"));
        }
        Ok(result)
    }
}
#[derive(Clone, Copy)]
struct Object {
    offset: usize,
    size: usize,
    class: i32,
}
struct Serialized {
    objects: HashMap<i64, Object>,
    container: HashMap<String, i64>,
}
impl Serialized {
    fn parse(b: &[u8]) -> Result<Self> {
        let mut r = Reader::new(b);
        r.skip(8)?;
        let version = r.be_u32()?;
        if version != 22 {
            return Err(Error::unsupported(format!("serialized version {version}")));
        }
        r.skip(4)?;
        if r.u8()? != 0 {
            return Err(Error::unsupported("big endian serialized file"));
        }
        r.skip(7)?;
        let file_size = usize64(r.be_u64()?)?;
        let data_offset = usize64(r.be_u64()?)?;
        if file_size > b.len() || data_offset > file_size {
            return Err(Error::invalid("serialized file header range"));
        }
        r.skip(8)?;
        let engine = r.cstring()?;
        if engine != "0.0.0" && !engine.starts_with("2022.3.") {
            return Err(Error::unsupported(format!(
                "serialized engine layout {engine}"
            )));
        }
        r.i32()?;
        let tree = r.u8()?;
        let nt = count(&mut r, 10000)?;
        let mut types = Vec::new();
        for _ in 0..nt {
            let cid = r.i32()?;
            r.skip(3)?;
            if cid == 114 {
                r.skip(16)?;
            }
            r.skip(16)?;
            if tree != 0 {
                let n = count(&mut r, 1_000_000)?;
                let sz = count(&mut r, MAX)?;
                r.skip(n * 32)?;
                r.skip(sz)?;
            }
            let deps = count(&mut r, 1_000_000)?;
            r.skip(deps * 4)?;
            types.push(cid);
        }
        let n = count(&mut r, 1_000_000)?;
        let mut objects = HashMap::new();
        for _ in 0..n {
            r.align(4)?;
            let id = r.i64()?;
            let off = usize64(r.u64()?)?;
            let size = r.u32()? as usize;
            let class = *index(&types, r.u32()? as usize)?;
            let offset = data_offset
                .checked_add(off)
                .ok_or_else(|| Error::invalid("object offset overflow"))?;
            if offset < data_offset || offset.checked_add(size).is_none_or(|end| end > file_size) {
                return Err(Error::invalid("object outside serialized file"));
            }
            if objects
                .insert(
                    id,
                    Object {
                        offset,
                        size,
                        class,
                    },
                )
                .is_some()
            {
                return Err(Error::invalid("duplicate object PathID"));
            }
        }
        let mut container = HashMap::new();
        if let Some(ab) = objects.values().find(|o| o.class == 142) {
            let mut r = Reader::new(slice(b, ab.offset, ab.size)?);
            r.string32()?;
            let preload = count(&mut r, 1_000_000)?;
            r.skip(preload * 12)?;
            let n = count(&mut r, 1_000_000)?;
            for _ in 0..n {
                let key = r.string32()?;
                r.skip(8)?;
                let file = r.i32()?;
                let id = r.i64()?;
                if file != 0 {
                    return Err(Error::unsupported("external asset container object"));
                }
                if let Some(&old) = container.get(&key) {
                    if old != id {
                        let old_class = objects
                            .get(&old)
                            .ok_or_else(|| Error::missing("container object"))?
                            .class;
                        let new_class = objects
                            .get(&id)
                            .ok_or_else(|| Error::missing("container object"))?
                            .class;
                        match (old_class, new_class) {
                            (28, 213) => {
                                container.insert(key, id);
                            }
                            (213, 28) => {}
                            _ => {
                                return Err(Error::invalid(format!(
                                    "ambiguous container key {key}"
                                )));
                            }
                        }
                    }
                } else {
                    container.insert(key, id);
                }
            }
        }
        Ok(Self { objects, container })
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    #[serde(rename = "m_KeyDataString")]
    keys: String,
    #[serde(rename = "m_BucketDataString")]
    buckets: String,
    #[serde(rename = "m_EntryDataString")]
    entries: String,
    #[serde(rename = "m_InternalIds")]
    internal_ids: Vec<String>,
}
#[derive(Clone)]
struct Address {
    internal: String,
    bundles: Vec<String>,
}
fn catalog_addresses(bytes: &[u8]) -> Result<HashMap<String, Vec<Address>>> {
    let cat: Catalog =
        serde_json::from_slice(bytes).map_err(|e| Error::invalid(format!("catalog JSON: {e}")))?;
    let decode = |s: &str| {
        STANDARD
            .decode(s)
            .map_err(|e| Error::invalid(format!("catalog base64: {e}")))
    };
    let kd = decode(&cat.keys)?;
    let bd = decode(&cat.buckets)?;
    let ed = decode(&cat.entries)?;
    let mut br = Reader::new(&bd);
    let n = count(&mut br, 1_000_000)?;
    let mut keys = Vec::new();
    let mut buckets = Vec::new();
    for _ in 0..n {
        let pos = br.u32()? as usize;
        let cnt = count(&mut br, 1_000_000)?;
        let mut entries = Vec::new();
        for _ in 0..cnt {
            entries.push(br.u32()? as usize);
        }
        buckets.push(entries);
        let mut kr = Reader::new(&kd);
        kr.seek(pos)?;
        let t = kr.u8()?;
        let key = match t {
            0 => {
                let len = kr.u32()? as usize;
                Some(kr.string(len)?)
            }
            1 => {
                let len = kr.u32()? as usize;
                if !len.is_multiple_of(2) {
                    return Err(Error::invalid("UTF16 catalog length"));
                }
                let bytes = kr.bytes(len)?;
                let words: Vec<_> = bytes
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect();
                Some(String::from_utf16(&words).map_err(|_| Error::invalid("UTF16 catalog key"))?)
            }
            _ => None,
        };
        keys.push(key);
    }
    br.finish()?;
    struct Loc {
        internal: usize,
        provider: i32,
        dep: i32,
    }
    let mut er = Reader::new(&ed);
    let n = count(&mut er, 1_000_000)?;
    let mut locs = Vec::new();
    for _ in 0..n {
        let internal = er.u32()? as usize;
        let provider = er.i32()?;
        let dep = er.i32()?;
        er.skip(16)?;
        index(&cat.internal_ids, internal)?;
        locs.push(Loc {
            internal,
            provider,
            dep,
        });
    }
    er.finish()?;
    let mut result: HashMap<String, Vec<Address>> = HashMap::new();
    for (i, key) in keys.into_iter().enumerate() {
        let Some(key) = key.filter(|k| k.starts_with("sprite/") || k.ends_with(".png")) else {
            continue;
        };
        for &j in index(&buckets, i)? {
            let l = index(&locs, j)?;
            let mut bundles = Vec::new();
            if l.dep >= 0 {
                for &d in index(&buckets, l.dep as usize)? {
                    let dep = index(&locs, d)?;
                    if dep.provider == 0 {
                        let full = index(&cat.internal_ids, dep.internal)?;
                        let name = full
                            .rsplit(['/', '\\'])
                            .next()
                            .ok_or_else(|| Error::invalid("bundle path"))?;
                        if name.is_empty() || name == ".." || name.contains(':') {
                            return Err(Error::invalid("unsafe bundle filename"));
                        }
                        bundles.push(name.to_owned());
                    }
                }
            }
            result.entry(key.clone()).or_default().push(Address {
                internal: index(&cat.internal_ids, l.internal)?.clone(),
                bundles,
            });
        }
    }
    Ok(result)
}
/// Decoded straight-alpha RGBA8, rows ordered top to bottom.
#[derive(Debug, Clone)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}
struct Loaded {
    bundle: Bundle,
    metadata: Vec<u8>,
    serialized: Serialized,
}
impl Loaded {
    fn open(path: &Path) -> Result<Self> {
        let bundle = Bundle::open(path)?;
        let node = bundle
            .nodes
            .iter()
            .find(|n| !n.name.ends_with(".resS") && !n.name.ends_with(".resource"))
            .ok_or_else(|| Error::missing("serialized node"))?;
        if node.offset != 0 {
            return Err(Error::unsupported("nonzero serialized node offset"));
        }
        let metadata = bundle.read(0, node.len)?;
        let serialized = Serialized::parse(&metadata)?;
        Ok(Self {
            bundle,
            metadata,
            serialized,
        })
    }
    // Unity 2022.3 SpriteAtlas layout verified against this client's type tree.
    fn atlas_sprite(&self, atlas: i64, key: &[u8]) -> Result<(i64, (f32, f32, f32, f32))> {
        let o = self
            .serialized
            .objects
            .get(&atlas)
            .filter(|o| o.class == 687078895)
            .ok_or_else(|| Error::missing("SpriteAtlas object"))?;
        let mut r = Reader::new(slice(&self.metadata, o.offset, o.size)?);
        r.string32()?;
        let sprites = count(&mut r, 100_000)?;
        r.skip(sprites * 12)?;
        let names = count(&mut r, 100_000)?;
        for _ in 0..names {
            r.string32()?;
        }
        let entries = count(&mut r, 100_000)?;
        for _ in 0..entries {
            let matches = r.bytes(24)? == key;
            let file = r.i32()?;
            let texture = r.i64()?;
            let alpha_file = r.i32()?;
            let alpha = r.i64()?;
            let rect = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
            let offset = (r.f32()?, r.f32()?);
            r.skip(8 + 16)?; // atlasRectOffset, uvTransform
            let scale = r.f32()?;
            let settings = r.u32()?;
            let secondary = count(&mut r, 1000)?;
            for _ in 0..secondary {
                r.skip(12)?;
                r.string32()?;
            }
            if matches {
                if file != 0 || alpha_file != 0 || alpha != 0 || secondary != 0 {
                    return Err(Error::unsupported("SpriteAtlas external/secondary texture"));
                }
                if offset != (0., 0.) || scale != 1. || !matches!(settings, 1 | 3) {
                    return Err(Error::unsupported("rotated, trimmed or scaled SpriteAtlas"));
                }
                return Ok((texture, rect));
            }
        }
        Err(Error::missing("SpriteAtlas render data key"))
    }
    fn texture(&self, key: &str) -> Result<Option<Texture>> {
        let Some(id) = self.serialized.container.get(key) else {
            return Ok(None);
        };
        let mut o = *self
            .serialized
            .objects
            .get(id)
            .ok_or_else(|| Error::missing("container target"))?;
        let mut rect = None;
        if o.class == 213 {
            let mut r = Reader::new(slice(&self.metadata, o.offset, o.size)?);
            r.string32()?;
            let x = r.f32()?;
            let y = r.f32()?;
            let w = r.f32()?;
            let h = r.f32()?;
            rect = Some((x, y, w, h));
            r.skip(8 + 16 + 4 + 8 + 4)?;
            r.skip(1)?;
            r.align(4)?;
            let render_key = r.bytes(24)?.to_vec();
            let n = count(&mut r, 10000)?;
            for _ in 0..n {
                r.string32()?;
            }
            if r.i32()? != 0 {
                return Err(Error::unsupported("external SpriteAtlas"));
            }
            let atlas_id = r.i64()?;
            let id = if atlas_id != 0 {
                let (texture, region) = self.atlas_sprite(atlas_id, &render_key)?;
                if region.2 != w || region.3 != h {
                    return Err(Error::unsupported("trimmed SpriteAtlas region"));
                }
                rect = Some(region);
                texture
            } else {
                if r.i32()? != 0 {
                    return Err(Error::unsupported("Sprite external texture"));
                }
                let id = r.i64()?;
                if r.i32()? != 0 || r.i64()? != 0 {
                    return Err(Error::unsupported("Sprite alpha texture"));
                }
                let secondary = count(&mut r, 1000)?;
                if secondary != 0 {
                    return Err(Error::unsupported("Sprite secondary textures"));
                }
                let submeshes = count(&mut r, 10000)?;
                r.skip(submeshes * 48)?;
                let indices = count(&mut r, MAX)?;
                r.skip(indices)?;
                r.align(4)?;
                r.u32()?;
                let channels = count(&mut r, 1000)?;
                r.skip(channels * 4)?;
                let vertices = count(&mut r, MAX)?;
                r.skip(vertices)?;
                r.align(4)?;
                let poses = count(&mut r, 10000)?;
                r.skip(poses * 64)?;
                let texture_rect = (r.f32()?, r.f32()?, r.f32()?, r.f32()?);
                let offset = (r.f32()?, r.f32()?);
                r.skip(8)?;
                let settings = r.u32()?;
                r.skip(16)?;
                let scale = r.f32()?;
                if texture_rect != (x, y, w, h)
                    || offset != (0., 0.)
                    || settings != 0
                    || scale != 1.
                {
                    return Err(Error::unsupported("packed, rotated or scaled Sprite"));
                }
                id
            };
            o = *self
                .serialized
                .objects
                .get(&id)
                .ok_or_else(|| Error::missing("Sprite texture"))?;
        }
        if o.class != 28 {
            return Err(Error::unsupported(format!(
                "expected Texture2D, found {}",
                o.class
            )));
        }
        let mut r = Reader::new(slice(&self.metadata, o.offset, o.size)?);
        r.string32()?;
        r.skip(6)?;
        r.align(4)?;
        let width = r.u32()?;
        let height = r.u32()?;
        r.skip(8)?;
        let fmt = r.i32()?;
        r.skip(4)?;
        r.skip(3)?;
        r.align(4)?;
        r.string32()?;
        r.skip(1)?;
        r.align(4)?;
        r.skip(12 + 24 + 8)?;
        let blob = count(&mut r, MAX)?;
        r.skip(blob)?;
        r.align(4)?;
        let sz = count(&mut r, MAX)?;
        let inline = r.bytes(sz)?;
        r.align(4)?;
        let streamed;
        let pixels = if sz != 0 {
            inline
        } else {
            let offset = usize64(r.u64()?)?;
            let len = r.u32()? as usize;
            let path = r.string32()?;
            let name = path
                .rsplit('/')
                .next()
                .ok_or_else(|| Error::invalid("stream path"))?;
            let node = self
                .bundle
                .nodes
                .iter()
                .find(|n| n.name == name)
                .ok_or_else(|| Error::missing(format!("texture stream {name}")))?;
            if offset.checked_add(len).is_none_or(|end| end > node.len) {
                return Err(Error::invalid("texture stream outside bundle node"));
            }
            streamed = self.bundle.read(node.offset + offset, len)?;
            &streamed
        };
        let w = width as usize;
        let h = height as usize;
        let n = w
            .checked_mul(h)
            .filter(|n| *n > 0 && *n <= MAX_PIXELS)
            .ok_or_else(|| Error::invalid("texture dimensions exceed limits"))?;
        let raw = match fmt {
            4 => slice(pixels, 0, n * 4)?.to_vec(),
            25 => {
                let needed = w.div_ceil(4) * h.div_ceil(4) * 16;
                slice(pixels, 0, needed)?;
                let mut decoded = vec![0u32; n];
                texture2ddecoder::decode_bc7(pixels, w, h, &mut decoded)
                    .map_err(|e| Error::invalid(format!("BC7: {e}")))?;
                decoded
                    .into_iter()
                    .flat_map(|c| [(c >> 16) as u8, (c >> 8) as u8, c as u8, (c >> 24) as u8])
                    .collect()
            }
            _ => return Err(Error::unsupported(format!("Texture2D format {fmt}"))),
        };
        let mut rgba = vec![0; n * 4];
        for y in 0..h {
            rgba[y * w * 4..(y + 1) * w * 4]
                .copy_from_slice(&raw[(h - y - 1) * w * 4..(h - y) * w * 4]);
        }
        let texture = Texture {
            width,
            height,
            rgba,
        };
        Ok(Some(match rect {
            Some(rect) => crop_sprite(texture, rect)?,
            None => texture,
        }))
    }
}
/// Sprite rectangles use bottom-left coordinates; decoded textures use top-left rows.
fn crop_sprite(texture: Texture, rect: (f32, f32, f32, f32)) -> Result<Texture> {
    let values = [rect.0, rect.1, rect.2, rect.3];
    if values
        .iter()
        .any(|v| !v.is_finite() || *v < 0. || v.fract() != 0. || *v > u32::MAX as f32)
    {
        return Err(Error::invalid("Sprite rectangle coordinates"));
    }
    let [x, y, width, height] = values.map(|v| v as u32);
    if width == 0
        || height == 0
        || x.checked_add(width).is_none_or(|end| end > texture.width)
        || y.checked_add(height).is_none_or(|end| end > texture.height)
    {
        return Err(Error::invalid("Sprite rectangle outside texture"));
    }
    if (x, y, width, height) == (0, 0, texture.width, texture.height) {
        return Ok(texture);
    }
    let top = texture.height - y - height;
    let mut rgba = Vec::with_capacity(width as usize * height as usize * 4);
    for row in top..top + height {
        let start = (row as usize * texture.width as usize + x as usize) * 4;
        rgba.extend_from_slice(slice(&texture.rgba, start, width as usize * 4)?);
    }
    Ok(Texture {
        width,
        height,
        rgba,
    })
}
/// Addressables reader. Caches one compressed bundle and its decoded object metadata.
pub struct UnityAssets {
    aa: PathBuf,
    addresses: HashMap<String, Vec<Address>>,
    cache: Mutex<Option<(String, Arc<Loaded>)>>,
}
impl UnityAssets {
    pub fn open(aa: &Path) -> Result<Self> {
        let bundle = Loaded::open(&aa.join("catalog.bundle"))?;
        let texts: Vec<_> = bundle
            .serialized
            .objects
            .values()
            .filter(|o| o.class == 49)
            .collect();
        if texts.len() != 1 {
            return Err(Error::unsupported(
                "catalog must contain exactly one TextAsset",
            ));
        }
        let o = texts[0];
        let mut r = Reader::new(slice(&bundle.metadata, o.offset, o.size)?);
        r.string32()?;
        let len = r.u32()? as usize;
        let addresses = catalog_addresses(r.bytes(len)?)?;
        Ok(Self {
            aa: aa.to_owned(),
            addresses,
            cache: Mutex::new(None),
        })
    }
    pub fn contains(&self, address: &str) -> bool {
        self.addresses.contains_key(&address.to_lowercase())
    }
    pub fn address_count(&self) -> usize {
        self.addresses.len()
    }
    /// Catalog keys only; does not open texture bundles or decode pixels.
    pub fn addresses(&self) -> impl Iterator<Item = &str> {
        self.addresses.keys().map(String::as_str)
    }
    pub fn decode_texture(&self, address: &str) -> Result<Texture> {
        let key = address.to_lowercase();
        let choices = self
            .addresses
            .get(&key)
            .ok_or_else(|| Error::missing(format!("texture address {address}")))?;
        for c in choices {
            for name in &c.bundles {
                let mut cache = self
                    .cache
                    .lock()
                    .map_err(|_| Error::invalid("bundle cache lock poisoned"))?;
                let loaded = if let Some((cached, data)) =
                    cache.as_ref().filter(|(cached, _)| cached == name)
                {
                    let _ = cached;
                    Arc::clone(data)
                } else {
                    let loaded = Arc::new(Loaded::open(
                        &self.aa.join("StandaloneWindows64").join(name),
                    )?);
                    *cache = Some((name.clone(), Arc::clone(&loaded)));
                    loaded
                };
                drop(cache);
                if let Some(texture) = loaded.texture(&c.internal)? {
                    return Ok(texture);
                }
            }
        }
        Err(Error::missing(format!("texture object for {address}")))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sprite_crop_converts_bottom_left_coordinates_and_checks_bounds() {
        let texture = || Texture {
            width: 3,
            height: 2,
            rgba: (0..6u8).flat_map(|v| [v, 0, 0, 255]).collect(),
        };
        let bottom = crop_sprite(texture(), (1., 0., 2., 1.)).unwrap();
        assert_eq!((bottom.width, bottom.height), (2, 1));
        assert_eq!(bottom.rgba, [4, 0, 0, 255, 5, 0, 0, 255]);
        assert_eq!(crop_sprite(texture(), (0., 1., 1., 1.)).unwrap().rgba[0], 0);
        for rect in [
            (2., 0., 2., 1.),
            (0., 2., 1., 1.),
            (-1., 0., 1., 1.),
            (0.5, 0., 1., 1.),
            (0., 0., 0., 1.),
            (f32::NAN, 0., 1., 1.),
        ] {
            assert!(crop_sprite(texture(), rect).is_err());
        }
    }
    #[test]
    fn malformed_bundle_is_rejected() {
        for b in [&[][..], b"UnityFS\0", b"bad\0"] {
            assert!(Bundle::parse(b.to_vec()).is_err());
        }
    }
    #[test]
    fn compression_limits_and_ranges() {
        assert!(decompress(&[], MAX + 1, 0).is_err());
        assert!(decompress(&[1], 2, 0).is_err());
        assert!(slice(&[1], usize::MAX, 1).is_err());
        assert!(decompress(&[], 0, 63).is_err());
    }
    #[test]
    fn invalid_catalog_is_rejected() {
        assert!(catalog_addresses(b"{}").is_err());
    }
    #[test]
    fn bundle_ranges_cross_blocks_without_inflating_unrelated_data() {
        let bundle = Bundle {
            compressed: b"abc\x30def".to_vec(),
            blocks: vec![
                Block {
                    packed_offset: 0,
                    packed_len: 3,
                    offset: 0,
                    len: 3,
                    flags: 0,
                },
                Block {
                    packed_offset: 3,
                    packed_len: 4,
                    offset: 3,
                    len: 3,
                    flags: 2,
                },
                Block {
                    packed_offset: 7,
                    packed_len: 0,
                    offset: 6,
                    len: MAX,
                    flags: 63,
                },
            ],
            unpacked_len: MAX + 6,
            nodes: vec![],
        };
        assert_eq!(bundle.read(2, 3).unwrap(), b"cde");
        assert!(bundle.read(6, 1).is_err());
        assert!(bundle.read(usize::MAX, 2).is_err());
        assert!(bundle.read(0, MAX + 1).is_err());
    }
}
#[cfg(test)]
mod installed_tests {
    use super::*;
    #[test]
    #[ignore = "requires DNFC_CLIENT pointing to the installed Classic client"]
    fn installed_catalog_and_textures() -> Result<()> {
        let root = std::env::var_os("DNFC_CLIENT").ok_or_else(|| Error::missing("DNFC_CLIENT"))?;
        let aa = PathBuf::from(root).join("DNFC_Data/StreamingAssets/aa");
        let assets = UnityAssets::open(&aa)?;
        assert!(assets.address_count() > 80000);
        let icon = assets.decode_texture("sprite/item/avatar/fighter/ft_acoat/1.png")?;
        assert_eq!(
            (icon.width, icon.height, icon.rgba.len()),
            (28, 28, 28 * 28 * 4)
        );
        let atlas = assets.decode_texture(
            "sprite/character/fighter/equipment/avatar/face/ft_face0000b.img_0.png",
        )?;
        assert_eq!((atlas.width, atlas.height), (256, 256));
        assert!(atlas.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        if let Some(out) = std::env::var_os("DNF_TEXTURE_TEST_OUTPUT") {
            let p = PathBuf::from(out);
            fs::create_dir_all(&p)?;
            image::save_buffer(
                p.join("rust-icon.png"),
                &icon.rgba,
                icon.width,
                icon.height,
                image::ColorType::Rgba8,
            )
            .map_err(|e| Error::invalid(e.to_string()))?;
            image::save_buffer(
                p.join("rust-face.png"),
                &atlas.rgba,
                atlas.width,
                atlas.height,
                image::ColorType::Rgba8,
            )
            .map_err(|e| Error::invalid(e.to_string()))?;
        }
        Ok(())
    }
}
