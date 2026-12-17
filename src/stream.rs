/// Big-endian writer matching fheroes2 `OStreamBase` with `setBigendian(true)`.
#[derive(Default)]
pub struct BeWriter {
    buf: Vec<u8>,
}

impl BeWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn into_inner(self) -> Vec<u8> {
        self.buf
    }

    pub fn put_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    pub fn put_bool(&mut self, v: bool) {
        self.put_u8(u8::from(v));
    }

    pub fn put_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn put_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_be_bytes());
    }

    pub fn put_i8(&mut self, v: i8) {
        self.put_u8(v as u8);
    }

    pub fn put_i16(&mut self, v: i16) {
        self.put_u16(v as u16);
    }

    pub fn put_i32(&mut self, v: i32) {
        self.put_u32(v as u32);
    }

    pub fn put_str(&mut self, s: &str) {
        self.put_u32(s.len() as u32);
        self.buf.extend_from_slice(s.as_bytes());
    }

    /// `std::vector<T>`: u32 count then items.
    pub fn put_vec_len(&mut self, len: usize) {
        self.put_u32(len as u32);
    }

    /// `std::array<T, N>` also writes a length prefix equal to N.
    pub fn put_array_u8<const N: usize>(&mut self, items: &[u8; N]) {
        self.put_u32(N as u32);
        self.buf.extend_from_slice(items);
    }

    pub fn put_array_i8<const N: usize>(&mut self, items: &[i8; N]) {
        self.put_u32(N as u32);
        for v in items {
            self.put_i8(*v);
        }
    }

    pub fn put_array_i32<const N: usize>(&mut self, items: &[i32; N]) {
        self.put_u32(N as u32);
        for v in items {
            self.put_i32(*v);
        }
    }
}

/// Big-endian reader matching fheroes2 `IStreamBase` with `setBigendian(true)`.
pub struct BeReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BeReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    fn need(&self, n: usize) -> Result<(), String> {
        if self.remaining() < n {
            Err(format!("truncated fh2m stream (need {n} bytes, have {})", self.remaining()))
        } else {
            Ok(())
        }
    }

    pub fn get_u8(&mut self) -> Result<u8, String> {
        self.need(1)?;
        let v = self.data[self.pos];
        self.pos += 1;
        Ok(v)
    }

    pub fn get_u16(&mut self) -> Result<u16, String> {
        self.need(2)?;
        let v = u16::from_be_bytes(self.data[self.pos..self.pos + 2].try_into().unwrap());
        self.pos += 2;
        Ok(v)
    }

    pub fn get_u32(&mut self) -> Result<u32, String> {
        self.need(4)?;
        let v = u32::from_be_bytes(self.data[self.pos..self.pos + 4].try_into().unwrap());
        self.pos += 4;
        Ok(v)
    }

    pub fn get_i32(&mut self) -> Result<i32, String> {
        Ok(self.get_u32()? as i32)
    }

    pub fn get_str(&mut self) -> Result<String, String> {
        let len = self.get_u32()? as usize;
        self.need(len)?;
        let s = String::from_utf8_lossy(&self.data[self.pos..self.pos + len]).into_owned();
        self.pos += len;
        Ok(s)
    }

}
