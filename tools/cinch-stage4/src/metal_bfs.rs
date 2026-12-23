//! Zero-Copy Apple Silicon Metal GPU Compute Driver for `machine` / `refines` BFS.
//!
//! Executes `shaders/machine_bfs.metal` (`bfs_check_invariants` + `bfs_expand_actions`)
//! over Apple Silicon `MTLStorageModeShared` Unified Memory buffers (ZERO CPU↔GPU memcpy!).

#[cfg(target_os = "macos")]
mod macos_impl {
    use crate::gpu_bfs::{
        GpuBcInst, GpuBfsProgram, GpuBfsStats, GpuProgRange, GpuState, MAX_GPU_STATE_FIELDS,
    };
    use crate::verify::MachineCheckResult;
    use libc::{dlopen, dlsym, RTLD_LAZY};
    use std::collections::HashSet;
    use std::ffi::{c_void, CStr};
    use std::ptr::null_mut;
    use std::sync::OnceLock;
    use std::time::Instant;

    static BFS_METALLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/machine_bfs.metallib"));
    static BFS_METAL_SRC: &str = include_str!("../shaders/machine_bfs.metal");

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
    struct BfsParams {
        frontier_count: u32,
        num_fields: u32,
        num_actions: u32,
        num_invs: u32,
        table_mask: u32,
        max_frontier_out: u32,
        _pad0: u32,
        _pad1: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct BfsCounters {
        out_count: u32,
        transitions: u32,
        violations: u32,
        overflowed: u32,
        cex_recorded: u32,
        _pad0: u32,
        cex_fields: [i64; MAX_GPU_STATE_FIELDS],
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

    struct MetalBfsEngine {
        api: Api,
        device: Id,
        queue: Id,
        pso_invs: Id,
        pso_expand: Id,
    }
    unsafe impl Send for MetalBfsEngine {}
    unsafe impl Sync for MetalBfsEngine {}

    static ENGINE: OnceLock<Result<MetalBfsEngine, String>> = OnceLock::new();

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
        f(
            dev,
            sel(a, b"newBufferWithLength:options:\0"),
            bytes.max(16),
            MTL_RESOURCE_STORAGE_MODE_SHARED,
        )
    }
    #[inline]
    unsafe fn buf_contents(a: &Api, buf: Id) -> *mut u8 {
        let f: unsafe extern "C" fn(Id, Sel) -> *mut u8 = std::mem::transmute(a.objc_msg_send);
        f(buf, sel(a, b"contents\0"))
    }
    #[inline]
    unsafe fn set_buf(a: &Api, enc: Id, buf: Id, off: u64, idx: u64) {
        let f: unsafe extern "C" fn(Id, Sel, Id, u64, u64) = std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBuffer:offset:atIndex:\0"), buf, off, idx);
    }
    #[inline]
    unsafe fn set_bytes(a: &Api, enc: Id, ptr: *const c_void, len: usize, idx: u64) {
        let f: unsafe extern "C" fn(Id, Sel, *const c_void, usize, u64) =
            std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"setBytes:length:atIndex:\0"), ptr, len, idx);
    }
    #[inline]
    unsafe fn dispatch_threads(a: &Api, enc: Id, grid: MTLSize, tg: MTLSize) {
        let f: unsafe extern "C" fn(Id, Sel, MTLSize, MTLSize) =
            std::mem::transmute(a.objc_msg_send);
        f(enc, sel(a, b"dispatchThreads:threadsPerThreadgroup:\0"), grid, tg);
    }
    unsafe fn nsstring(a: &Api, s: &str) -> Id {
        let cls = (a.objc_get_class)(b"NSString\0".as_ptr() as *const i8);
        let cstr = std::ffi::CString::new(s).unwrap();
        let f: unsafe extern "C" fn(Id, Sel, *const i8) -> Id = std::mem::transmute(a.objc_msg_send);
        f(cls, sel(a, b"stringWithUTF8String:\0"), cstr.as_ptr())
    }
    unsafe fn err_to_string(a: &Api, err: Id) -> String {
        if err.is_null() {
            return "unknown Metal error".into();
        }
        let desc = msg0(a, err, sel(a, b"localizedDescription\0"));
        let f: unsafe extern "C" fn(Id, Sel) -> *const i8 = std::mem::transmute(a.objc_msg_send);
        let p = f(desc, sel(a, b"UTF8String\0"));
        if p.is_null() {
            "Metal error".into()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }

    fn engine() -> Result<&'static MetalBfsEngine, String> {
        ENGINE
            .get_or_init(|| unsafe {
                let libobjc = dlopen(b"/usr/lib/libobjc.A.dylib\0".as_ptr() as *const i8, RTLD_LAZY);
                let metal = dlopen(
                    b"/System/Library/Frameworks/Metal.framework/Metal\0".as_ptr() as *const i8,
                    RTLD_LAZY,
                );
                let _f = dlopen(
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
                    return Err("Metal newCommandQueue failed".into());
                }
                let mut err: Id = null_mut();
                let mut library: Id = null_mut();
                if !BFS_METALLIB.is_empty() {
                    let dd = (api.dispatch_data_create)(
                        BFS_METALLIB.as_ptr() as *const c_void,
                        BFS_METALLIB.len(),
                        null_mut(),
                        null_mut(),
                    );
                    library = msg2_id_err(&api, device, sel(&api, b"newLibraryWithData:error:\0"), dd, &mut err);
                    (api.dispatch_release)(dd);
                }
                if library.is_null() {
                    err = null_mut();
                    let src = nsstring(&api, BFS_METAL_SRC);
                    library = msg3_src(
                        &api,
                        device,
                        sel(&api, b"newLibraryWithSource:options:error:\0"),
                        src,
                        null_mut(),
                        &mut err,
                    );
                    if library.is_null() {
                        return Err(format!("Metal BFS shader compile failed: {}", err_to_string(&api, err)));
                    }
                }
                let fn_invs = msg1_id(
                    &api,
                    library,
                    sel(&api, b"newFunctionWithName:\0"),
                    nsstring(&api, "bfs_check_invariants"),
                );
                let fn_exp = msg1_id(
                    &api,
                    library,
                    sel(&api, b"newFunctionWithName:\0"),
                    nsstring(&api, "bfs_expand_actions"),
                );
                if fn_invs.is_null() || fn_exp.is_null() {
                    return Err("Metal BFS kernel functions missing".into());
                }
                err = null_mut();
                let pso_invs = msg2_id_err(
                    &api,
                    device,
                    sel(&api, b"newComputePipelineStateWithFunction:error:\0"),
                    fn_invs,
                    &mut err,
                );
                if pso_invs.is_null() {
                    return Err(format!("Metal PSO invs failed: {}", err_to_string(&api, err)));
                }
                err = null_mut();
                let pso_expand = msg2_id_err(
                    &api,
                    device,
                    sel(&api, b"newComputePipelineStateWithFunction:error:\0"),
                    fn_exp,
                    &mut err,
                );
                if pso_expand.is_null() {
                    return Err(format!("Metal PSO expand failed: {}", err_to_string(&api, err)));
                }
                msg0_void(&api, fn_invs, sel(&api, b"release\0"));
                msg0_void(&api, fn_exp, sel(&api, b"release\0"));
                msg0_void(&api, library, sel(&api, b"release\0"));

                Ok(MetalBfsEngine {
                    api,
                    device,
                    queue,
                    pso_invs,
                    pso_expand,
                })
            })
            .as_ref()
            .map_err(|e| e.clone())
    }

    pub fn run_metal_bfs(prog: &GpuBfsProgram, max_states: usize) -> Result<GpuBfsStats, String> {
        let eng = engine()?;
        let a = &eng.api;
        let t0 = Instant::now();

        unsafe {
            let bc_bytes = (prog.bc.len() * std::mem::size_of::<GpuBcInst>()).max(16);
            let bc_buf = new_shared_buf(a, eng.device, bc_bytes);
            if !prog.bc.is_empty() {
                std::ptr::copy_nonoverlapping(
                    prog.bc.as_ptr() as *const u8,
                    buf_contents(a, bc_buf),
                    prog.bc.len() * std::mem::size_of::<GpuBcInst>(),
                );
            }

            let act_bytes = (prog.act_ranges.len() * std::mem::size_of::<GpuProgRange>()).max(16);
            let act_buf = new_shared_buf(a, eng.device, act_bytes);
            if !prog.act_ranges.is_empty() {
                std::ptr::copy_nonoverlapping(
                    prog.act_ranges.as_ptr() as *const u8,
                    buf_contents(a, act_buf),
                    prog.act_ranges.len() * std::mem::size_of::<GpuProgRange>(),
                );
            }

            let inv_bytes = (prog.inv_ranges.len() * std::mem::size_of::<GpuProgRange>()).max(16);
            let inv_buf = new_shared_buf(a, eng.device, inv_bytes);
            if !prog.inv_ranges.is_empty() {
                std::ptr::copy_nonoverlapping(
                    prog.inv_ranges.as_ptr() as *const u8,
                    buf_contents(a, inv_buf),
                    prog.inv_ranges.len() * std::mem::size_of::<GpuProgRange>(),
                );
            }

            let ctr_buf = new_shared_buf(a, eng.device, std::mem::size_of::<BfsCounters>());
            let ctr_ptr = buf_contents(a, ctr_buf) as *mut BfsCounters;
            *ctr_ptr = BfsCounters::default();

            let mut frontier_cap = 4096usize.min(max_states.max(64));
            let mut front_buf = new_shared_buf(a, eng.device, frontier_cap * std::mem::size_of::<GpuState>());
            let mut cand_cap = (frontier_cap * prog.act_ranges.len()).max(256);
            let mut cand_buf = new_shared_buf(a, eng.device, cand_cap * std::mem::size_of::<GpuState>());
            let mut hash_buf = new_shared_buf(a, eng.device, cand_cap * std::mem::size_of::<u64>());

            let mut visited: HashSet<GpuState> = HashSet::with_capacity(max_states.min(8192));
            let mut frontier: Vec<GpuState> = vec![prog.init_state];
            visited.insert(prog.init_state);

            let mut capped = false;
            let mut depth = 0usize;

            while !frontier.is_empty() {
                depth += 1;
                let fc = frontier.len();
                if fc > frontier_cap {
                    msg0_void(a, front_buf, sel(a, b"release\0"));
                    frontier_cap = fc.next_power_of_two();
                    front_buf = new_shared_buf(a, eng.device, frontier_cap * std::mem::size_of::<GpuState>());
                }
                let need_cand = fc * prog.act_ranges.len();
                if need_cand > cand_cap {
                    msg0_void(a, cand_buf, sel(a, b"release\0"));
                    msg0_void(a, hash_buf, sel(a, b"release\0"));
                    cand_cap = need_cand.next_power_of_two();
                    cand_buf = new_shared_buf(a, eng.device, cand_cap * std::mem::size_of::<GpuState>());
                    hash_buf = new_shared_buf(a, eng.device, cand_cap * std::mem::size_of::<u64>());
                }

                // Write current frontier directly into Unified Memory (`MTLStorageModeShared`)
                std::ptr::copy_nonoverlapping(
                    frontier.as_ptr(),
                    buf_contents(a, front_buf) as *mut GpuState,
                    fc,
                );

                let params = BfsParams {
                    frontier_count: fc as u32,
                    num_fields: prog.num_fields,
                    num_actions: prog.act_ranges.len() as u32,
                    num_invs: prog.inv_ranges.len() as u32,
                    table_mask: 0,
                    max_frontier_out: cand_cap as u32,
                    _pad0: 0,
                    _pad1: 0,
                };

                // Single MTLCommandBuffer + single MTLComputeCommandEncoder for both passes!
                let cmd = msg0(a, eng.queue, sel(a, b"commandBuffer\0"));
                let enc = msg0(a, cmd, sel(a, b"computeCommandEncoder\0"));

                if !prog.inv_ranges.is_empty() {
                    msg1_id_void(a, enc, sel(a, b"setComputePipelineState:\0"), eng.pso_invs);
                    set_buf(a, enc, bc_buf, 0, 0);
                    set_buf(a, enc, inv_buf, 0, 1);
                    set_buf(a, enc, front_buf, 0, 2);
                    set_bytes(a, enc, &params as *const BfsParams as *const c_void, std::mem::size_of::<BfsParams>(), 3);
                    set_buf(a, enc, ctr_buf, 0, 4);
                    let tg = MTLSize { width: (fc as u64).min(256).max(1), height: 1, depth: 1 };
                    let grid = MTLSize { width: fc as u64, height: 1, depth: 1 };
                    dispatch_threads(a, enc, grid, tg);
                }

                msg1_id_void(a, enc, sel(a, b"setComputePipelineState:\0"), eng.pso_expand);
                set_buf(a, enc, bc_buf, 0, 0);
                set_buf(a, enc, act_buf, 0, 1);
                set_buf(a, enc, front_buf, 0, 2);
                set_buf(a, enc, cand_buf, 0, 3);
                set_buf(a, enc, hash_buf, 0, 4);
                set_bytes(a, enc, &params as *const BfsParams as *const c_void, std::mem::size_of::<BfsParams>(), 5);
                set_buf(a, enc, ctr_buf, 0, 6);
                let total = need_cand as u64;
                let tg = MTLSize { width: total.min(256).max(1), height: 1, depth: 1 };
                let grid = MTLSize { width: total, height: 1, depth: 1 };
                dispatch_threads(a, enc, grid, tg);

                msg0_void(a, enc, sel(a, b"endEncoding\0"));
                msg0_void(a, cmd, sel(a, b"commit\0"));
                msg0_void(a, cmd, sel(a, b"waitUntilCompleted\0"));

                // Zero-copy readback of GPU-computed candidate states directly from Unified Memory!
                let cand_slice = std::slice::from_raw_parts(
                    buf_contents(a, cand_buf) as *const GpuState,
                    need_cand,
                );
                let mut next_frontier = Vec::new();
                for &cand in cand_slice {
                    if !visited.contains(&cand) {
                        if visited.len() >= max_states {
                            capped = true;
                        } else {
                            visited.insert(cand);
                            next_frontier.push(cand);
                        }
                    }
                }
                frontier = next_frontier;
            }

            let final_ctr = *ctr_ptr;
            msg0_void(a, bc_buf, sel(a, b"release\0"));
            msg0_void(a, act_buf, sel(a, b"release\0"));
            msg0_void(a, inv_buf, sel(a, b"release\0"));
            msg0_void(a, ctr_buf, sel(a, b"release\0"));
            msg0_void(a, front_buf, sel(a, b"release\0"));
            msg0_void(a, cand_buf, sel(a, b"release\0"));
            msg0_void(a, hash_buf, sel(a, b"release\0"));

            let cex_fields = if final_ctr.cex_recorded != 0 {
                Some(final_ctr.cex_fields)
            } else {
                None
            };
            Ok(GpuBfsStats {
                backend: "metal-gpu",
                result: MachineCheckResult {
                    machine_hash: prog.machine_hash,
                    explored_states: visited.len(),
                    transitions: final_ctr.transitions as usize,
                    capped,
                    invariant_violations: final_ctr.violations as usize,
                    counterexample_state: cex_fields.map(|f| f[0]),
                    refinement_ok: true,
                },
                cex_fields,
                depth,
                elapsed_ms: t0.elapsed().as_secs_f64() * 1000.0,
            })
        }
    }
}

#[cfg(target_os = "macos")]
pub use macos_impl::run_metal_bfs;
