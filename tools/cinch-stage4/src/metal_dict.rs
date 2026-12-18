//! Zero-Copy Apple Silicon Metal GPU Compute Driver for Tabled Typeclass / Dictionary Resolution.
//!
//! Dispatches `shaders/dict_resolve.metal` (`dict_resolve_tabled_batch`) over
//! `MTLStorageModeShared` Unified Memory buffers with a thread-private GPU
//! memoization table and per-thread active-stack cycle detection.
//! Falls back seamlessly to CPU NEON-SIMD + Rayon `ClassSlab::resolve_batch_parallel`
//! when no Metal GPU device is available or for small query batches below GPU launch crossover.

use crate::classes::{ClassSlab, DictGoalQuery, DictResolveOut, DictResolveResult, InstanceCtx, InstanceInfo};

const _: () = {
    assert!(std::mem::size_of::<InstanceInfo>() == 80);
    assert!(std::mem::size_of::<InstanceCtx>() == 56);
    assert!(std::mem::size_of::<DictGoalQuery>() == 40);
    assert!(std::mem::size_of::<DictResolveOut>() == 8);
};

/// The distinct 16-level workload crosses over near 1K on Apple Silicon.
/// Leave launch headroom. Repeated goals benefit more from CPU chunk caches.
pub const GPU_DICT_MIN_BATCH: usize = 2048;

#[cfg(target_os = "macos")]
fn prefer_metal(queries: &[DictGoalQuery]) -> bool {
    if queries.len() < GPU_DICT_MIN_BATCH { return false; }
    let mut sample = [0u64; 64];
    for (i, hash) in sample.iter_mut().enumerate() {
        *hash = crate::classes::hash_dict_goal(&queries[i * queries.len() / 64]).0;
    }
    sample.sort_unstable();
    sample.windows(2).filter(|pair| pair[0] != pair[1]).count() >= 31
}

#[cfg(target_os = "macos")]
pub(crate) mod macos_impl {
    use super::*;
    use crate::classes::{InstanceCtx, InstanceInfo};
    use libc::{dlopen, dlsym, RTLD_LAZY};
    use std::ffi::{c_void, CStr};
    use std::ptr::null_mut;
    use std::sync::OnceLock;

    static DICT_METALLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/dict_resolve.metallib"));
    static DICT_METAL_SRC: &str = include_str!("../shaders/dict_resolve.metal");

    type Id = *mut c_void;
    type Sel = *mut c_void;

    const MTL_RESOURCE_STORAGE_MODE_SHARED: u64 = 0;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: u64,
        height: u64,
        depth: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct DictGpuParams {
        num_queries: u32,
        num_classes: u32,
        num_ctxs: u32,
    }

    struct Api {
        objc_get_class: unsafe extern "C" fn(*const i8) -> Id,
        sel_register_name: unsafe extern "C" fn(*const i8) -> Sel,
        objc_msg_send: *const c_void,
        mtl_create_system_default_device: unsafe extern "C" fn() -> Id,
        dispatch_data_create: unsafe extern "C" fn(*const c_void, usize, Id, Id) -> Id,
        dispatch_release: unsafe extern "C" fn(Id),
    }
    unsafe impl Send for Api {}
    unsafe impl Sync for Api {}

    struct MetalDictEngine {
        api: Api,
        device: Id,
        queue: Id,
        pso_resolve: Id,
    }
    unsafe impl Send for MetalDictEngine {}
    unsafe impl Sync for MetalDictEngine {}

    static ENGINE: OnceLock<Result<MetalDictEngine, String>> = OnceLock::new();

