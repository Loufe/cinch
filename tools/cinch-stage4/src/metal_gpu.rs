//! Zero-copy Apple Silicon Metal GPU compute driver for Stage 4 frontend slabs.
//!
//! Exploits Apple Silicon's Unified Memory architecture:
//! - Precompiled `.metallib` loaded via `newLibraryWithData:error:`
//! - Persistent `MTLBinaryArchive` caching compiled AGX machine code across runs
//! - Zero-copy `newBufferWithBytesNoCopy:` on 16 KiB page-aligned `MmapSlab`
//! - Zero-copy `SharedBuf<T>` owning `MTLStorageModeShared` buffers directly (no CPU↔GPU copy!)
//! - Single `MTLCommandBuffer` + single `MTLComputeCommandEncoder` chained via `memoryBarrierWithScope:`

#[cfg(target_os = "macos")]
use crate::cpu_lex::scan_slice_cpu;
#[cfg(target_os = "macos")]
use crate::slab::{
    DeclEntry, ModuleSpan, SliceDesc, SourceSlab, CPU_OUTLIER_THRESHOLD, SLICE_FLAG_CPU_OUTLIER,
};
#[cfg(target_os = "macos")]
use std::ffi::{c_void, CStr};
#[cfg(target_os = "macos")]
use std::marker::PhantomData;
#[cfg(target_os = "macos")]
use std::ops::Deref;
#[cfg(target_os = "macos")]
use std::path::PathBuf;
#[cfg(target_os = "macos")]
use std::ptr::null_mut;
#[cfg(target_os = "macos")]
use std::sync::OnceLock;
#[cfg(target_os = "macos")]
use std::time::Instant;

#[cfg(target_os = "macos")]
static METALLIB_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/stage4_frontend.metallib"));

