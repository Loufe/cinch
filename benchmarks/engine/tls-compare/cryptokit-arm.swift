// The Apple CryptoKit arm of benchmarks/engine/tls-aead-bench.cinch.
//
// Same workload and framing as the other arms; CryptoKit seals into a new
// SealedBox and opens into new Data, so this arm allocates per record.
//
// Output, one line per run: lib=cryptokit suite=<name> ns=<elapsed> checksum=<n>
import CryptoKit
import Foundation

let plainLen = 16384
let innerLen = plainLen + 1
let records: UInt64 = 2000
let keyBytes: [UInt8] = [17, 34, 51, 68, 85, 102, 119, 136, 153, 170, 187, 204, 221, 238, 255, 1, 2, 3, 4, 5, 6, 7,
                         8, 9, 10, 11, 12, 13, 14, 15, 16, 18]
let iv: [UInt8] = [161, 162, 163, 164, 165, 166, 167, 168, 169, 170, 171, 172]
let header = Data([23, 3, 3, UInt8((innerLen + 16) >> 8), UInt8((innerLen + 16) & 255)])

func nonceBytes(_ seq: UInt64) -> [UInt8] {
    var n = iv
    for i in 0..<8 { n[4 + i] ^= UInt8((seq >> UInt64(8 * (7 - i))) & 255) }
    return n
}

var inner = Data(count: innerLen)
for i in 0..<plainLen { inner[i] = UInt8((plainLen - i) & 255) }
inner[plainLen] = 23

func firstWord(_ d: Data) -> UInt64 {
    d.prefix(8).withUnsafeBytes { $0.loadUnaligned(as: UInt64.self) }
}

func bench(_ name: String, _ cycle: (UInt64) -> UInt64) {
    _ = cycle(1_000_000)
    _ = cycle(2_000_000)
    for _ in 0..<7 {
        let t0 = DispatchTime.now().uptimeNanoseconds
        let checksum = cycle(100)
        let ns = DispatchTime.now().uptimeNanoseconds - t0
        print("lib=cryptokit suite=\(name) ns=\(ns) checksum=\(checksum)")
    }
}

for (name, keyLen) in [("aes128gcm", 16), ("aes256gcm", 32)] {
    let key = SymmetricKey(data: Data(keyBytes[0..<keyLen]))
    bench(name) { first in
        var checksum: UInt64 = 0
        for seq in first..<(first + records) {
            let nonce = try! AES.GCM.Nonce(data: nonceBytes(seq))
            let box = try! AES.GCM.seal(inner, using: key, nonce: nonce, authenticating: header)
            let opened = try! AES.GCM.open(box, using: key, authenticating: header)
            checksum &+= firstWord(opened)
        }
        return checksum
    }
}

let chachaKey = SymmetricKey(data: Data(keyBytes))
bench("chacha20poly1305") { first in
    var checksum: UInt64 = 0
    for seq in first..<(first + records) {
        let nonce = try! ChaChaPoly.Nonce(data: nonceBytes(seq))
        let box = try! ChaChaPoly.seal(inner, using: chachaKey, nonce: nonce, authenticating: header)
        let opened = try! ChaChaPoly.open(box, using: chachaKey, authenticating: header)
        checksum &+= firstWord(opened)
    }
    return checksum
}
