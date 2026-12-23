//! Zero-dependency dynamic Vulkan compute probe for Linux GPUs (`dlopen("libvulkan.so.1")`).
//!
//! Mirrors `metal_gpu.rs`'s zero-Cargo-dependency dynamic loader design: discovers
//! available Vulkan compute physical devices on Linux (NVIDIA/AMD/Intel) and reports
//! hardware capabilities cleanly without requiring Vulkan SDK headers at build time.

#[cfg(target_os = "linux")]
pub mod linux_vk {
    use libc::{dlopen, dlsym, RTLD_LAZY};
    use std::ffi::{c_void, CStr};
    use std::ptr::null_mut;

    #[repr(C)]
    struct VkApplicationInfo {
        s_type: u32,
        p_next: *const c_void,
        p_application_name: *const i8,
        application_version: u32,
        p_engine_name: *const i8,
        engine_version: u32,
        api_version: u32,
    }

    #[repr(C)]
    struct VkInstanceCreateInfo {
        s_type: u32,
        p_next: *const c_void,
        flags: u32,
        p_application_info: *const VkApplicationInfo,
        enabled_layer_count: u32,
        pp_enabled_layer_names: *const *const i8,
        enabled_extension_count: u32,
        pp_enabled_extension_names: *const *const i8,
    }

    #[repr(C)]
    struct VkPhysicalDevicePropertiesPrefix {
        api_version: u32,
        driver_version: u32,
        vendor_id: u32,
        device_id: u32,
        device_type: u32,
        device_name: [i8; 256],
        pad: [u8; 768],
    }

    /// Probe installed Vulkan compute devices on Linux via `libvulkan.so.1`.
    pub fn probe_vulkan_devices() -> Result<Vec<String>, String> {
        unsafe {
            let candidates: &[&[u8]] = &[
                b"libvulkan.so.1\0",
                b"/run/opengl-driver/lib/libvulkan.so.1\0",
                b"/usr/lib/x86_64-linux-gnu/libvulkan.so.1\0",
                b"/usr/lib64/libvulkan.so.1\0",
            ];
            let mut lib = null_mut();
            for c in candidates {
                lib = dlopen(c.as_ptr() as *const i8, RTLD_LAZY);
                if !lib.is_null() {
                    break;
                }
            }
            if lib.is_null() {
                return Err("libvulkan.so.1 not found".into());
            }
            let get_proc: unsafe extern "C" fn(*mut c_void, *const i8) -> *const c_void =
                std::mem::transmute(dlsym(lib, b"vkGetInstanceProcAddr\0".as_ptr() as *const i8));
            let create_inst_ptr = get_proc(null_mut(), b"vkCreateInstance\0".as_ptr() as *const i8);
            if create_inst_ptr.is_null() {
                return Err("vkCreateInstance missing".into());
            }
            let create_inst: unsafe extern "C" fn(
                *const VkInstanceCreateInfo,
                *const c_void,
                *mut *mut c_void,
            ) -> i32 = std::mem::transmute(create_inst_ptr);

            let app = VkApplicationInfo {
                s_type: 0, // VK_STRUCTURE_TYPE_APPLICATION_INFO
                p_next: null_mut(),
                p_application_name: b"cinch-stage4\0".as_ptr() as *const i8,
                application_version: 1,
                p_engine_name: b"cinch-stage4\0".as_ptr() as *const i8,
                engine_version: 1,
                api_version: (1 << 22) | (2 << 12), // Vulkan 1.2
            };
            let ci = VkInstanceCreateInfo {
                s_type: 1, // VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO
                p_next: null_mut(),
                flags: 0,
                p_application_info: &app,
                enabled_layer_count: 0,
                pp_enabled_layer_names: null_mut(),
                enabled_extension_count: 0,
                pp_enabled_extension_names: null_mut(),
            };
            let mut inst: *mut c_void = null_mut();
            let rc = create_inst(&ci, null_mut(), &mut inst);
            if rc != 0 || inst.is_null() {
                return Err(format!("vkCreateInstance failed (rc={rc})"));
            }

            let enum_devs: unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 =
                std::mem::transmute(get_proc(
                    inst,
                    b"vkEnumeratePhysicalDevices\0".as_ptr() as *const i8,
                ));
            let get_props: unsafe extern "C" fn(*mut c_void, *mut VkPhysicalDevicePropertiesPrefix) =
                std::mem::transmute(get_proc(
                    inst,
                    b"vkGetPhysicalDeviceProperties\0".as_ptr() as *const i8,
                ));
            let destroy_inst: unsafe extern "C" fn(*mut c_void, *const c_void) =
                std::mem::transmute(get_proc(inst, b"vkDestroyInstance\0".as_ptr() as *const i8));

            let mut count = 0u32;
            let _ = enum_devs(inst, &mut count, null_mut());
            let mut devs = vec![null_mut(); count as usize];
            if count > 0 {
                let _ = enum_devs(inst, &mut count, devs.as_mut_ptr());
            }
            let mut names = Vec::with_capacity(devs.len());
            for d in devs {
                let mut props: VkPhysicalDevicePropertiesPrefix = std::mem::zeroed();
                get_props(d, &mut props);
                let cname = CStr::from_ptr(props.device_name.as_ptr())
                    .to_string_lossy()
                    .into_owned();
                names.push(cname);
            }
            destroy_inst(inst, null_mut());
            Ok(names)
        }
    }
}
