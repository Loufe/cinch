//! CommonCrypto SHA-256 for bootstrap receipts and Stage 4 Mach-O pages.
//! libSystem supplies these symbols on macOS, including on Intel hosts.

// CC_SHA256_CTX in CommonCrypto/CommonDigest.h contains only CC_LONGs.
#[repr(C)]
#[derive(Clone)]
pub struct Sha256 {
    count: [u32; 2],
    hash: [u32; 8],
    wbuf: [u32; 16],
}

unsafe extern "C" {
    fn CC_SHA256_Init(ctx: *mut Sha256) -> i32;
    fn CC_SHA256_Update(ctx: *mut Sha256, data: *const u8, len: u32) -> i32;
    fn CC_SHA256_Final(out: *mut u8, ctx: *mut Sha256) -> i32;
    fn CC_SHA256(data: *const u8, len: u32, out: *mut u8) -> *mut u8;
}

impl Sha256 {
    pub fn new() -> Self {
        let mut ctx = Self {
            count: [0; 2],
            hash: [0; 8],
            wbuf: [0; 16],
        };
        // SAFETY: ctx has the layout above and is exclusively borrowed.
        assert_eq!(unsafe { CC_SHA256_Init(&mut ctx) }, 1);
        ctx
    }

    pub fn update(&mut self, data: &[u8]) {
        for chunk in data.chunks(u32::MAX as usize) {
            // SAFETY: the slice stays live and its length fits CC_LONG.
            assert_eq!(
                unsafe { CC_SHA256_Update(self, chunk.as_ptr(), chunk.len() as u32) },
                1
            );
        }
    }

    pub fn finalize(mut self) -> [u8; 32] {
        let mut out = [0; 32];
        // SAFETY: consumes an initialized context and writes exactly 32 bytes.
        assert_eq!(unsafe { CC_SHA256_Final(out.as_mut_ptr(), &mut self) }, 1);
        out
    }
}

pub fn digest_bytes(data: &[u8]) -> [u8; 32] {
    if let Ok(len) = u32::try_from(data.len()) {
        let mut out = [0; 32];
        // SAFETY: input and output are disjoint and valid for the call.
        let result = unsafe { CC_SHA256(data.as_ptr(), len, out.as_mut_ptr()) };
        assert!(!result.is_null());
        out
    } else {
        let mut ctx = Sha256::new();
        ctx.update(data);
        ctx.finalize()
    }
}
