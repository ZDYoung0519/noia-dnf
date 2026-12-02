use crate::{Error, Result};

pub(crate) const MAX_RECORD_BYTES: usize = 64 * 1024 * 1024;
pub(crate) const MAX_BUNDLE_BYTES: usize = 512 * 1024 * 1024;

/// Raw LZ4 block decoder with bounded input, output and overlapping matches.
pub(crate) fn lz4(input: &[u8], expected: usize) -> Result<Vec<u8>> {
    if expected > MAX_BUNDLE_BYTES {
        return Err(Error::invalid("LZ4 output exceeds limit"));
    }
    let mut output = Vec::with_capacity(expected);
    let mut pos = 0;
    fn length(input: &[u8], pos: &mut usize, base: usize) -> Result<usize> {
        let mut n = base;
        if base == 15 {
            loop {
                let b = *input
                    .get(*pos)
                    .ok_or_else(|| Error::invalid("truncated LZ4 length"))?;
                *pos += 1;
                n = n
                    .checked_add(b as usize)
                    .ok_or_else(|| Error::invalid("LZ4 length overflow"))?;
                if b != 255 {
                    break;
                }
            }
        }
        Ok(n)
    }
    while pos < input.len() {
        let token = input[pos];
        pos += 1;
        let literal = length(input, &mut pos, (token >> 4) as usize)?;
        if literal > expected.saturating_sub(output.len()) {
            return Err(Error::invalid("LZ4 literal exceeds output"));
        }
        let end = pos
            .checked_add(literal)
            .ok_or_else(|| Error::invalid("LZ4 input overflow"))?;
        output.extend_from_slice(
            input
                .get(pos..end)
                .ok_or_else(|| Error::invalid("truncated LZ4 literal"))?,
        );
        pos = end;
        if pos == input.len() {
            break;
        }
        let off = input
            .get(pos..pos + 2)
            .ok_or_else(|| Error::invalid("truncated LZ4 offset"))?;
        let distance = u16::from_le_bytes([off[0], off[1]]) as usize;
        pos += 2;
        if distance == 0 || distance > output.len() {
            return Err(Error::invalid("invalid LZ4 match distance"));
        }
        let count = length(input, &mut pos, (token & 15) as usize)?
            .checked_add(4)
            .ok_or_else(|| Error::invalid("LZ4 match overflow"))?;
        if count > expected.saturating_sub(output.len()) {
            return Err(Error::invalid("LZ4 match exceeds output"));
        }
        // Copy the available match, then double from the bytes just produced.
        // This preserves overlapping LZ4 matches without a per-byte push loop
        // when decoding large texture bundles in a debug build.
        let start = output.len() - distance;
        let mut remaining = count;
        while remaining > 0 {
            let copied = remaining.min(output.len() - start);
            output.extend_from_within(start..start + copied);
            remaining -= copied;
        }
    }
    if output.len() != expected {
        return Err(Error::invalid(format!(
            "LZ4 output length {} != {expected}",
            output.len()
        )));
    }
    Ok(output)
}

pub(crate) fn record(input: &[u8]) -> Result<Vec<u8>> {
    let end = input
        .len()
        .checked_sub(4)
        .ok_or_else(|| Error::invalid("missing record length trailer"))?;
    let expected = u32::from_le_bytes(input[end..].try_into().unwrap()) as usize;
    if expected > MAX_RECORD_BYTES {
        return Err(Error::invalid("record exceeds decompression limit"));
    }
    lz4(&input[..end], expected)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn literals_and_overlapping_match() {
        assert_eq!(lz4(&[0x30, b'a', b'b', b'c'], 3).unwrap(), b"abc");
        assert_eq!(lz4(&[0x11, b'a', 1, 0, 0], 6).unwrap(), b"aaaaaa");
        assert_eq!(
            lz4(&[0x36, b'a', b'b', b'c', 3, 0, 0], 13).unwrap(),
            b"abcabcabcabca"
        );
    }
    #[test]
    fn corrupt_blocks_return_errors() {
        for b in [&[0xf0][..], &[0x10][..], &[0, 0, 0][..], &[0, 1, 0][..]] {
            assert!(lz4(b, 8).is_err());
        }
        assert!(lz4(&[0x30, b'a', b'b', b'c'], 2).is_err());
        assert!(record(&[1, 2, 3]).is_err());
        assert!(record(&[0, 255, 255, 255, 255]).is_err());
    }
}
