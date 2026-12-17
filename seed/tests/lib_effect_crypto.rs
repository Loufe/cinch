//! Randomized key generation and random-nonce GCM: generated keys sign, verify and agree,
//! ML-KEM keys encapsulate and decapsulate to the same shared key, hedged P-256 signatures verify
//! and differ, HPKE messages sealed to generated keys with fresh ephemeral keys open, independent generations
//! differ, and random-nonce messages open and reject tampering.
mod common;

/// Generate, use and cross-check keys and sealed messages in one native run.
#[test]
fn generated_keys_and_random_nonces_work_end_to_end() {
    let dir = common::project("effect_crypto", &[
        ("effect/crypto.cinch", include_str!("../../packages/stdlib/effect/crypto.cinch")),
        ("effect/random.cinch", include_str!("../../packages/stdlib/effect/random.cinch")),
        ("crypto/aes.cinch", include_str!("../../packages/stdlib/crypto/aes.cinch")),
        ("crypto/cipher.cinch", include_str!("../../packages/stdlib/crypto/cipher.cinch")),
        ("crypto/ed25519.cinch", include_str!("../../packages/stdlib/crypto/ed25519.cinch")),
        ("crypto/x25519.cinch", include_str!("../../packages/stdlib/crypto/x25519.cinch")),
        ("crypto/field25519.cinch", include_str!("../../packages/stdlib/crypto/field25519.cinch")),
        ("text/sha512.cinch", include_str!("../../packages/stdlib/text/sha512.cinch")),
        ("crypto/ml-kem.cinch", include_str!("../../packages/stdlib/crypto/ml-kem.cinch")),
        ("crypto/ml-dsa.cinch", include_str!("../../packages/stdlib/crypto/ml-dsa.cinch")),
        ("crypto/p256.cinch", include_str!("../../packages/stdlib/crypto/p256.cinch")),
        ("crypto/p384.cinch", include_str!("../../packages/stdlib/crypto/p384.cinch")),
        ("crypto/ecdsa.cinch", include_str!("../../packages/stdlib/crypto/ecdsa.cinch")),
        ("crypto/hmac.cinch", include_str!("../../packages/stdlib/crypto/hmac.cinch")),
        ("crypto/hpke.cinch", include_str!("../../packages/stdlib/crypto/hpke.cinch")),
        ("crypto/chacha20-poly1305.cinch", include_str!("../../packages/stdlib/crypto/chacha20-poly1305.cinch")),
        ("crypto/kdf.cinch", include_str!("../../packages/stdlib/crypto/kdf.cinch")),
        ("text/digest.cinch", include_str!("../../packages/stdlib/text/digest.cinch")),
        ("crypto/constant-time.cinch", include_str!("../../packages/stdlib/crypto/constant-time.cinch")),
        ("text/sha3.cinch", include_str!("../../packages/stdlib/text/sha3.cinch")),
        ("text/binary.cinch", include_str!("../../packages/stdlib/text/binary.cinch")),
        ("data/bytes/build.cinch", include_str!("../../packages/stdlib/data/bytes/build.cinch")),
        ("data/bytes/word.cinch", include_str!("../../packages/stdlib/data/bytes/word.cinch")),
        ("Main.cinch", main_src()),
    ]);
    assert_eq!(common::run(&dir, "Main.cinch"), 0);
    common::cleanup(&dir);
}

/// Every public and private declaration has canonical module-owned documentation.
#[test]
fn effect_crypto_declarations_have_canonical_documentation() {
    common::assert_documented("Effect.Crypto", include_str!("../../packages/stdlib/effect/crypto.cinch"));
}

fn main_src() -> &'static str {
    common::cinch_corpus::source("lib_effect_crypto", "main")
}