#[cfg(target_os = "macos")]
static METAL_SOURCE: &str = include_str!(concat!(env!("OUT_DIR"), "/stage4_frontend.metal"));

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use libc::{dlopen, dlsym, RTLD_LAZY};

    pub(crate) type Id = *mut c_void;
    type Sel = *mut c_void;

    const MTL_RESOURCE_STORAGE_MODE_SHARED: u64 = 0;
    const MTL_BARRIER_SCOPE_BUFFERS: u64 = 1;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct MTLSize {
        width: u64,
        height: u64,
        depth: u64,
    }

    struct ObjcApi {
        objc_get_class: unsafe extern "C" fn(*const i8) -> Id,
        sel_register_name: unsafe extern "C" fn(*const i8) -> Sel,
        objc_msg_send: *const c_void,
        mtl_create_system_default_device: unsafe extern "C" fn() -> Id,
        dispatch_data_create: unsafe extern "C" fn(*const c_void, usize, Id, Id) -> Id,
        dispatch_release: unsafe extern "C" fn(Id),
    }

    unsafe impl Send for ObjcApi {}
    unsafe impl Sync for ObjcApi {}

    static OBJC: OnceLock<Result<ObjcApi, String>> = OnceLock::new();

    fn api() -> Result<&'static ObjcApi, String> {
        OBJC.get_or_init(|| unsafe {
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
                return Err("failed to dlopen libobjc or Metal.framework".into());
            }
            Ok(ObjcApi {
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
            })
        })
        .as_ref()
        .map_err(|e| e.clone())
    }

    #[inline]
    unsafe fn sel(a: &ObjcApi, name: &[u8]) -> Sel {
        (a.sel_register_name)(name.as_ptr() as *const i8)
    }

    #[inline]
    unsafe fn msg0(a: &ObjcApi, obj: Id, s: Sel) -> Id {
        let f: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(a.objc_msg_send);
        f(obj, s)
    }

    #[inline]
    unsafe fn msg0_void(a: &ObjcApi, obj: Id, s: Sel) {
        let f: unsafe extern "C" fn(Id, Sel) = std::mem::transmute(a.objc_msg_send);
        f(obj, s)
    }

    #[inline]
    unsafe fn msg1_id(a: &ObjcApi, obj: Id, s: Sel, arg1: Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id) -> Id = std::mem::transmute(a.objc_msg_send);
        f(obj, s, arg1)
    }

    #[inline]
    unsafe fn msg1_u64_void(a: &ObjcApi, obj: Id, s: Sel, arg1: u64) {
        let f: unsafe extern "C" fn(Id, Sel, u64) = std::mem::transmute(a.objc_msg_send);
        f(obj, s, arg1)
    }

    #[inline]
    unsafe fn msg1_id_void(a: &ObjcApi, obj: Id, s: Sel, arg1: Id) {
        let f: unsafe extern "C" fn(Id, Sel, Id) = std::mem::transmute(a.objc_msg_send);
        f(obj, s, arg1)
    }

    #[inline]
    unsafe fn msg2_id_err(a: &ObjcApi, obj: Id, s: Sel, arg1: Id, err: *mut Id) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, Id, *mut Id) -> Id = std::mem::transmute(a.objc_msg_send);
        f(obj, s, arg1, err)
    }

    #[inline]
    unsafe fn msg2_id_err_bool(a: &ObjcApi, obj: Id, s: Sel, arg1: Id, err: *mut Id) -> bool {
        let f: unsafe extern "C" fn(Id, Sel, Id, *mut Id) -> bool = std::mem::transmute(a.objc_msg_send);
        f(obj, s, arg1, err)
    }

    #[inline]
    unsafe fn msg_new_buf_len(a: &ObjcApi, dev: Id, len: u64) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, u64, u64) -> Id = std::mem::transmute(a.objc_msg_send);
        f(dev, sel(a, b"newBufferWithLength:options:\0"), len.max(64), MTL_RESOURCE_STORAGE_MODE_SHARED)
    }

    #[inline]
    unsafe fn msg_new_buf_bytes(a: &ObjcApi, dev: Id, ptr: *const c_void, len: u64) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, *const c_void, u64, u64) -> Id = std::mem::transmute(a.objc_msg_send);
        f(dev, sel(a, b"newBufferWithBytes:length:options:\0"), ptr, len.max(16), MTL_RESOURCE_STORAGE_MODE_SHARED)
    }

    #[inline]
    unsafe fn msg_new_buf_nocopy(a: &ObjcApi, dev: Id, ptr: *mut c_void, len: u64) -> Id {
        let f: unsafe extern "C" fn(Id, Sel, *mut c_void, u64, u64, Id) -> Id = std::mem::transmute(a.objc_msg_send);
        f(
            dev,
            sel(a, b"newBufferWithBytesNoCopy:length:options:deallocator:\0"),
            ptr,
            len,
            MTL_RESOURCE_STORAGE_MODE_SHARED,
            null_mut(),
        )
    }

    #[inline]
    unsafe fn msg_set_buffer(a: &ObjcApi, enc: Id, buf: Id, offset: u64, index: u64) {
        let f: unsafe extern "C" fn(Id, Sel, Id, u64, u64) = std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBuffer:offset:atIndex:\0"), buf, offset, index)
    }

    #[inline]
    unsafe fn msg_set_bytes(a: &ObjcApi, enc: Id, ptr: *const c_void, len: u64, index: u64) {
        let f: unsafe extern "C" fn(Id, Sel, *const c_void, u64, u64) = std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBytes:length:atIndex:\0"), ptr, len, index)
    }

    #[inline]
    unsafe fn msg_dispatch_threads(a: &ObjcApi, enc: Id, grid: MTLSize, tg: MTLSize) {
        let f: unsafe extern "C" fn(Id, Sel, MTLSize, MTLSize) = std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"dispatchThreads:threadsPerThreadgroup:\0"), grid, tg)
    }

    #[inline]
    unsafe fn msg_dispatch_threadgroups(a: &ObjcApi, enc: Id, groups: MTLSize, tg: MTLSize) {
        let f: unsafe extern "C" fn(Id, Sel, MTLSize, MTLSize) = std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"dispatchThreadgroups:threadsPerThreadgroup:\0"), groups, tg)
    }

    unsafe fn ns_string(a: &ObjcApi, s: &[u8]) -> Id {
        let cls = (a.objc_get_class)(b"NSString\0".as_ptr() as *const i8);
        let f: unsafe extern "C" fn(Id, Sel, *const i8) -> Id = std::mem::transmute(a.objc_msg_send);
        f(cls, sel(a, b"stringWithUTF8String:\0"), s.as_ptr() as *const i8)
    }

    unsafe fn ns_file_url(a: &ObjcApi, path: &PathBuf) -> Id {
        let mut bytes = path.to_string_lossy().as_bytes().to_vec();
        bytes.push(0);
        let ns_path = ns_string(a, &bytes);
        let cls = (a.objc_get_class)(b"NSURL\0".as_ptr() as *const i8);
        msg1_id(a, cls, sel(a, b"fileURLWithPath:\0"), ns_path)
    }

    unsafe fn ns_array1(a: &ObjcApi, obj: Id) -> Id {
        let cls = (a.objc_get_class)(b"NSArray\0".as_ptr() as *const i8);
        msg1_id(a, cls, sel(a, b"arrayWithObject:\0"), obj)
    }

    unsafe fn release(a: &ObjcApi, obj: Id) {
        if !obj.is_null() {
            msg0_void(a, obj, sel(a, b"release\0"));
        }
    }

    unsafe fn ns_error_string(a: &ObjcApi, err: Id) -> String {
        if err.is_null() {
            return "unknown Metal error".into();
        }
        let desc = msg0(a, err, sel(a, b"localizedDescription\0"));
        if desc.is_null() {
            return "Metal error".into();
        }
        let f: unsafe extern "C" fn(Id, Sel) -> *const i8 = std::mem::transmute(a.objc_msg_send);
        let cstr = f(desc, sel(a, b"UTF8String\0"));
        if cstr.is_null() {
            "Metal error".into()
        } else {
            CStr::from_ptr(cstr).to_string_lossy().into_owned()
        }
    }

    /// Zero-copy typed slice backed directly by an `MTLBuffer` in `MTLStorageModeShared`.
    /// CPU threads read GPU results directly from unified memory with ZERO memcpy!
    pub struct SharedBuf<T: Copy> {
        mtl_buf: Id,
        ptr: *const T,
        len: usize,
        _marker: PhantomData<T>,
    }

    unsafe impl<T: Copy + Send> Send for SharedBuf<T> {}
    unsafe impl<T: Copy + Sync> Sync for SharedBuf<T> {}

    impl<T: Copy> SharedBuf<T> {
        unsafe fn from_mtl(a: &ObjcApi, mtl_buf: Id, len: usize) -> Self {
            let ptr = msg0(a, mtl_buf, sel(a, b"contents\0")) as *const T;
            Self {
                mtl_buf,
                ptr,
                len,
                _marker: PhantomData,
            }
        }
    }

    impl<T: Copy> Deref for SharedBuf<T> {
        type Target = [T];
        #[inline]
        fn deref(&self) -> &[T] {
            if self.len == 0 {
                &[]
            } else {
                unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
            }
        }
    }

    impl<T: Copy> Drop for SharedBuf<T> {
        fn drop(&mut self) {
            if !self.mtl_buf.is_null() {
                if let Ok(a) = api() {
                    unsafe { release(a, self.mtl_buf) };
                }
            }
        }
    }

    pub struct GpuLexOutput {
        pub token_count: usize,
        pub decl_count: usize,
        pub kind: SharedBuf<u8>,
        pub flags: SharedBuf<u8>,
        pub col: SharedBuf<u16>,
        pub len: SharedBuf<u16>,
        pub off: SharedBuf<u32>,
        pub hash: SharedBuf<u64>,
        pub decls: SharedBuf<DeclEntry>,
        pub slice_offsets: SharedBuf<u32>,
        pub slice_counts: SharedBuf<u32>,
        pub gpu_encode_ms: f64,
        pub gpu_exec_ms: f64,
        pub buffer_setup_ms: f64,
    }

    fn metallib_fingerprint() -> u64 {
        let mut h: u64 = 14695981039346656037;
        let bytes = if METALLIB_BYTES.is_empty() {
            METAL_SOURCE.as_bytes()
        } else {
            METALLIB_BYTES
        };
        for &b in bytes {
            h = (h ^ (b as u64)).wrapping_mul(1099511628211);
        }
        h
    }

    fn binary_archive_path(device_name: &str) -> Option<PathBuf> {
        let home = std::env::var_os("HOME")?;
        let mut dir = PathBuf::from(home);
        dir.push(".cache/cinch-bootstrap/stage4");
        let _ = std::fs::create_dir_all(&dir);
        let safe_dev: String = device_name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect();
        dir.push(format!("metal-{safe_dev}-{:016x}.binarchive", metallib_fingerprint()));
        Some(dir)
    }

    pub struct MetalFrontendEngine {
        device: Id,
        queue: Id,
        _library: Id,
        pso_lex_count: Id,
        pso_prefix_blocks: Id,
        pso_prefix_spine: Id,
        pso_prefix_add: Id,
        pso_slice_depths: Id,
        pso_lex_emit: Id,
        pso_decl_starts: Id,
        pso_decl_finalize: Id,
        pub init_ms: f64,
        pub archive_hit: bool,
        pub device_name: String,
    }

    unsafe impl Send for MetalFrontendEngine {}
    unsafe impl Sync for MetalFrontendEngine {}

    impl MetalFrontendEngine {
        pub fn new() -> Result<Self, String> {
            let t0 = Instant::now();
            let a = api()?;
            unsafe {
                let device = (a.mtl_create_system_default_device)();
                if device.is_null() {
                    return Err("no Metal GPU device available".into());
                }
                let name_ns = msg0(a, device, sel(a, b"name\0"));
                let utf8: unsafe extern "C" fn(Id, Sel) -> *const i8 = std::mem::transmute(a.objc_msg_send);
                let cname = utf8(name_ns, sel(a, b"UTF8String\0"));
                let device_name = if cname.is_null() {
                    "Apple GPU".into()
                } else {
                    CStr::from_ptr(cname).to_string_lossy().into_owned()
                };

                let queue = msg0(a, device, sel(a, b"newCommandQueue\0"));
                if queue.is_null() {
                    return Err("newCommandQueue failed".into());
                }

                // Load precompiled `.metallib` via `newLibraryWithData:error:`, or compile
                // embedded MSL source via built-in `Metal.framework` compiler if `.metallib` is empty.
                let mut err: Id = null_mut();
                let library = if !METALLIB_BYTES.is_empty() {
                    let ddata = (a.dispatch_data_create)(
                        METALLIB_BYTES.as_ptr() as *const c_void,
                        METALLIB_BYTES.len(),
                        null_mut(),
                        null_mut(),
                    );
                    let lib = msg2_id_err(a, device, sel(a, b"newLibraryWithData:error:\0"), ddata, &mut err);
                    (a.dispatch_release)(ddata);
                    lib
                } else {
                    let mut src_c = METAL_SOURCE.as_bytes().to_vec();
                    src_c.push(0);
                    let ns_src = ns_string(a, &src_c);
                    let f_new_lib: unsafe extern "C" fn(Id, Sel, Id, Id, *mut Id) -> Id =
                        std::mem::transmute(a.objc_msg_send);
                    f_new_lib(
                        device,
                        sel(a, b"newLibraryWithSource:options:error:\0"),
                        ns_src,
                        null_mut(),
                        &mut err,
                    )
                };
                if library.is_null() {
                    return Err(format!("Metal library init failed: {}", ns_error_string(a, err)));
                }

                // Try loading cached compiled AGX binaries via `MTLBinaryArchive`!
                let arch_path = binary_archive_path(&device_name);
                let arch_cls = (a.objc_get_class)(b"MTLBinaryArchiveDescriptor\0".as_ptr() as *const i8);
                let arch_desc = msg0(a, msg0(a, arch_cls, sel(a, b"alloc\0")), sel(a, b"init\0"));
                let mut archive_hit = false;
                if let Some(ref p) = arch_path {
                    if p.exists() {
                        let url = ns_file_url(a, p);
                        msg1_id_void(a, arch_desc, sel(a, b"setUrl:\0"), url);
                        archive_hit = true;
                    }
                }
                let mut aerr: Id = null_mut();
                let archive = msg2_id_err(
                    a,
                    device,
                    sel(a, b"newBinaryArchiveWithDescriptor:error:\0"),
                    arch_desc,
                    &mut aerr,
                );
                release(a, arch_desc);
                let archive_arr = if !archive.is_null() {
                    ns_array1(a, archive)
                } else {
                    archive_hit = false;
                    null_mut()
                };

                let pso_desc_cls = (a.objc_get_class)(b"MTLComputePipelineDescriptor\0".as_ptr() as *const i8);
                let make_pso = |fn_name: &[u8]| -> Result<Id, String> {
                    let ns = ns_string(a, fn_name);
                    let func = msg1_id(a, library, sel(a, b"newFunctionWithName:\0"), ns);
                    if func.is_null() {
                        return Err(format!("missing Metal function {:?}", std::str::from_utf8(fn_name)));
                    }
                    let desc = msg0(a, msg0(a, pso_desc_cls, sel(a, b"alloc\0")), sel(a, b"init\0"));
                    msg1_id_void(a, desc, sel(a, b"setComputeFunction:\0"), func);
                    if !archive_arr.is_null() {
                        msg1_id_void(a, desc, sel(a, b"setBinaryArchives:\0"), archive_arr);
                    }
                    if !archive.is_null() && !archive_hit {
                        let mut add_err: Id = null_mut();
                        let _ = msg2_id_err_bool(
                            a,
                            archive,
                            sel(a, b"addComputePipelineFunctionsWithDescriptor:error:\0"),
                            desc,
                            &mut add_err,
                        );
                    }
                    let mut perr: Id = null_mut();
                    let f_new_pso: unsafe extern "C" fn(Id, Sel, Id, u64, *mut Id, *mut Id) -> Id =
                        std::mem::transmute(a.objc_msg_send);
                    let pso = f_new_pso(
                        device,
                        sel(a, b"newComputePipelineStateWithDescriptor:options:reflection:error:\0"),
                        desc,
                        0,
                        null_mut(),
                        &mut perr,
                    );
                    release(a, desc);
                    release(a, func);
                    if pso.is_null() {
                        return Err(format!("PSO build failed: {}", ns_error_string(a, perr)));
                    }
                    Ok(pso)
                };

                let pso_lex_count = make_pso(b"lex_count_slices\0")?;
                let pso_prefix_blocks = make_pso(b"prefix_sum_blocks\0")?;
                let pso_prefix_spine = make_pso(b"prefix_sum_spine\0")?;
                let pso_prefix_add = make_pso(b"prefix_sum_add\0")?;
                let pso_slice_depths = make_pso(b"compute_slice_depths\0")?;
                let pso_lex_emit = make_pso(b"lex_emit_and_count_decls\0")?;
                let pso_decl_starts = make_pso(b"decl_emit_starts\0")?;
                let pso_decl_finalize = make_pso(b"decl_finalize_and_hash\0")?;

                // Persist binary archive for instant cold startup on subsequent runs!
                if !archive.is_null() && !archive_hit {
                    if let Some(ref p) = arch_path {
                        let url = ns_file_url(a, p);
                        let mut serr: Id = null_mut();
                        let _ = msg2_id_err_bool(
                            a,
                            archive,
                            sel(a, b"serializeToURL:error:\0"),
                            url,
                            &mut serr,
                        );
                    }
                }
                release(a, archive);

                Ok(Self {
                    device,
                    queue,
                    _library: library,
                    pso_lex_count,
                    pso_prefix_blocks,
                    pso_prefix_spine,
                    pso_prefix_add,
                    pso_slice_depths,
                    pso_lex_emit,
                    pso_decl_starts,
                    pso_decl_finalize,
                    init_ms: t0.elapsed().as_secs_f64() * 1000.0,
                    archive_hit,
                    device_name,
                })
            }
        }

        /// Execute the ENTIRE batch frontend (lex count -> prefix sum -> slice depths ->
        /// lex emit + decl count -> prefix sum -> decl emit -> 82k-thread parallel decl hash)
        /// in ONE `MTLCommandBuffer` + ONE `MTLComputeCommandEncoder` with ZERO output memcpy!
        pub fn lex_and_split_batch(&self, slab: &SourceSlab) -> Result<GpuLexOutput, String> {
            let a = api()?;
            let t_buf = Instant::now();
            let num_slices = slab.slices.len() as u32;
            let num_mods = slab.modules.len() as u32;
            let slice_blocks = ((num_slices as usize + 255) / 256).max(1) as u32;

            let max_tokens = (slab.used_bytes / 2 + 4096).max(1024);
            let max_decls = (slab.used_bytes / 64 + 16384).max(16384);

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            struct OutlierSliceInfo {
                tok_offset: u32,
                tok_count: u32,
                net_delta: i32,
                pad: u32,
            }

            #[repr(C)]
            #[derive(Clone, Copy, Default)]
            struct OutlierToken {
                hash: u64,
                off: u32,
                col: u16,
                len: u16,
                kind: u8,
                flags: u8,
                pad: u16,
            }

            // Route oversized slices (> 8 KiB, e.g. 207 KB generated string literals) to CPU P-cores
            // so no single straggler ever stalls an Apple GPU SIMD-group!
            let mut gpu_slices = slab.slices.clone();
            let mut outlier_infos: Vec<OutlierSliceInfo> = Vec::new();
            let mut outlier_toks: Vec<OutlierToken> = Vec::new();
            let src_bytes = slab.bytes.as_slice();
            for s in &mut gpu_slices {
                if (s.end_off - s.start_off) as usize > CPU_OUTLIER_THRESHOLD {
                    let mut k = Vec::new();
                    let mut fl = Vec::new();
                    let mut c = Vec::new();
                    let mut l = Vec::new();
                    let mut o = Vec::new();
                    let mut h = Vec::new();
                    let delta = scan_slice_cpu(
                        src_bytes,
                        s.start_off as usize,
                        s.end_off as usize,
                        s.flags,
                        &mut k,
                        &mut fl,
                        &mut c,
                        &mut l,
                        &mut o,
                        &mut h,
                    );
                    let oi = outlier_infos.len() as u32;
                    let toff = outlier_toks.len() as u32;
                    let tcnt = k.len() as u32;
                    for i in 0..k.len() {
                        outlier_toks.push(OutlierToken {
                            hash: h[i],
                            off: o[i],
                            col: c[i],
                            len: l[i],
                            kind: k[i],
                            flags: fl[i],
                            pad: 0,
                        });
                    }
                    outlier_infos.push(OutlierSliceInfo {
                        tok_offset: toff,
                        tok_count: tcnt,
                        net_delta: delta,
                        pad: 0,
                    });
                    s.flags = SLICE_FLAG_CPU_OUTLIER | oi;
                }
            }
            if outlier_infos.is_empty() {
                outlier_infos.push(OutlierSliceInfo::default());
            }
            if outlier_toks.is_empty() {
                outlier_toks.push(OutlierToken::default());
            }

            unsafe {
                // Zero-copy wrap of 16 KiB page-aligned `MmapSlab` (only touched pages!)
                let mapped_src_len = (((slab.used_bytes + 16383) / 16384) * 16384).max(16384) as u64;
                let buf_src = msg_new_buf_nocopy(
                    a,
                    self.device,
                    slab.bytes.as_ptr() as *mut c_void,
                    mapped_src_len,
                );
                let buf_src = if buf_src.is_null() {
                    msg_new_buf_bytes(
                        a,
                        self.device,
                        slab.bytes.as_ptr() as *const c_void,
                        mapped_src_len,
                    )
                } else {
                    buf_src
                };

                let buf_slices = msg_new_buf_bytes(
                    a,
                    self.device,
                    gpu_slices.as_ptr() as *const c_void,
                    (gpu_slices.len() * std::mem::size_of::<SliceDesc>()) as u64,
                );
                let buf_outliers = msg_new_buf_bytes(
                    a,
                    self.device,
                    outlier_infos.as_ptr() as *const c_void,
                    (outlier_infos.len() * std::mem::size_of::<OutlierSliceInfo>()) as u64,
                );
                let buf_outlier_toks = msg_new_buf_bytes(
                    a,
                    self.device,
                    outlier_toks.as_ptr() as *const c_void,
                    (outlier_toks.len() * std::mem::size_of::<OutlierToken>()) as u64,
                );
                let buf_mods = msg_new_buf_bytes(
                    a,
                    self.device,
                    slab.modules.as_ptr() as *const c_void,
                    (slab.modules.len() * std::mem::size_of::<ModuleSpan>()) as u64,
                );

                let buf_slice_counts = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_slice_deltas = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_slice_init_depth = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_slice_offsets = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_slice_btotals = msg_new_buf_len(a, self.device, (slice_blocks as u64) * 4);
                let buf_tok_total = msg_new_buf_len(a, self.device, 16);
                let buf_mod_tok_end = msg_new_buf_len(a, self.device, (num_mods as u64) * 4);

                let buf_kind = msg_new_buf_len(a, self.device, max_tokens as u64);
                let buf_flags = msg_new_buf_len(a, self.device, max_tokens as u64);
                let buf_col = msg_new_buf_len(a, self.device, (max_tokens as u64) * 2);
                let buf_len = msg_new_buf_len(a, self.device, (max_tokens as u64) * 2);
                let buf_off = msg_new_buf_len(a, self.device, (max_tokens as u64) * 4);
                let buf_hash = msg_new_buf_len(a, self.device, (max_tokens as u64) * 8);

                let buf_slice_dcounts = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_slice_doffsets = msg_new_buf_len(a, self.device, (num_slices as u64) * 4);
                let buf_decl_btotals = msg_new_buf_len(a, self.device, (slice_blocks as u64) * 4);
                let buf_decl_total = msg_new_buf_len(a, self.device, 16);
                let buf_decl_tok_start = msg_new_buf_len(a, self.device, (max_decls as u64) * 4);
                let buf_decl_mod_id = msg_new_buf_len(a, self.device, (max_decls as u64) * 4);
                let buf_decls = msg_new_buf_len(
                    a,
                    self.device,
                    (max_decls * std::mem::size_of::<DeclEntry>()) as u64,
                );

                let buffer_setup_ms = t_buf.elapsed().as_secs_f64() * 1000.0;
                let t_enc = Instant::now();

                let cmd = msg0(a, self.queue, sel(a, b"commandBuffer\0"));
                let enc = msg0(a, cmd, sel(a, b"computeCommandEncoder\0"));
                let sel_pso = sel(a, b"setComputePipelineState:\0");
                let sel_barrier = sel(a, b"memoryBarrierWithScope:\0");
                let tg256 = MTLSize { width: 256, height: 1, depth: 1 };

                // Pass 1: lex_count_slices (7,800+ threads)
                msg1_id_void(a, enc, sel_pso, self.pso_lex_count);
                msg_set_buffer(a, enc, buf_src, 0, 0);
                msg_set_buffer(a, enc, buf_slices, 0, 1);
                msg_set_buffer(a, enc, buf_slice_counts, 0, 2);
                msg_set_buffer(a, enc, buf_slice_deltas, 0, 3);
                msg_set_buffer(a, enc, buf_outliers, 0, 4);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 5);
                msg_set_buffer(a, enc, buf_outlier_toks, 0, 6);
                msg_set_buffer(a, enc, buf_slice_dcounts, 0, 7);
                msg_dispatch_threads(a, enc, MTLSize { width: num_slices as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 2: prefix sum over slice_counts -> slice_offsets + tok_total
                msg1_id_void(a, enc, sel_pso, self.pso_prefix_blocks);
                msg_set_buffer(a, enc, buf_slice_counts, 0, 0);
                msg_set_buffer(a, enc, buf_slice_offsets, 0, 1);
                msg_set_buffer(a, enc, buf_slice_btotals, 0, 2);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 3);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: slice_blocks as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                msg1_id_void(a, enc, sel_pso, self.pso_prefix_spine);
                msg_set_buffer(a, enc, buf_slice_btotals, 0, 0);
                msg_set_buffer(a, enc, buf_tok_total, 0, 1);
                msg_set_bytes(a, enc, &slice_blocks as *const u32 as *const c_void, 4, 2);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: 1, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                msg1_id_void(a, enc, sel_pso, self.pso_prefix_add);
                msg_set_buffer(a, enc, buf_slice_offsets, 0, 0);
                msg_set_buffer(a, enc, buf_slice_btotals, 0, 1);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 2);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: slice_blocks as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 3A: compute_slice_depths + mod_tok_end (524 threads, max ~400 ints/thread)
                msg1_id_void(a, enc, sel_pso, self.pso_slice_depths);
                msg_set_buffer(a, enc, buf_mods, 0, 0);
                msg_set_buffer(a, enc, buf_slice_deltas, 0, 1);
                msg_set_buffer(a, enc, buf_slice_offsets, 0, 2);
                msg_set_buffer(a, enc, buf_slice_counts, 0, 3);
                msg_set_buffer(a, enc, buf_slice_init_depth, 0, 4);
                msg_set_buffer(a, enc, buf_mod_tok_end, 0, 5);
                msg_set_bytes(a, enc, &num_mods as *const u32 as *const c_void, 4, 6);
                msg_set_buffer(a, enc, buf_slice_dcounts, 0, 7);
                msg_dispatch_threads(a, enc, MTLSize { width: num_mods as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 3B: lex_emit_and_count_decls (7,800+ threads)
                msg1_id_void(a, enc, sel_pso, self.pso_lex_emit);
                msg_set_buffer(a, enc, buf_src, 0, 0);
                msg_set_buffer(a, enc, buf_slices, 0, 1);
                msg_set_buffer(a, enc, buf_slice_offsets, 0, 2);
                msg_set_buffer(a, enc, buf_slice_init_depth, 0, 3);
                msg_set_buffer(a, enc, buf_kind, 0, 4);
                msg_set_buffer(a, enc, buf_flags, 0, 5);
                msg_set_buffer(a, enc, buf_col, 0, 6);
                msg_set_buffer(a, enc, buf_len, 0, 7);
                msg_set_buffer(a, enc, buf_off, 0, 8);
                msg_set_buffer(a, enc, buf_hash, 0, 9);
                msg_set_buffer(a, enc, buf_slice_dcounts, 0, 10);
                msg_set_buffer(a, enc, buf_outliers, 0, 11);
                msg_set_buffer(a, enc, buf_outlier_toks, 0, 12);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 13);
                msg_set_buffer(a, enc, buf_slice_deltas, 0, 14);
                msg_dispatch_threads(a, enc, MTLSize { width: num_slices as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 4A: prefix sum over slice_decl_counts -> slice_doffsets + decl_total
                msg1_id_void(a, enc, sel_pso, self.pso_prefix_blocks);
                msg_set_buffer(a, enc, buf_slice_dcounts, 0, 0);
                msg_set_buffer(a, enc, buf_slice_doffsets, 0, 1);
                msg_set_buffer(a, enc, buf_decl_btotals, 0, 2);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 3);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: slice_blocks as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                msg1_id_void(a, enc, sel_pso, self.pso_prefix_spine);
                msg_set_buffer(a, enc, buf_decl_btotals, 0, 0);
                msg_set_buffer(a, enc, buf_decl_total, 0, 1);
                msg_set_bytes(a, enc, &slice_blocks as *const u32 as *const c_void, 4, 2);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: 1, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                msg1_id_void(a, enc, sel_pso, self.pso_prefix_add);
                msg_set_buffer(a, enc, buf_slice_doffsets, 0, 0);
                msg_set_buffer(a, enc, buf_decl_btotals, 0, 1);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 2);
                msg_dispatch_threadgroups(a, enc, MTLSize { width: slice_blocks as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 4B: decl_emit_starts (7,800+ threads)
                msg1_id_void(a, enc, sel_pso, self.pso_decl_starts);
                msg_set_buffer(a, enc, buf_slices, 0, 0);
                msg_set_buffer(a, enc, buf_slice_offsets, 0, 1);
                msg_set_buffer(a, enc, buf_slice_counts, 0, 2);
                msg_set_buffer(a, enc, buf_slice_init_depth, 0, 3);
                msg_set_buffer(a, enc, buf_slice_doffsets, 0, 4);
                msg_set_buffer(a, enc, buf_flags, 0, 5);
                msg_set_buffer(a, enc, buf_decl_tok_start, 0, 6);
                msg_set_buffer(a, enc, buf_decl_mod_id, 0, 7);
                msg_set_bytes(a, enc, &num_slices as *const u32 as *const c_void, 4, 8);
                msg_set_buffer(a, enc, buf_slice_deltas, 0, 9);
                msg_set_buffer(a, enc, buf_col, 0, 10);
                msg_dispatch_threads(a, enc, MTLSize { width: num_slices as u64, height: 1, depth: 1 }, tg256);
                msg1_u64_void(a, enc, sel_barrier, MTL_BARRIER_SCOPE_BUFFERS);

                // Pass 4C: decl_finalize_and_hash (82k+ parallel threads, 1 thread per decl!)
                msg1_id_void(a, enc, sel_pso, self.pso_decl_finalize);
                msg_set_buffer(a, enc, buf_decl_tok_start, 0, 0);
                msg_set_buffer(a, enc, buf_decl_mod_id, 0, 1);
                msg_set_buffer(a, enc, buf_mod_tok_end, 0, 2);
                msg_set_buffer(a, enc, buf_kind, 0, 3);
                msg_set_buffer(a, enc, buf_hash, 0, 4);
                msg_set_buffer(a, enc, buf_decl_total, 0, 5);
                msg_set_buffer(a, enc, buf_decls, 0, 6);
                msg_dispatch_threads(a, enc, MTLSize { width: max_decls as u64, height: 1, depth: 1 }, tg256);

                msg0_void(a, enc, sel(a, b"endEncoding\0"));
                let gpu_encode_ms = t_enc.elapsed().as_secs_f64() * 1000.0;

                let t_exec = Instant::now();
                msg0_void(a, cmd, sel(a, b"commit\0"));
                msg0_void(a, cmd, sel(a, b"waitUntilCompleted\0"));
                let gpu_exec_ms = t_exec.elapsed().as_secs_f64() * 1000.0;

                let sel_contents = sel(a, b"contents\0");
                let token_count = *(msg0(a, buf_tok_total, sel_contents) as *const u32) as usize;
                let decl_count = *(msg0(a, buf_decl_total, sel_contents) as *const u32) as usize;

                // Release scratch buffers; transfer ownership of output MTLBuffers directly into SharedBuf (ZERO memcpy!).
                for b in [
                    buf_src, buf_slices, buf_outliers, buf_outlier_toks, buf_mods, buf_slice_deltas,
                    buf_slice_init_depth, buf_slice_btotals, buf_tok_total, buf_mod_tok_end,
                    buf_slice_dcounts, buf_slice_doffsets, buf_decl_btotals, buf_decl_total,
                    buf_decl_tok_start, buf_decl_mod_id,
                ] {
                    release(a, b);
                }

                Ok(GpuLexOutput {
                    token_count,
                    decl_count,
                    kind: SharedBuf::from_mtl(a, buf_kind, token_count),
                    flags: SharedBuf::from_mtl(a, buf_flags, token_count),
                    col: SharedBuf::from_mtl(a, buf_col, token_count),
                    len: SharedBuf::from_mtl(a, buf_len, token_count),
                    off: SharedBuf::from_mtl(a, buf_off, token_count),
                    hash: SharedBuf::from_mtl(a, buf_hash, token_count),
                    decls: SharedBuf::from_mtl(a, buf_decls, decl_count),
                    slice_offsets: SharedBuf::from_mtl(a, buf_slice_offsets, num_slices as usize),
                    slice_counts: SharedBuf::from_mtl(a, buf_slice_counts, num_slices as usize),
                    gpu_encode_ms,
                    gpu_exec_ms,
                    buffer_setup_ms,
                })
            }
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos::{GpuLexOutput, MetalFrontendEngine, SharedBuf};
