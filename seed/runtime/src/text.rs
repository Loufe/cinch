//! Text conversion and content identity for the P31 canonical form
//! (JSON and canonical serialization): SHA-256 at content-addressing
//! strength and deterministic decimal formatting and parsing for
//! `F64`.
//!
//! The language surface reaches these through the `cinch.runtime.text*`
//! intrinsics (`seed/src/core.rs`, `TextOp`): `textSha256` hashes a
//! `Bytes` buffer into a fresh 32-byte `Bytes` buffer, `textF64ToDecimal`
//! renders one float's shortest round-trip decimal text and
//! `textF64FromDecimal` parses one back. Both decimal conversions agree
//! with the Rust standard library's `f64` formatting (`{:e}`, the
//! shortest digits that round trip) and `FromStr` (correctly rounded),
//! so `parse . print` is the identity on every finite `F64`.
//!
//! `cinch_text_f64_from_decimal` faults on a spelling that is not a
//! decimal number (`Error::MalformedDecimal`, exit 71): the JSON
//! grammar validates spellings before the conversion, so a failure is
//! a broken contract, not a user-level outcome.
//!
//! SHA-256 is implemented here (FIPS 180-4) rather than in the
//! language, matching the runtime rule that a content-identity hash is
//! a `cinch_*` extern (`#[unsafe(no_mangle)]`, `nm`-verified by the
//! tests below).

use crate::error::Error;

// ---------------------------------------------------------------------------
// SHA-256 (FIPS 180-4)
// ---------------------------------------------------------------------------

/// The 64 round constants (first 32 bits of the cube roots of the first
/// 64 primes).
const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// Initial hash values for SHA-256 (first 32 bits of the square roots of
/// the first 8 primes).
const SHA256_IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
    0x5be0cd19,
];

/// The SHA-256 digest of `data`: 32 bytes, the FIPS 180-4 hash.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    #[cfg(target_os = "macos")]
    if let Some(digest) = crate::sys::darwin::sha256(data) {
        return digest;
    }
    sha256_portable(data)
}

#[inline]
fn sha256_compress(h: &mut [u32; 8], chunk: &[u8]) {
    let mut w = [0u32; 64];
    for (i, word) in chunk.chunks_exact(4).enumerate() {
        w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
    }
    for i in 16..64 {
        let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
        let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
        w[i] = w[i - 16]
            .wrapping_add(s0)
            .wrapping_add(w[i - 7])
            .wrapping_add(s1);
    }
    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
    for i in 0..64 {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = hh
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K[i])
            .wrapping_add(w[i]);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        hh = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }
    h[0] = h[0].wrapping_add(a);
    h[1] = h[1].wrapping_add(b);
    h[2] = h[2].wrapping_add(c);
    h[3] = h[3].wrapping_add(d);
    h[4] = h[4].wrapping_add(e);
    h[5] = h[5].wrapping_add(f);
    h[6] = h[6].wrapping_add(g);
    h[7] = h[7].wrapping_add(hh);
}