    #[inline]
    unsafe fn sel(a: &Api, name: &[u8]) -> Sel {
        (a.sel_register_name)(name.as_ptr() as *const i8)
    }
    #[inline]
    unsafe fn msg0(a: &Api, o: Id, s: Sel) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(a.objc_msg_send);
        f(o, s)
    }
    #[inline]
    unsafe fn msg0_void(a: &Api, o: Id, s: Sel) {
        let f: unsafe extern "C" fn(Id, Sel) = std::mem::transmute(a.objc_msg_send);
        f(o, s)
    }
    #[inline]
    unsafe fn msg1_id(a: &Api, o: Id, s: Sel, x: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(a.objc_msg_send);
        f(o, s, x)
    }
    #[inline]
    unsafe fn msg1_id_void(a: &Api, o: Id, s: Sel, x: Id) {
        let f: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(a.objc_msg_send);
        f(o, s, x)
    }
    #[inline]
    unsafe fn msg2_id_err(a: &Api, o: Id, s: Sel, x: Id, err: *mut Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id, *mut Id) -> Id =
            std::mem::transmute(a.objc_msg_send);
        f(o, s, x, err)
    }
    #[inline]
    unsafe fn msg3_src(a: &Api, o: Id, s: Sel, src: Id, opts: Id, err: *mut Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id, Id, *mut Id) -> Id =
            std::mem::transmute(a.objc_msg_send);
        f(o, s, src, opts, err)
    }
    #[inline]
    unsafe fn new_shared_buf(a: &Api, dev: Id, bytes: usize) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, usize, u64) -> Id =
            std::mem::transmute(a.objc_msg_send);
        f(dev, sel(a, b"newBufferWithLength:options:\0"), bytes.max(64), MTL_RESOURCE_STORAGE_MODE_SHARED)
    }
    #[inline]
    unsafe fn buf_contents(a: &Api, buf: Id) -> *mut c_void {
        msg0(a, buf, sel(a, b"contents\0"))
    }
    #[inline]
    unsafe fn set_buf(a: &Api, enc: Id, buf: Id, off: usize, idx: usize) {
        let f: unsafe extern "C" fn(Id, Sel, Id, usize, usize) =
            std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBuffer:offset:atIndex:\0"), buf, off, idx);
    }
    #[inline]
    unsafe fn set_bytes(a: &Api, enc: Id, ptr: *const c_void, len: usize, idx: usize) {
        let f: unsafe extern "C" fn(Id, Sel, *const c_void, usize, usize) =
            std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBytes:length:atIndex:\0"), ptr, len, idx);
    }
    #[inline]
    unsafe fn dispatch_threads(a: &Api, enc: Id, grid: MTLSize, tg: MTLSize) {
        let f: unsafe extern "C" fn(Id, Sel, MTLSize, MTLSize) =
            std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"dispatchThreads:threadsPerThreadgroup:\0"), grid, tg);
    }
    #[inline]
    unsafe fn ns_string(a: &Api, s: &str) -> Id {
        let cls = (a.objc_get_class)(b"NSString\0".as_ptr() as *const i8);
        let cstr = std::ffi::CString::new(s).unwrap();
        let f: unsafe extern "C" fn(Id, Sel, *const i8) -> Id =
            std::mem::transmute(a.objc_msg_send);
        f(cls, sel(a, b"stringWithUTF8String:\0"), cstr.as_ptr())
    }
    #[inline]
    unsafe fn err_desc(a: &Api, err: Id) -> String {
        if err.is_null() {
            return "unknown Metal error".into();
        }
        let desc = msg0(a, err, sel(a, b"localizedDescription\0"));
        if desc.is_null() {
            return "unknown Metal error".into();
        }
        let f: unsafe extern "C" fn(Id, Sel) -> *const i8 = std::mem::transmute(a.objc_msg_send);
        let ptr = f(desc, sel(a, b"UTF8String\0"));
        if ptr.is_null() {
            "unknown Metal error".into()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }

    fn engine() -> Result<&'static MetalDictEngine, String> {
        ENGINE
            .get_or_init(|| unsafe {
                let libobjc = dlopen(b"/usr/lib/libobjc.A.dylib\0".as_ptr() as *const i8, RTLD_LAZY);
                let metal = dlopen(
                    b"/System/Library/Frameworks/Metal.framework/Metal\0".as_ptr() as *const i8,
                    RTLD_LAZY,
                );
                let _foundation = dlopen(
                    b"/System/Library/Frameworks/Foundation.framework/Foundation\0".as_ptr() as *const i8,
                    RTLD_LAZY,
                );
                if libobjc.is_null() || metal.is_null() {
                    return Err("Metal.framework unavailable".into());
                }
                let api = Api {
                    objc_get_class: std::mem::transmute(dlsym(libobjc, b"objc_getClass\0".as_ptr() as *const i8)),
                    sel_register_name: std::mem::transmute(dlsym(libobjc, b"sel_registerName\0".as_ptr() as *const i8)),
                    objc_msg_send: dlsym(libobjc, b"objc_msgSend\0".as_ptr() as *const i8),
                    mtl_create_system_default_device: std::mem::transmute(dlsym(
                        metal,
                        b"MTLCreateSystemDefaultDevice\0".as_ptr() as *const i8,
                    )),
                    dispatch_data_create: std::mem::transmute(dlsym(
                        libobjc,
                        b"dispatch_data_create\0".as_ptr() as *const i8,
                    )),
                    dispatch_release: std::mem::transmute(dlsym(
                        libobjc,
                        b"dispatch_release\0".as_ptr() as *const i8,
                    )),
                };
                let device = (api.mtl_create_system_default_device)();
                if device.is_null() {
                    return Err("no Metal GPU device available".into());
                }
                let queue = msg0(&api, device, sel(&api, b"newCommandQueue\0"));
                if queue.is_null() {
                    return Err("failed to create Metal command queue".into());
                }
                let mut err: Id = null_mut();
                let mut lib: Id = null_mut();
                if !DICT_METALLIB.is_empty() {
                    let dd = (api.dispatch_data_create)(
                        DICT_METALLIB.as_ptr() as *const c_void,
                        DICT_METALLIB.len(),
                        null_mut(),
                        null_mut(),
                    );
                    lib = msg2_id_err(&api, device, sel(&api, b"newLibraryWithData:error:\0"), dd, &mut err);
                    (api.dispatch_release)(dd);
                }
                if lib.is_null() {
                    err = null_mut();
                    let src_ns = ns_string(&api, DICT_METAL_SRC);
                    lib = msg3_src(
                        &api,
                        device,
                        sel(&api, b"newLibraryWithSource:options:error:\0"),
                        src_ns,
                        null_mut(),
                        &mut err,
                    );
                }
                if lib.is_null() {
                    return Err(format!("Metal dict library compile failed: {}", err_desc(&api, err)));
                }
                let fn_name = ns_string(&api, "dict_resolve_tabled_batch");
                let func = msg1_id(&api, lib, sel(&api, b"newFunctionWithName:\0"), fn_name);
                if func.is_null() {
                    return Err("missing dict_resolve_tabled_batch kernel".into());
                }
                err = null_mut();
                let pso_resolve = msg2_id_err(
                    &api,
                    device,
                    sel(&api, b"newComputePipelineStateWithFunction:error:\0"),
                    func,
                    &mut err,
                );
                if pso_resolve.is_null() {
                    return Err(format!("Metal dict PSO failed: {}", err_desc(&api, err)));
                }
                Ok(MetalDictEngine {
                    api,
                    device,
                    queue,
                    pso_resolve,
                })
            })
            .as_ref()
            .map_err(|e| e.clone())
    }

    pub fn resolve_batch_metal(
        cslab: &ClassSlab,
        queries: &[DictGoalQuery],
    ) -> Result<Vec<DictResolveResult>, String> {
        if queries.is_empty() {
            return Ok(Vec::new());
        }
        let eng = engine()?;
        let a = &eng.api;
        let params = DictGpuParams {
            num_queries: queries.len() as u32,
            num_classes: cslab.classes.len() as u32,
            num_ctxs: cslab.inst_ctxs.len() as u32,
        };

        unsafe {
            let b_offsets = new_shared_buf(a, eng.device, std::mem::size_of_val(cslab.class_inst_offsets.as_slice()));
            let b_insts = new_shared_buf(a, eng.device, std::mem::size_of_val(cslab.csr_instances.as_slice()));
            let b_ctxs = new_shared_buf(a, eng.device, std::mem::size_of_val(cslab.inst_ctxs.as_slice()));
            let b_queries = new_shared_buf(a, eng.device, std::mem::size_of_val(queries));
            let b_outs = new_shared_buf(a, eng.device, queries.len() * std::mem::size_of::<DictResolveOut>());

            struct Buffers<'a>(&'a Api, [Id; 5]);
            impl Drop for Buffers<'_> {
                fn drop(&mut self) {
                    for b in self.1 {
                        unsafe { msg0_void(self.0, b, sel(self.0, b"release\0")) }
                    }
                }
            }
            let buffers = Buffers(a, [b_offsets, b_insts, b_ctxs, b_queries, b_outs]);
            if buffers.1.iter().any(|b| b.is_null()) {
                return Err("Metal dictionary buffer allocation failed".into());
            }
            std::ptr::copy_nonoverlapping(
                cslab.class_inst_offsets.as_ptr(),
                buf_contents(a, b_offsets) as *mut u32,
                cslab.class_inst_offsets.len(),
            );
            if !cslab.csr_instances.is_empty() {
                std::ptr::copy_nonoverlapping(
                    cslab.csr_instances.as_ptr(),
                    buf_contents(a, b_insts) as *mut InstanceInfo,
                    cslab.csr_instances.len(),
                );
            }
            if !cslab.inst_ctxs.is_empty() {
                std::ptr::copy_nonoverlapping(
                    cslab.inst_ctxs.as_ptr(),
                    buf_contents(a, b_ctxs) as *mut InstanceCtx,
                    cslab.inst_ctxs.len(),
                );
            }
            std::ptr::copy_nonoverlapping(
                queries.as_ptr(),
                buf_contents(a, b_queries) as *mut DictGoalQuery,
                queries.len(),
            );

            let cb = msg0(a, eng.queue, sel(a, b"commandBuffer\0"));
            let enc = msg0(a, cb, sel(a, b"computeCommandEncoder\0"));
            msg1_id_void(a, enc, sel(a, b"setComputePipelineState:\0"), eng.pso_resolve);
            set_bytes(a, enc, &params as *const DictGpuParams as *const c_void, std::mem::size_of::<DictGpuParams>(), 0);
            set_buf(a, enc, b_offsets, 0, 1);
            set_buf(a, enc, b_insts, 0, 2);
            set_buf(a, enc, b_ctxs, 0, 3);
            set_buf(a, enc, b_queries, 0, 4);
            set_buf(a, enc, b_outs, 0, 5);

            let tg_w = (queries.len() as u64).min(256).max(1);
            dispatch_threads(
                a,
                enc,
                MTLSize { width: queries.len() as u64, height: 1, depth: 1 },
                MTLSize { width: tg_w, height: 1, depth: 1 },
            );
            msg0_void(a, enc, sel(a, b"endEncoding\0"));
            msg0_void(a, cb, sel(a, b"commit\0"));
            msg0_void(a, cb, sel(a, b"waitUntilCompleted\0"));

            let status: unsafe extern "C" fn(Id, Sel) -> usize = std::mem::transmute(a.objc_msg_send);
            if status(cb, sel(a, b"status\0")) != 4 {
                return Err(format!("Metal dictionary command failed: {}", err_desc(a, msg0(a, cb, sel(a, b"error\0")))));
            }
            let out_slice = std::slice::from_raw_parts(
                buf_contents(a, b_outs) as *const DictResolveOut,
                queries.len(),
            );
            let mut retry = None;
            let res = out_slice.iter().zip(queries).map(|(&o, &query)| {
                match DictResolveResult::from_out(o) {
                    DictResolveResult::DepthExceeded => cslab.resolve_goal_tabled(query, retry.get_or_insert_with(|| crate::classes::SoaDictTable::with_capacity(32))),
                    result => result,
                }
            }).collect();
            Ok(res)
        }
    }
}

/// Resolve a batch of typeclass constraints on Metal GPU when available and profitable,
/// falling back seamlessly to multi-core CPU NEON-SIMD + SoA SwissTable resolution.
pub fn resolve_batch_gpu_or_cpu(
    cslab: &ClassSlab,
    queries: &[DictGoalQuery],
) -> (Vec<DictResolveResult>, &'static str) {
    #[cfg(target_os = "macos")]
    {
        if prefer_metal(queries) {
            if let Ok(res) = macos_impl::resolve_batch_metal(cslab, queries) {
                return (res, "metal-gpu");
            }
        }
    }
    (cslab.resolve_batch_parallel(queries), "cpu-simd-rayon")
}
