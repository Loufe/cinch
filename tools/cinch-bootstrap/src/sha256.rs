//! FIPS 180-4 SHA-256 implementation and streaming file helpers.
use std::fs::File;
use std::io::{self, Read};
use std::path::Path;

#[cfg(target_os = "macos")]
mod apple;
#[cfg(target_os = "macos")]
pub use apple::{digest_bytes, Sha256};
#[cfg(any(test, not(target_os = "macos")))]
mod portable;
#[cfg(not(target_os = "macos"))]
pub use portable::{digest_bytes, Sha256};

impl Sha256 {
    pub fn hexdigest(self) -> String {
        hex(self.finalize())
    }
}

fn hex(bytes: [u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(64);
    for b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 15) as usize] as char);
    }
    out
}

impl Default for Sha256 {
    fn default() -> Self {
        Self::new()
    }
}

pub fn digest(data: &[u8]) -> String {
    hex(digest_bytes(data))
}

pub fn file_hash(path: &Path) -> io::Result<String> {
    let mut f = File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1024 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        h.update(&buf[..n]);
    }
    Ok(h.hexdigest())
}

pub fn same_file_bytes(left: &Path, right: &Path) -> io::Result<bool> {
    let mut f1 = File::open(left)?;
    let mut f2 = File::open(right)?;
    let mut b1 = vec![0u8; 1024 * 1024];
    let mut b2 = vec![0u8; 1024 * 1024];
    loop {
        let n1 = read_full_or_eof(&mut f1, &mut b1)?;
        let n2 = read_full_or_eof(&mut f2, &mut b2)?;
        if n1 != n2 || b1[..n1] != b2[..n2] {
            return Ok(false);
        }
        if n1 == 0 {
            return Ok(true);
        }
    }
}

fn read_full_or_eof(file: &mut File, buf: &mut [u8]) -> io::Result<usize> {
    let mut total = 0;
    while total < buf.len() {
        let n = file.read(&mut buf[total..])?;
        if n == 0 {
            break;
        }
        total += n;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn streaming_and_cloned_states_match_portable_digest() {
        let bytes: Vec<_> = (0..4097).map(|i| i as u8).collect();
        for n in [0, 1, 55, 56, 63, 64, 65, 4095, 4096, 4097] {
            let input = &bytes[..n];
            let expected = portable::digest_bytes(input);
            assert_eq!(digest_bytes(input), expected);
            let mut ctx = Sha256::new();
            for chunk in input.chunks(37) {
                ctx.update(chunk);
            }
            assert_eq!(ctx.clone().finalize(), expected);
            ctx.update(b"x");
            assert_eq!(
                ctx.finalize(),
                portable::digest_bytes(&[input, b"x"].concat())
            );
        }
    }
}
