//! The aws-lc-rs and ring arms of `benchmarks/engine/tls-aead-bench.cinch`.
//!
//! Same workload, same framing: one run is 2,000 TLS 1.3 records of 16,384
//! plaintext bytes plus the inner content-type byte, each sealed in place and
//! opened in place under its own nonce (`iv XOR seq`) with the 5-byte record
//! header as AAD. Two untimed runs, then seven timed ones.
//!
//! Output, one line per run: `lib=<name> suite=<name> ns=<elapsed> checksum=<u64>`.
//!
//! usage: tls-compare [aws-lc-rs|ring]...   (default: both)

use std::time::Instant;

const PLAIN: usize = 16384;
const INNER: usize = PLAIN + 1;
const TAG: usize = 16;
const HEADER: usize = 5;
const RECORDS: u64 = 2000;
const KEY: [u8; 32] = [
    17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10,
    11, 12, 13, 14, 15, 16, 18,
];
const IV: [u8; 12] = [161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172];

fn nonce_bytes(seq: u64) -> [u8; 12] {
    let mut n = IV;
    for (b, s) in n[4..].iter_mut().zip(seq.to_be_bytes()) {
        *b ^= s;
    }
    n
}

macro_rules! arm {
    ($fn_name:ident, $lib:literal, $aead:path) => {
        fn $fn_name() {
            use $aead as aead;
            let suites: [(&str, &'static aead::Algorithm, usize); 3] = [
                ("aes128gcm", &aead::AES_128_GCM, 16),
                ("aes256gcm", &aead::AES_256_GCM, 32),
                ("chacha20poly1305", &aead::CHACHA20_POLY1305, 32),
            ];
            for (name, alg, key_len) in suites {
                let key = aead::LessSafeKey::new(aead::UnboundKey::new(alg, &KEY[..key_len]).unwrap());
                let mut buf = vec![0u8; HEADER + INNER + TAG];
                let wire_len = (INNER + TAG) as u16;
                buf[..HEADER].copy_from_slice(&[23, 3, 3, (wire_len >> 8) as u8, wire_len as u8]);
                for (i, b) in buf[HEADER..HEADER + PLAIN].iter_mut().enumerate() {
                    *b = (PLAIN - i) as u8;
                }
                let mut cycle = |first_seq: u64| -> u64 {
                    let mut checksum = 0u64;
                    for seq in first_seq..first_seq + RECORDS {
                        let (header, body) = buf.split_at_mut(HEADER);
                        let header: [u8; HEADER] = (&*header).try_into().unwrap();
                        body[PLAIN] = 23;
                        let (inner, tag_out) = body.split_at_mut(INNER);
                        let tag = key
                            .seal_in_place_separate_tag(
                                aead::Nonce::assume_unique_for_key(nonce_bytes(seq)),
                                aead::Aad::from(header),
                                inner,
                            )
                            .unwrap();
                        tag_out.copy_from_slice(tag.as_ref());
                        let plain = key
                            .open_in_place(
                                aead::Nonce::assume_unique_for_key(nonce_bytes(seq)),
                                aead::Aad::from(header),
                                body,
                            )
                            .unwrap();
                        checksum = checksum.wrapping_add(u64::from_le_bytes(plain[..8].try_into().unwrap()));
                    }
                    checksum
                };
                std::hint::black_box(cycle(1_000_000));
                std::hint::black_box(cycle(2_000_000));
                for _ in 0..7 {
                    let t0 = Instant::now();
                    let checksum = cycle(100);
                    let ns = t0.elapsed().as_nanos();
                    println!("lib={} suite={name} ns={ns} checksum={checksum}", $lib);
                }
            }
        }
    };
}

arm!(run_aws_lc_rs, "aws-lc-rs", aws_lc_rs::aead);
arm!(run_ring, "ring", ring::aead);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let want = |lib: &str| args.is_empty() || args.iter().any(|a| a == lib);
    if want("aws-lc-rs") {
        run_aws_lc_rs();
    }
    if want("ring") {
        run_ring();
    }
}
