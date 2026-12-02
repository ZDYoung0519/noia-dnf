use crate::{Error, Result};

pub(crate) struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}
impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    pub fn position(&self) -> usize {
        self.pos
    }
    pub fn remaining(&self) -> usize {
        self.data.len() - self.pos
    }
    pub fn seek(&mut self, pos: usize) -> Result<()> {
        if pos > self.data.len() {
            return Err(Error::invalid(format!(
                "offset {pos} exceeds {} bytes",
                self.data.len()
            )));
        }
        self.pos = pos;
        Ok(())
    }
    pub fn skip(&mut self, n: usize) -> Result<()> {
        self.bytes(n).map(|_| ())
    }
    pub fn align(&mut self, n: usize) -> Result<()> {
        if !n.is_power_of_two() {
            return Err(Error::invalid("invalid alignment"));
        }
        let p = self
            .pos
            .checked_add(n - 1)
            .ok_or_else(|| Error::invalid("alignment overflow"))?
            & !(n - 1);
        self.seek(p)
    }
    pub fn bytes(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| Error::invalid("length overflow"))?;
        let b = self.data.get(self.pos..end).ok_or_else(|| {
            Error::invalid(format!(
                "truncated record at {} requesting {n} bytes",
                self.pos
            ))
        })?;
        self.pos = end;
        Ok(b)
    }
    pub fn u8(&mut self) -> Result<u8> {
        Ok(self.bytes(1)?[0])
    }
    pub fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    pub fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }
    pub fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn i32(&mut self) -> Result<i32> {
        Ok(self.u32()? as i32)
    }
    pub fn u64(&mut self) -> Result<u64> {
        Ok(u64::from_le_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    pub fn i64(&mut self) -> Result<i64> {
        Ok(self.u64()? as i64)
    }
    pub fn f32(&mut self) -> Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }
    pub fn f64(&mut self) -> Result<f64> {
        Ok(f64::from_bits(self.u64()?))
    }
    pub fn be_u16(&mut self) -> Result<u16> {
        Ok(u16::from_be_bytes(self.bytes(2)?.try_into().unwrap()))
    }
    pub fn be_u32(&mut self) -> Result<u32> {
        Ok(u32::from_be_bytes(self.bytes(4)?.try_into().unwrap()))
    }
    pub fn be_u64(&mut self) -> Result<u64> {
        Ok(u64::from_be_bytes(self.bytes(8)?.try_into().unwrap()))
    }
    pub fn str7(&mut self) -> Result<String> {
        let mut len = 0u32;
        for shift in (0..35).step_by(7) {
            let b = self.u8()?;
            if shift == 28 && b > 7 {
                return Err(Error::invalid("7-bit string length overflow"));
            }
            len |= u32::from(b & 127) << shift;
            if b & 128 == 0 {
                return self.string(len as usize);
            }
        }
        Err(Error::invalid("unterminated 7-bit length"))
    }
    pub fn string(&mut self, len: usize) -> Result<String> {
        String::from_utf8(self.bytes(len)?.to_vec())
            .map_err(|e| Error::invalid(format!("UTF-8: {e}")))
    }
    pub fn string32(&mut self) -> Result<String> {
        let n = self.u32()? as usize;
        let s = self.string(n)?;
        self.align(4)?;
        Ok(s)
    }
    pub fn cstring(&mut self) -> Result<String> {
        let n = self.data[self.pos..]
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| Error::invalid("unterminated string"))?;
        let s = self.string(n)?;
        self.skip(1)?;
        Ok(s)
    }
    pub fn finish(&self) -> Result<()> {
        if self.remaining() == 0 {
            Ok(())
        } else {
            Err(Error::invalid(format!(
                "{} trailing bytes",
                self.remaining()
            )))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn malformed_lengths_and_offsets_are_errors() {
        assert!(Reader::new(&[0xff; 5]).str7().is_err());
        assert!(Reader::new(&[4, b'a']).str7().is_err());
        assert!(Reader::new(&[1]).bytes(usize::MAX).is_err());
        assert!(Reader::new(&[]).align(0).is_err());
        assert!(Reader::new(&[0, 1]).finish().is_err());
    }
}
