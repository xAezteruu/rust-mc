//! Varint / varlong + string + primitives. Mirrors Minecraft wire encoding.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum DecodeError {
    #[error("unexpected end of buffer")]
    Eof,
    #[error("varint too long")]
    TooLong,
    #[error("invalid utf8 in string")]
    Utf8(#[from] std::str::Utf8Error),
}

pub fn write_varint(buf: &mut Vec<u8>, v: i32) {
    // two's-complement 32-bit (MC convention), logical shift so negatives terminate
    let mut v = v as u32;
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v != 0 { buf.push(b | 0x80); } else { buf.push(b); return; }
    }
}

/// Returns (value, bytes consumed). Negative ids decode as unsigned 32-bit.
pub fn read_varint(b: &[u8]) -> Result<(i32, usize), DecodeError> {
    let mut n: u32 = 0;
    for i in 0..5 {
        let byte = *b.get(i).ok_or(DecodeError::Eof)?;
        n |= ((byte & 0x7F) as u32) << (7 * i);
        if byte & 0x80 == 0 {
            return Ok((n as i32, i + 1));
        }
    }
    Err(DecodeError::TooLong)
}

pub fn read_varlong(b: &[u8]) -> Result<(i64, usize), DecodeError> {
    let mut n: u64 = 0;
    for i in 0..10 {
        let byte = *b.get(i).ok_or(DecodeError::Eof)?;
        n |= (((byte & 0x7F) as u64) << (7 * i)) ;
        if byte & 0x80 == 0 {
            return Ok((n as i64, i + 1));
        }
    }
    Err(DecodeError::TooLong)
}

pub fn write_string(buf: &mut Vec<u8>, s: &str) {
    write_varint(buf, s.len() as i32);
    buf.extend_from_slice(s.as_bytes());
}

pub fn read_string(b: &[u8]) -> Result<(&str, usize), DecodeError> {
    let (len, mut off) = read_varint(b)?;
    let len = len as usize;
    let end = off.checked_add(len).ok_or(DecodeError::Eof)?;
    let s = std::str::from_utf8(b.get(off..end).ok_or(DecodeError::Eof)?)?;
    Ok((s, end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varint_roundtrip() {
        for v in [0, 1, 127, 128, 255, 2097151, i32::MAX, -1] {
            let mut b = Vec::new();
            write_varint(&mut b, v);
            assert_eq!(read_varint(&b).unwrap(), (v, b.len()));
        }
    }

    #[test]
    fn string_roundtrip() {
        let mut b = Vec::new();
        write_string(&mut b, "RustTeru");
        let (s, used) = read_string(&b).unwrap();
        assert_eq!((s, used), ("RustTeru", b.len()));
    }
}