#[inline]
fn sha256_finish_stream(mut h: [u32; 8], data: &[u8], total_bytes: u64) -> [u8; 32] {
    // Compress the input in place. Only the tail needs a writable buffer.
    let chunks = data.chunks_exact(64);
    let remainder = chunks.remainder();
    let mut padded = [0u8; 128];
    padded[..remainder.len()].copy_from_slice(remainder);
    padded[remainder.len()] = 0x80;
    let end = if remainder.len() < 56 { 64 } else { 128 };
    let bits = total_bytes.wrapping_mul(8).to_be_bytes();
    padded[end - bits.len()..end].copy_from_slice(&bits);
    for chunk in chunks.chain(padded[..end].chunks_exact(64)) {
        sha256_compress(&mut h, chunk);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn sha256_portable(data: &[u8]) -> [u8; 32] {
    sha256_finish_stream(SHA256_IV, data, data.len() as u64)
}

// ---------------------------------------------------------------------------
// The extern "C" word ABI (runtime ABI, `seed/runtime/src/lib.rs`)
// ---------------------------------------------------------------------------

/// `textSha256 :: Bytes -> Bytes`: the SHA-256 digest of a buffer as a
/// fresh 32-byte buffer.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_text_sha256(word: i64) -> i64 {
    let buf = unsafe { crate::abi::as_bytes(word) };
    let digest = sha256(buf.as_slice());
    crate::abi::box_bytes_copy_slice(&digest)
}

/// `textF64ToDecimal :: F64 -> Bytes`: the shortest round-trip decimal
/// text of one float (`{:e}` scientific form), as a fresh buffer,
/// computed via Dragonbox / Zmij without formatting allocations.
#[unsafe(no_mangle)]
pub extern "C" fn cinch_text_f64_to_decimal(v: f64) -> i64 {
    let mut buf = [0u8; 32];
    let len = crate::dragonbox::format_f64_sci(v, &mut buf);
    crate::abi::box_bytes_copy_slice(&buf[..len])
}

/// `textF64FromDecimal :: Bytes -> F64`: the float one decimal spelling
/// stands for (correctly rounded). A spelling that is not a decimal
/// number takes the defined `MalformedDecimal` fault.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn cinch_text_f64_from_decimal(word: i64) -> f64 {
    let buf = unsafe { crate::abi::as_bytes(word) };
    match std::str::from_utf8(buf.as_slice())
        .ok()
        .and_then(|s| s.parse::<f64>().ok())
    {
        Some(v) => v,
        None => crate::abi::raise(Error::MalformedDecimal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(digest: &[u8; 32]) -> String {
        digest.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_matches_the_fips_180_4_vectors() {
        let million = vec![b'a'; 1_000_000];
        let vectors: &[(&[u8], &str)] = &[
            (b"", "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"),
            (b"abc", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"),
            (
                b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq",
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
            // 56 bytes forces a second padding block. 64 bytes fills the
            // first data block before adding padding.
            (&[b'a'; 56], "b35439a4ac6f0948b6d6f9e3c6af0f5f590ce20f1bde7090ef7970686ec6738a"),
            (&[b'a'; 64], "ffe054fe7ae0cb6dc65c3af9b61d5209f439851db43d0ba5997337df154668eb"),
            (&million, "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"),
        ];
        for &(input, expected) in vectors {
            assert_eq!(hex(&sha256(input)), expected);
            assert_eq!(hex(&sha256_portable(input)), expected);
        }
    }

    #[test]
    fn sha256_agrees_across_padding_boundaries_and_large_inputs() {
        let lengths = [
            0usize, 1, 55, 56, 63, 64, 65, 111, 112, 119, 120, 127, 128, 129, 255, 256, 1_048_576,
        ];
        let max_len = *lengths.last().unwrap();
        let buf: Vec<u8> = (0..max_len).map(|i| (i.wrapping_mul(37).wrapping_add(13)) as u8).collect();

        for &len in &lengths {
            let slice = &buf[..len];
            assert_eq!(sha256(slice), sha256_portable(slice), "sha256 len={len}");
        }
    }

    #[test]
    fn f64_decimal_text_round_trips() {
        for v in [
            0.0f64,
            -0.0,
            1.0,
            -1.0,
            0.5,
            2.5,
            100.0,
            1e21,
            1e-7,
            3.141592653589793,
            2.718281828459045,
            f64::MIN_POSITIVE,
            f64::MAX,
            5e-324,
            -42.625,
            123456789.123456789,
        ] {
            let word = cinch_text_f64_to_decimal(v);
            let back = unsafe { cinch_text_f64_from_decimal(word) };
            assert_eq!(back.to_bits(), v.to_bits(), "round trip of {v:e}");
        }
    }

    #[test]
    fn f64_decimal_text_is_the_shortest_scientific_form() {
        let text = |v: f64| {
            let word = cinch_text_f64_to_decimal(v);
            let buf = unsafe { crate::abi::as_bytes(word) };
            String::from_utf8(buf.as_slice().to_vec()).expect("ascii")
        };
        assert_eq!(text(2.5), "2.5e0");
        assert_eq!(text(-42.0), "-4.2e1");
        assert_eq!(text(100.0), "1e2");
    }

    #[test]
    fn dragonbox_f64_matches_std_fmt_and_round_trips() {
        let format_got = |v: f64| {
            let mut buf = [0u8; 32];
            let len = crate::dragonbox::format_f64_sci(v, &mut buf);
            String::from_utf8(buf[..len].to_vec()).expect("ascii")
        };
        let check_one = |v: f64| {
            let got = format_got(v);
            let std_s = format!("{v:e}");
            if v.is_nan() {
                assert_eq!(got, "NaN");
                return;
            }
            if v.is_infinite() {
                assert_eq!(got, std_s);
                return;
            }
            let parsed: f64 = got.parse().expect("valid float");
            assert_eq!(
                parsed.to_bits(),
                v.to_bits(),
                "round-trip mismatch for {v:e} ({:#018x}): got={got}",
                v.to_bits()
            );
            assert_eq!(
                got.len(),
                std_s.len(),
                "length mismatch for {v:e} ({:#018x}): got={got} std={std_s}",
                v.to_bits()
            );
            if got != std_s {
                // Only exact binary midpoint ties can break round-to-even vs round-half-away.
                let std_parsed: f64 = std_s.parse().expect("valid std float");
                assert_eq!(std_parsed.to_bits(), v.to_bits());
                let g_sig_end = got.find('e').unwrap();
                let s_sig_end = std_s.find('e').unwrap();
                assert_eq!(got[g_sig_end..], std_s[s_sig_end..]);
                let g_last = got.as_bytes()[g_sig_end - 1];
                let s_last = std_s.as_bytes()[s_sig_end - 1];
                assert!(
                    g_last.abs_diff(s_last) <= 1 && &got[..g_sig_end - 1] == &std_s[..s_sig_end - 1],
                    "non-tie difference for {v:e}: got={got} std={std_s}"
                );
            }
        };

        for &special in &[
            0.0f64,
            -0.0,
            f64::NAN,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            f64::MAX,
            -f64::MAX,
            f64::from_bits(1),
            f64::from_bits(2),
            f64::from_bits((1u64 << 52) - 1),
            f64::from_bits(1u64 << 52),
            f64::from_bits((1u64 << 52) + 1),
            f64::from_bits(0x3e60_0000_0000_0000), // 2^-25 tie
            1e-7,
            1e-6,
            1e20,
            1e21,
            0.1,
            0.2,
            0.3,
            3.141592653589793,
            1234567890123456.0,
        ] {
            check_one(special);
        }
        for exp in -1074..=1023 {
            let p2 = 2.0f64.powi(exp);
            check_one(p2);
            check_one(-p2);
            let bits = p2.to_bits();
            if bits > 1 {
                check_one(f64::from_bits(bits - 1));
            }
            check_one(f64::from_bits(bits + 1));
        }
        for p in -324..=308 {
            if let Ok(v) = format!("1e{p}").parse::<f64>() {
                check_one(v);
                check_one(-v);
            }
        }
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        for _ in 0..100_000 {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            let bits = seed.wrapping_mul(0x2545_f491_4f6c_dd1d);
            let v = f64::from_bits(bits);
            if v.is_finite() {
                check_one(v);
            }
        }
    }

    #[test]
    fn dragonbox_f32_round_trips_and_is_minimal() {
        let check_one = |v: f32| {
            let (sig, exp10) = crate::dragonbox::dragonbox_f32_parts(v);
            if v == 0.0 {
                assert_eq!((sig, exp10), (0, 0));
                return;
            }
            assert!(sig > 0 && sig % 10 != 0, "trailing zero for {v}: sig={sig}");
            let sign = if v.is_sign_negative() { "-" } else { "" };
            let formatted = format!("{sign}{sig}e{exp10}");
            let parsed: f32 = formatted.parse().expect("valid f32 decimal");
            assert_eq!(
                parsed.to_bits(),
                v.to_bits(),
                "f32 round trip mismatch for {v} ({:#010x}): {formatted}",
                v.to_bits()
            );
            if sig >= 10 {
                // Dropping the last digit must not preserve round-trip identity.
                let shorter = format!("{sign}{}e{}", sig / 10, exp10 + 1);
                if let Ok(sp) = shorter.parse::<f32>() {
                    assert_ne!(
                        sp.to_bits(),
                        v.to_bits(),
                        "non-minimal f32 for {v} ({:#010x}): {formatted} vs {shorter}",
                        v.to_bits()
                    );
                }
            }
        };

        for &special in &[
            0.0f32,
            -0.0,
            f32::MIN_POSITIVE,
            -f32::MIN_POSITIVE,
            f32::MAX,
            -f32::MAX,
            f32::from_bits(1),
            f32::from_bits(2),
            f32::from_bits((1u32 << 23) - 1),
            f32::from_bits(1u32 << 23),
            f32::from_bits((1u32 << 23) + 1),
            0.1f32,
            0.2f32,
            0.3f32,
            1e-7f32,
            1e-6f32,
            1e20f32,
            1e21f32,
            std::f32::consts::PI,
        ] {
            check_one(special);
        }
        for exp in -149..=127 {
            let p2 = 2.0f32.powi(exp);
            check_one(p2);
            check_one(-p2);
            let bits = p2.to_bits();
            if bits > 1 {
                check_one(f32::from_bits(bits - 1));
            }
            check_one(f32::from_bits(bits + 1));
        }
        let mut seed: u64 = 0xd1b5_4a32_d192_ed03;
        for _ in 0..100_000 {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            let bits = (seed.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 32) as u32;
            let v = f32::from_bits(bits);
            if v.is_finite() {
                check_one(v);
            }
        }
    }

    #[test]
    fn the_text_externs_are_nm_visible() {
        let candidates = crate::test_artifacts::runtime_archives();
        let syms = [
            "cinch_text_sha256",
            "cinch_text_f64_to_decimal",
            "cinch_text_f64_from_decimal",
        ];
        for archive in &candidates {
            let out = std::process::Command::new("nm")
                .arg(archive)
                .output()
                .expect("run nm on the runtime artifact");
            let listing = String::from_utf8_lossy(&out.stdout);
            let all_present = syms.iter().all(|sym| {
                listing.lines().any(|line| {
                    let fields: Vec<&str> = line.split_whitespace().collect();
                    // `nm` prints `address T name` (GNU) or `address T
                    // _name` (Mach-O); `U` marks an undefined reference,
                    // which is not an export.
                    fields.len() >= 3
                        && fields[1] == "T"
                        && (fields[2] == *sym || fields[2] == format!("_{sym}"))
                })
            });
            if all_present {
                return;
            }
        }
        panic!(
            "the cinch_text_* exports are not global text symbols in any runtime artifact ({candidates:?})"
        );
    }
}
