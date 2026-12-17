// The node:crypto (OpenSSL) arm of benchmarks/engine/tls-aead-bench.cinch.
//
// Same workload and framing as the other arms; node:crypto has no in-place
// AEAD, so this arm allocates a cipher object and output buffers per record.
//
// Output, one line per run: lib=node suite=<name> ns=<elapsed> checksum=<n>
import { createCipheriv, createDecipheriv } from 'node:crypto'

const PLAIN = 16384
const INNER = PLAIN + 1
const RECORDS = 2000
const KEY = Buffer.from([17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255, 1, 2, 3, 4, 5, 6, 7, 8,
  9, 10, 11, 12, 13, 14, 15, 16, 18])
const IV = Buffer.from([161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172])
const HEADER = Buffer.from([23, 3, 3, (INNER + 16) >> 8, (INNER + 16) & 255])

function nonce(seq) {
  const n = Buffer.from(IV)
  const s = Buffer.alloc(8)
  s.writeBigUInt64BE(BigInt(seq))
  for (let i = 0; i < 8; i++) n[4 + i] ^= s[i]
  return n
}

const suites = [
  ['aes128gcm', 'aes-128-gcm', 16],
  ['aes256gcm', 'aes-256-gcm', 32],
  ['chacha20poly1305', 'chacha20-poly1305', 32],
]

for (const [name, algorithm, keyLen] of suites) {
  const key = KEY.subarray(0, keyLen)
  const inner = Buffer.alloc(INNER)
  for (let i = 0; i < PLAIN; i++) inner[i] = (PLAIN - i) & 255
  inner[PLAIN] = 23
  const cycle = (first) => {
    let checksum = 0n
    for (let seq = first; seq < first + RECORDS; seq++) {
      const n = nonce(seq)
      const enc = createCipheriv(algorithm, key, n, { authTagLength: 16 })
      enc.setAAD(HEADER)
      const sealed = Buffer.concat([enc.update(inner), enc.final()])
      const tag = enc.getAuthTag()
      const dec = createDecipheriv(algorithm, key, n, { authTagLength: 16 })
      dec.setAAD(HEADER)
      dec.setAuthTag(tag)
      const opened = Buffer.concat([dec.update(sealed), dec.final()])
      checksum = (checksum + opened.readBigUInt64LE(0)) & 0xffffffffffffffffn
    }
    return checksum
  }
  cycle(1000000)
  cycle(2000000)
  for (let run = 0; run < 7; run++) {
    const t0 = process.hrtime.bigint()
    const checksum = cycle(100)
    const ns = process.hrtime.bigint() - t0
    console.log(`lib=node suite=${name} ns=${ns} checksum=${checksum}`)
  }
}
