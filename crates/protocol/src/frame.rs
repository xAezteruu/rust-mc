//! Packet framing: length-prefixed frames, optional zlib compression (1.8+).

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::{Read, Write};
use thiserror::Error;

use crate::varint::{read_varint, write_varint};

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad frame")]
    Bad,
}

/// Encode one frame. `threshold = 0` means no compression.
pub fn encode_frame(payload: &[u8], threshold: i32) -> Vec<u8> {
    let mut out = Vec::with_capacity(payload.len() + 8);
    if threshold <= 0 {
        write_varint(&mut out, payload.len() as i32);
        out.extend_from_slice(payload);
        return out;
    }
    let mut body = Vec::new();
    if payload.len() as i32 >= threshold {
        write_varint(&mut body, 0); // data length field, 0 would mean uncompressed
        body.clear();
        write_varint(&mut body, payload.len() as i32);
        let mut z = ZlibEncoder::new(Vec::new(), Compression::new(6));
        z.write_all(payload).unwrap();
        body.extend(z.finish().unwrap());
    } else {
        write_varint(&mut body, 0); // uncompressed marker
        body.extend_from_slice(payload);
    }
    write_varint(&mut out, body.len() as i32);
    out.extend_from_slice(&body);
    out
}

/// Decode one frame from `buf`. Returns (packet payload, bytes consumed).
pub fn decode_frame(buf: &[u8], threshold: i32) -> Result<(Vec<u8>, usize), FrameError> {
    let (flen, mut off) = read_varint(buf).map_err(|_| FrameError::Bad)?;
    let end = off + flen as usize;
    let frame = buf.get(off..end).ok_or(FrameError::Bad)?;
    let total = end;
    if threshold <= 0 {
        return Ok((frame.to_vec(), total));
    }
    let (dlen, doff) = read_varint(frame).map_err(|_| FrameError::Bad)?;
    if dlen == 0 {
        return Ok((frame[doff..].to_vec(), total));
    }
    let mut z = ZlibDecoder::new(&frame[doff..]);
    let mut out = Vec::with_capacity(dlen as usize);
    z.read_to_end(&mut out)?;
    Ok((out, total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_uncompressed() {
        let f = encode_frame(b"hello", 0);
        assert_eq!(decode_frame(&f, 0).unwrap(), (b"hello".to_vec(), f.len()));
    }

    #[test]
    fn roundtrip_compressed() {
        let data = vec![7u8; 512];
        let f = encode_frame(&data, 256);
        assert_eq!(decode_frame(&f, 256).unwrap().0, data);
    }
}
