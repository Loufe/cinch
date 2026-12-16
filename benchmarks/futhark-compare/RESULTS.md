# Cinch vs. Futhark 0.25.37 — Independent Benchmark Comparison

## Hardware & Pinned Toolchain

- **Machine**: Apple M5 Max (18 CPU cores, 128 GB unified RAM)
- **OS**: macOS 27.2.1 (arm64)
- **Futhark**: Futhark 0.27.1. / Compiled with GHC 9.12.4.
- **Host C Compiler**: Apple clang version 21.0.0 (clang-2100.5.3.3)
- **Cinch Revision**: `slmwnsxskrptnnqvzqmwxumposvzyuqo 41afe59e4a395484096dc03e47f27fd25d454a10`
- **Timing Methodology**: Warm resident time = median of 15 timed iterations after 3 warmups (with explicit GPU/context synchronization per iteration). Transfer-inclusive time = median of 7 full upload → compute → sync → download cycles. Each `(backend, workload, size)` runs in a fresh isolated OS process so `ru_maxrss` reports true unpolluted peak host RSS.

## Cinch Typed Array IR Compiler Report (`workloads.cinch`)

```text
{"target":"cpu","kernel_language":"LLVM/C","nodes":[{"unit":"data/array/compute.dot-view1-f32","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"data/array/compute.dot-view1-f32","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"data/array/compute.dot-view1-f32","op":"arrayStridedDotF32","elem_type":"F32","shape":"1D-strided(n)","contract":"f32-dynamic-contract","buffer_use":"zero-copy-strided-view"},{"unit":"data/array/compute.dot-view1-f32","op":"arrayStridedDotF32","elem_type":"F32","shape":"1D-strided(n)","contract":"f32-dynamic-contract","buffer_use":"zero-copy-strided-view"},{"unit":"data/array/compute.dot-view1-i32","op":"arrayDotI32","elem_type":"I32","shape":"1D(n)","contract":"wrapping-add","buffer_use":"fused-zero-intermediate"},{"unit":"data/array/compute.dot-view1-i32","op":"arrayDotI32","elem_type":"I32","shape":"1D(n)","contract":"wrapping-add","buffer_use":"fused-zero-intermediate"},{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayPackStrided2D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayPackStrided2D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayRowReduceF32","elem_type":"F32","shape":"2D(m x n)","contract":"f32-dynamic-contract","buffer_use":"1-output-buffer"},{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayRowReduceF32","elem_type":"F32","shape":"2D(m x n)","contract":"f32-dynamic-contract","buffer_use":"1-output-buffer"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayPackStrided2D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayPackStrided2D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayRowReduceI32","elem_type":"I32","shape":"2D(m x n)","contract":"dynamic-contract","buffer_use":"1-output-buffer"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayRowReduceI32","elem_type":"I32","shape":"2D(m x n)","contract":"dynamic-contract","buffer_use":"1-output-buffer"},{"unit":"data/array/compute.filter-view1-i32-gt","op":"arrayPackStrided1D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.filter-view1-i32-gt","op":"arrayPackStrided1D","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.filter-view1-i32-gt","op":"arrayFilterI32Gt","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.filter-view1-i32-gt","op":"arrayFilterI32Gt","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","elem_type":"U8","shape":"3D(frames x h x w)","contract":"integer-clamped-u8","buffer_use":"ping-pong-2-buffers"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","elem_type":"U8","shape":"3D(frames x h x w)","contract":"integer-clamped-u8","buffer_use":"ping-pong-2-buffers"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayHistogramBatchU8","elem_type":"U8->U32","shape":"3D(frames x h x w)","contract":"wrapping-add","buffer_use":"privatized-bins"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayHistogramBatchU8","elem_type":"U8->U32","shape":"3D(frames x h x w)","contract":"wrapping-add","buffer_use":"privatized-bins"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayMapU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayMapU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayHistogramU32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayHistogramU32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScanU32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScanU32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayTabulateU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayTabulateU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayTabulateU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayTabulateU32","elem_type":"packed-scalar","shape":"1D(n)","contract":"exact","buffer_use":"direct-packed-no-list"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScatterUniqueU32","elem_type":"U32","shape":"1D(m -> n)","contract":"unique-replace","buffer_use":"consumed-inplace-when-unique"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScatterUniqueU32","elem_type":"U32","shape":"1D(m -> n)","contract":"unique-replace","buffer_use":"consumed-inplace-when-unique"},{"unit":"workloads.dot-f32-composed","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"workloads.dot-f32-composed","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"workloads.dot-i32-composed","op":"arrayDotI32","elem_type":"I32","shape":"1D(n)","contract":"wrapping-add","buffer_use":"fused-zero-intermediate"},{"unit":"workloads.dot-i32-composed","op":"arrayDotI32","elem_type":"I32","shape":"1D(n)","contract":"wrapping-add","buffer_use":"fused-zero-intermediate"},{"unit":"workloads.scan-i32-incl","op":"arrayScanI32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.scan-i32-incl","op":"arrayScanI32","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.filter-i32-gt","op":"arrayFilterI32Gt","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.filter-i32-gt","op":"arrayFilterI32Gt","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.histogram-u8","op":"arrayHistogramU8","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.histogram-u8","op":"arrayHistogramU8","elem_type":"packed-scalar","shape":"1D","contract":"exact","buffer_use":"packed"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","elem_type":"F32","shape":"3D(frames x h x w)","contract":"ieee754-f32","buffer_use":"ping-pong-2-buffers"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","elem_type":"F32","shape":"3D(frames x h x w)","contract":"ieee754-f32","buffer_use":"ping-pong-2-buffers"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","elem_type":"U8","shape":"3D(frames x h x w)","contract":"integer-clamped-u8","buffer_use":"ping-pong-2-buffers"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","elem_type":"U8","shape":"3D(frames x h x w)","contract":"integer-clamped-u8","buffer_use":"ping-pong-2-buffers"},{"unit":"workloads.stencil-histogram-batch","op":"arrayHistogramBatchU8","elem_type":"U8->U32","shape":"3D(frames x h x w)","contract":"wrapping-add","buffer_use":"privatized-bins"},{"unit":"workloads.stencil-histogram-batch","op":"arrayHistogramBatchU8","elem_type":"U8->U32","shape":"3D(frames x h x w)","contract":"wrapping-add","buffer_use":"privatized-bins"},{"unit":"workloads.spmv-csr-f32","op":"arraySpmvCsrF32","elem_type":"F32","shape":"CSR(rows, nnz)","contract":"f32-dynamic-contract","buffer_use":"fused-gather-mul-segreduce"},{"unit":"workloads.spmv-csr-f32","op":"arraySpmvCsrF32","elem_type":"F32","shape":"CSR(rows, nnz)","contract":"f32-dynamic-contract","buffer_use":"fused-gather-mul-segreduce"},{"unit":"Main.main","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"Main.main","op":"arrayDotF32","elem_type":"F32","shape":"1D(n)","contract":"f32-dynamic-contract","buffer_use":"fused-zero-intermediate"},{"unit":"Main.main","op":"arraySpmvCsrF32","elem_type":"F32","shape":"CSR(rows, nnz)","contract":"f32-dynamic-contract","buffer_use":"fused-gather-mul-segreduce"},{"unit":"Main.main","op":"arraySpmvCsrF32","elem_type":"F32","shape":"CSR(rows, nnz)","contract":"f32-dynamic-contract","buffer_use":"fused-gather-mul-segreduce"}],"fusions":[{"unit":"data/array/compute.dot-view1-f32","producer":"data/array/compute.array-zip-binop-f32","consumer":"data/array/compute.array-reduce-f32","fused_op":"arrayDotF32","eliminated_allocation":"intermediate product Array F32 (4 * n bytes)","numerical_mode":"f32-dynamic-contract"},{"unit":"data/array/compute.dot-view1-i32","producer":"data/array/compute.array-zip-binop-i32","consumer":"data/array/compute.array-reduce-i32","fused_op":"arrayDotI32","eliminated_allocation":"intermediate product Array I32 (4 * n bytes)","numerical_mode":"wrapping-add"},{"unit":"workloads.dot-f32-composed","producer":"data/array/compute.array-zip-binop-f32","consumer":"data/array/compute.array-reduce-f32","fused_op":"arrayDotF32","eliminated_allocation":"intermediate product Array F32 (4 * n bytes)","numerical_mode":"f32-dynamic-contract"},{"unit":"workloads.dot-i32-composed","producer":"data/array/compute.array-zip-binop-i32","consumer":"data/array/compute.array-reduce-i32","fused_op":"arrayDotI32","eliminated_allocation":"intermediate product Array I32 (4 * n bytes)","numerical_mode":"wrapping-add"},{"unit":"workloads.spmv-csr-f32","producer":"data/array/compute.array-gather-f32 + data/array/compute.array-zip-binop-f32","consumer":"data/array/compute.array-segmented-reduce-f32","fused_op":"arraySpmvCsrF32","eliminated_allocation":"2 intermediate Array F32 buffers (8 * nnz bytes)","numerical_mode":"f32-dynamic-contract"},{"unit":"Main.main","producer":"data/array/compute.array-zip-binop-f32","consumer":"data/array/compute.array-reduce-f32","fused_op":"arrayDotF32","eliminated_allocation":"intermediate product Array F32 (4 * n bytes)","numerical_mode":"f32-dynamic-contract"},{"unit":"Main.main","producer":"data/array/compute.array-gather-f32 + data/array/compute.array-zip-binop-f32","consumer":"data/array/compute.array-segmented-reduce-f32","fused_op":"arraySpmvCsrF32","eliminated_allocation":"2 intermediate Array F32 buffers (8 * nnz bytes)","numerical_mode":"f32-dynamic-contract"}],"schedules":[{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayRowReduceF32","policy":"dynamic-runtime-select(outer-if-many-rows, inner-if-long-rows)","numerical_mode":"f32-dynamic-contract"},{"unit":"data/array/compute.row-reduce-view2-f32","op":"arrayRowReduceF32","policy":"dynamic-runtime-select(outer-if-many-rows, inner-if-long-rows)","numerical_mode":"f32-dynamic-contract"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayRowReduceI32","policy":"dynamic-runtime-select(outer-if-many-rows, inner-if-long-rows)","numerical_mode":"dynamic-contract"},{"unit":"data/array/compute.row-reduce-view2-i32","op":"arrayRowReduceI32","policy":"dynamic-runtime-select(outer-if-many-rows, inner-if-long-rows)","numerical_mode":"dynamic-contract"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"integer-clamped-u8"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"integer-clamped-u8"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayHistogramBatchU8","policy":"dynamic-runtime-select(many-small-frames vs few-large-frames)","numerical_mode":"wrapping-add"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayHistogramBatchU8","policy":"dynamic-runtime-select(many-small-frames vs few-large-frames)","numerical_mode":"wrapping-add"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"ieee754-f32"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"ieee754-f32"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"integer-clamped-u8"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","policy":"dynamic-runtime-select(many-small-frames vs tiled-16x16-halo)","numerical_mode":"integer-clamped-u8"},{"unit":"workloads.stencil-histogram-batch","op":"arrayHistogramBatchU8","policy":"dynamic-runtime-select(many-small-frames vs few-large-frames)","numerical_mode":"wrapping-add"},{"unit":"workloads.stencil-histogram-batch","op":"arrayHistogramBatchU8","policy":"dynamic-runtime-select(many-small-frames vs few-large-frames)","numerical_mode":"wrapping-add"},{"unit":"workloads.spmv-csr-f32","op":"arraySpmvCsrF32","policy":"adaptive-csr(scalar-row if avg_nnz<16 else simd-group-row; empty-row=0.0)","numerical_mode":"f32-dynamic-contract"},{"unit":"workloads.spmv-csr-f32","op":"arraySpmvCsrF32","policy":"adaptive-csr(scalar-row if avg_nnz<16 else simd-group-row; empty-row=0.0)","numerical_mode":"f32-dynamic-contract"},{"unit":"Main.main","op":"arraySpmvCsrF32","policy":"adaptive-csr(scalar-row if avg_nnz<16 else simd-group-row; empty-row=0.0)","numerical_mode":"f32-dynamic-contract"},{"unit":"Main.main","op":"arraySpmvCsrF32","policy":"adaptive-csr(scalar-row if avg_nnz<16 else simd-group-row; empty-row=0.0)","numerical_mode":"f32-dynamic-contract"}],"storage":[{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"},{"unit":"data/array/compute.stencil-histogram-batch-u8","op":"arrayStencil2DU8","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScatterUniqueU32","kernel_launches":"1","temp_buffers":"0","host_device_copies":"0","reuse_note":"in-place destination reuse when RC == 1"},{"unit":"data/array/compute.radix-pass-u32","op":"arrayScatterUniqueU32","kernel_launches":"1","temp_buffers":"0","host_device_copies":"0","reuse_note":"in-place destination reuse when RC == 1"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"},{"unit":"workloads.stencil2d-f32-steps","op":"arrayStencil2DF32","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"},{"unit":"workloads.stencil-histogram-batch","op":"arrayStencil2DU8","kernel_launches":"dynamic","temp_buffers":"2-buffer ping-pong (1 temp + 1 out)","host_device_copies":"0 (host CPU)","reuse_note":"reuses 2 buffers across dynamic stencil iterations"}],"gpu_diagnostics":[],"msl_kernel_count":0,"generated_kernels":[]}
```

## Summary Tables

### Dot F32 (100k)

- **Verification**: MATCH (val=489.0781, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | FloatRelaxed (associative f32 sum) | 0.051 | 0.062 | 3.56 | — | `489.0781` |
| `cinch-seq` | FloatRelaxed (associative f32 sum) | 0.051 | 0.067 | 4.19 | — | `489.0781` |
| `futhark-mc` | FloatRelaxed (associative f32 sum) | 0.071 | 0.067 | 4.08 | — | `489.0781` |
| `cinch-cpu` | FloatRelaxed (associative f32 sum) | 0.005 | 0.024 | 4.67 | — | `489.0781` |
| `cinch-cpu-exact` | FloatExactTree (deterministic binary tree) | 0.020 | 0.082 | 5.88 | — | `489.0781` |
| `cinch-ispc` | FloatRelaxed (associative f32 sum) | 0.165 | 0.172 | 4.73 | — | `489.0781` |
| `futhark-ocl` | FloatRelaxed (associative f32 sum) | 0.200 | 0.243 | 31.64 | — | `489.0781` |
| `cinch-opencl` | FloatRelaxed (associative f32 sum) | 0.203 | 0.481 | 23.11 | 0.76 | `489.0781` |
| `cinch-opencl-exact` | FloatExactTree (deterministic binary tree) | 0.566 | 0.781 | 23.23 | 0.76 | `489.0781` |
| `cinch-metal` | FloatRelaxed (associative f32 sum) | 0.164 | 0.175 | 19.38 | 0.76 | `489.0781` |
| `cinch-metal-exact` | FloatExactTree (deterministic binary tree) | 0.421 | 0.415 | 19.36 | 0.76 | `489.0781` |

### Dot F32 (1M)

- **Verification**: MATCH (val=3257.9375, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | FloatRelaxed (associative f32 sum) | 0.536 | 0.707 | 17.34 | — | `3257.9375` |
| `cinch-seq` | FloatRelaxed (associative f32 sum) | 0.536 | 0.724 | 17.98 | — | `3257.9375` |
| `futhark-mc` | FloatRelaxed (associative f32 sum) | 0.094 | 0.214 | 17.84 | — | `3257.9375` |
| `cinch-cpu` | FloatRelaxed (associative f32 sum) | 0.009 | 0.575 | 18.45 | — | `3257.9375` |
| `cinch-cpu-exact` | FloatExactTree (deterministic binary tree) | 0.179 | 0.739 | 18.48 | — | `3257.9375` |
| `cinch-ispc` | FloatRelaxed (associative f32 sum) | 0.185 | 0.350 | 18.58 | — | `3257.9375` |
| `futhark-ocl` | FloatRelaxed (associative f32 sum) | 0.242 | 0.473 | 39.27 | — | `3257.9375` |
| `cinch-opencl` | FloatRelaxed (associative f32 sum) | 0.200 | 0.707 | 29.78 | 7.63 | `3257.9375` |
| `cinch-opencl-exact` | FloatExactTree (deterministic binary tree) | 0.599 | 0.782 | 29.83 | 7.63 | `3257.9375` |
| `cinch-metal` | FloatRelaxed (associative f32 sum) | 0.142 | 0.272 | 33.05 | 7.63 | `3257.9375` |
| `cinch-metal-exact` | FloatExactTree (deterministic binary tree) | 0.296 | 0.421 | 33.09 | 7.63 | `3257.9375` |

### Dot F32 (10M)

- **Verification**: MATCH (val=39210.4062, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | FloatRelaxed (associative f32 sum) | 5.332 | 6.568 | 154.66 | — | `39210.4062` |
| `cinch-seq` | FloatRelaxed (associative f32 sum) | 5.084 | 6.597 | 155.30 | — | `39210.4062` |
| `futhark-mc` | FloatRelaxed (associative f32 sum) | 0.691 | 2.352 | 155.17 | — | `39210.4062` |
| `cinch-cpu` | FloatRelaxed (associative f32 sum) | 0.386 | 2.040 | 155.77 | — | `39210.4062` |
| `cinch-cpu-exact` | FloatExactTree (deterministic binary tree) | 1.733 | 3.093 | 155.91 | — | `39210.4062` |
| `cinch-ispc` | FloatRelaxed (associative f32 sum) | 0.345 | 1.901 | 156.06 | — | `39210.4062` |
| `futhark-ocl` | FloatRelaxed (associative f32 sum) | 0.491 | 2.473 | 163.05 | — | `39210.4062` |
| `cinch-opencl` | FloatRelaxed (associative f32 sum) | 0.401 | 1.932 | 98.52 | 76.30 | `39210.4062` |
| `cinch-opencl-exact` | FloatExactTree (deterministic binary tree) | 0.507 | 2.213 | 98.50 | 76.33 | `39210.4062` |
| `cinch-metal` | FloatRelaxed (associative f32 sum) | 0.333 | 1.686 | 170.39 | 76.30 | `39210.4062` |
| `cinch-metal-exact` | FloatExactTree (deterministic binary tree) | 0.423 | 1.623 | 170.42 | 76.33 | `39210.4062` |

### Inclusive Scan I32 (100k)

- **Verification**: BIT-EXACT (ee56c044e16a, len=100000)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 wrapping-add inclusive prefix scan | 0.024 | 0.035 | 3.56 | — | `ee56c044e1` |
| `cinch-seq` | I32 wrapping-add inclusive prefix scan | 0.050 | 0.061 | 4.58 | — | `ee56c044e1` |
| `futhark-mc` | I32 wrapping-add inclusive prefix scan | 0.039 | 0.047 | 4.58 | — | `ee56c044e1` |
| `cinch-cpu` | I32 wrapping-add inclusive prefix scan | 0.013 | 0.027 | 4.70 | — | `ee56c044e1` |
| `cinch-ispc` | I32 wrapping-add inclusive prefix scan | 0.305 | 0.336 | 5.23 | — | `ee56c044e1` |
| `futhark-ocl` | I32 wrapping-add inclusive prefix scan | 0.174 | 0.235 | 31.77 | — | `ee56c044e1` |
| `cinch-opencl` | I32 wrapping-add inclusive prefix scan | 0.517 | 0.871 | 23.31 | 0.76 | `ee56c044e1` |
| `cinch-metal` | I32 wrapping-add inclusive prefix scan | 0.509 | 0.429 | 20.75 | 0.77 | `ee56c044e1` |

### Inclusive Scan I32 (1M)

- **Verification**: BIT-EXACT (b02ff1534b64, len=1000000)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 wrapping-add inclusive prefix scan | 0.241 | 0.351 | 17.34 | — | `b02ff1534b` |
| `cinch-seq` | I32 wrapping-add inclusive prefix scan | 0.406 | 0.606 | 21.84 | — | `b02ff1534b` |
| `futhark-mc` | I32 wrapping-add inclusive prefix scan | 0.077 | 0.200 | 18.88 | — | `b02ff1534b` |
| `cinch-cpu` | I32 wrapping-add inclusive prefix scan | 0.120 | 0.525 | 18.52 | — | `b02ff1534b` |
| `cinch-ispc` | I32 wrapping-add inclusive prefix scan | 0.425 | 0.637 | 22.64 | — | `b02ff1534b` |
| `futhark-ocl` | I32 wrapping-add inclusive prefix scan | 0.581 | 0.650 | 40.58 | — | `b02ff1534b` |
| `cinch-opencl` | I32 wrapping-add inclusive prefix scan | 0.664 | 1.074 | 30.00 | 7.64 | `b02ff1534b` |
| `cinch-metal` | I32 wrapping-add inclusive prefix scan | 0.508 | 0.987 | 44.78 | 7.66 | `b02ff1534b` |

### Inclusive Scan I32 (5M)

- **Verification**: BIT-EXACT (274ac995124e, len=5000000)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 wrapping-add inclusive prefix scan | 1.219 | 1.897 | 78.34 | — | `274ac99512` |
| `cinch-seq` | I32 wrapping-add inclusive prefix scan | 1.804 | 2.601 | 98.09 | — | `274ac99512` |
| `futhark-mc` | I32 wrapping-add inclusive prefix scan | 0.228 | 0.843 | 81.08 | — | `274ac99512` |
| `cinch-cpu` | I32 wrapping-add inclusive prefix scan | 0.460 | 1.122 | 79.50 | — | `274ac99512` |
| `cinch-ispc` | I32 wrapping-add inclusive prefix scan | 0.915 | 1.746 | 98.89 | — | `274ac99512` |
| `futhark-ocl` | I32 wrapping-add inclusive prefix scan | 0.985 | 1.786 | 99.09 | — | `274ac99512` |
| `cinch-opencl` | I32 wrapping-add inclusive prefix scan | 1.234 | 2.289 | 61.52 | 38.22 | `274ac99512` |
| `cinch-metal` | I32 wrapping-add inclusive prefix scan | 1.056 | 3.527 | 151.91 | 38.30 | `274ac99512` |

### Stable Compaction I32 (100k)

- **Verification**: BIT-EXACT (9794c0adcc3c, len=37486)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 stable compaction (x > 250) | 0.221 | 0.228 | 3.09 | — | `9794c0adcc` |
| `cinch-seq` | I32 stable compaction (x > 250) | 0.175 | 0.227 | 4.84 | — | `9794c0adcc` |
| `futhark-mc` | I32 stable compaction (x > 250) | 0.064 | 0.072 | 5.80 | — | `9794c0adcc` |
| `cinch-cpu` | I32 stable compaction (x > 250) | 0.034 | 0.044 | 4.20 | — | `9794c0adcc` |
| `cinch-ispc` | I32 stable compaction (x > 250) | 0.358 | 0.375 | 4.73 | — | `9794c0adcc` |
| `futhark-ocl` | I32 stable compaction (x > 250) | 0.328 | 0.465 | 31.62 | — | `9794c0adcc` |
| `cinch-opencl` | I32 stable compaction (x > 250) | 1.154 | 1.401 | 23.12 | 1.29 | `9794c0adcc` |
| `cinch-metal` | I32 stable compaction (x > 250) | 0.766 | 0.791 | 19.53 | 1.29 | `9794c0adcc` |

### Stable Compaction I32 (1M)

- **Verification**: BIT-EXACT (6639d9b383d7, len=375080)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 stable compaction (x > 250) | 2.395 | 2.458 | 14.95 | — | `6639d9b383` |
| `cinch-seq` | I32 stable compaction (x > 250) | 2.084 | 2.167 | 16.34 | — | `6639d9b383` |
| `futhark-mc` | I32 stable compaction (x > 250) | 0.269 | 0.323 | 21.28 | — | `6639d9b383` |
| `cinch-cpu` | I32 stable compaction (x > 250) | 0.272 | 0.645 | 16.59 | — | `6639d9b383` |
| `cinch-ispc` | I32 stable compaction (x > 250) | 0.494 | 0.596 | 16.86 | — | `6639d9b383` |
| `futhark-ocl` | I32 stable compaction (x > 250) | 0.743 | 1.013 | 48.83 | — | `6639d9b383` |
| `cinch-opencl` | I32 stable compaction (x > 250) | 1.497 | 1.623 | 27.56 | 12.87 | `6639d9b383` |
| `cinch-metal` | I32 stable compaction (x > 250) | 1.203 | 1.099 | 31.48 | 12.87 | `6639d9b383` |

### Stable Compaction I32 (5M)

- **Verification**: BIT-EXACT (248fddf67b21, len=1875670)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | I32 stable compaction (x > 250) | 11.707 | 12.010 | 66.42 | — | `248fddf67b` |
| `cinch-seq` | I32 stable compaction (x > 250) | 11.617 | 12.001 | 232.36 | — | `248fddf67b` |
| `futhark-mc` | I32 stable compaction (x > 250) | 1.257 | 1.534 | 72.91 | — | `248fddf67b` |
| `cinch-cpu` | I32 stable compaction (x > 250) | 1.365 | 1.948 | 55.66 | — | `248fddf67b` |
| `cinch-ispc` | I32 stable compaction (x > 250) | 1.743 | 2.641 | 63.16 | — | `248fddf67b` |
| `futhark-ocl` | I32 stable compaction (x > 250) | 1.061 | 1.474 | 74.80 | — | `248fddf67b` |
| `cinch-opencl` | I32 stable compaction (x > 250) | 2.728 | 3.388 | 49.97 | 64.38 | `248fddf67b` |
| `cinch-metal` | I32 stable compaction (x > 250) | 2.351 | 3.183 | 85.09 | 64.38 | `248fddf67b` |

### Histogram U8 Uniform (256k)

- **Verification**: BIT-EXACT (2b62e045fe5e, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (uniform) | 0.050 | 0.055 | 2.52 | — | `2b62e045fe` |
| `cinch-seq` | U32 256-bin histogram (uniform) | 0.103 | 0.104 | 4.03 | — | `2b62e045fe` |
| `futhark-mc` | U32 256-bin histogram (uniform) | 0.064 | 0.059 | 3.06 | — | `2b62e045fe` |
| `cinch-cpu` | U32 256-bin histogram (uniform) | 0.014 | 0.016 | 4.08 | — | `2b62e045fe` |
| `cinch-ispc` | U32 256-bin histogram (uniform) | 0.211 | 0.185 | 4.44 | — | `2b62e045fe` |
| `futhark-ocl` | U32 256-bin histogram (uniform) | 0.288 | 0.302 | 30.64 | — | `2b62e045fe` |
| `cinch-opencl` | U32 256-bin histogram (uniform) | 0.180 | 0.596 | 22.61 | 0.25 | `2b62e045fe` |
| `cinch-metal` | U32 256-bin histogram (uniform) | 0.232 | 0.241 | 18.39 | 0.25 | `2b62e045fe` |

### Histogram U8 Uniform (4M)

- **Verification**: BIT-EXACT (ba51d34c6b6a, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (uniform) | 0.834 | 0.864 | 10.02 | — | `ba51d34c6b` |
| `cinch-seq` | U32 256-bin histogram (uniform) | 1.452 | 1.478 | 18.81 | — | `ba51d34c6b` |
| `futhark-mc` | U32 256-bin histogram (uniform) | 0.130 | 0.208 | 10.58 | — | `ba51d34c6b` |
| `cinch-cpu` | U32 256-bin histogram (uniform) | 0.104 | 0.326 | 11.41 | — | `ba51d34c6b` |
| `cinch-ispc` | U32 256-bin histogram (uniform) | 0.363 | 0.441 | 19.56 | — | `ba51d34c6b` |
| `futhark-ocl` | U32 256-bin histogram (uniform) | 0.496 | 0.365 | 40.33 | — | `ba51d34c6b` |
| `cinch-opencl` | U32 256-bin histogram (uniform) | 0.186 | 0.522 | 26.27 | 4.00 | `ba51d34c6b` |
| `cinch-metal` | U32 256-bin histogram (uniform) | 0.259 | 0.331 | 25.89 | 4.00 | `ba51d34c6b` |

### Histogram U8 Uniform (16M)

- **Verification**: BIT-EXACT (5e9d2f0e6927, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (uniform) | 3.523 | 3.812 | 34.02 | — | `5e9d2f0e69` |
| `cinch-seq` | U32 256-bin histogram (uniform) | 5.860 | 6.048 | 66.81 | — | `5e9d2f0e69` |
| `futhark-mc` | U32 256-bin histogram (uniform) | 0.544 | 0.792 | 34.58 | — | `5e9d2f0e69` |
| `cinch-cpu` | U32 256-bin histogram (uniform) | 0.376 | 0.684 | 35.42 | — | `5e9d2f0e69` |
| `cinch-ispc` | U32 256-bin histogram (uniform) | 1.250 | 1.558 | 67.69 | — | `5e9d2f0e69` |
| `futhark-ocl` | U32 256-bin histogram (uniform) | 0.634 | 0.902 | 71.36 | — | `5e9d2f0e69` |
| `cinch-opencl` | U32 256-bin histogram (uniform) | 0.259 | 0.902 | 38.31 | 16.00 | `5e9d2f0e69` |
| `cinch-metal` | U32 256-bin histogram (uniform) | 0.436 | 0.724 | 50.03 | 16.00 | `5e9d2f0e69` |

### Histogram U8 80%-Hot-Bin (256k)

- **Verification**: BIT-EXACT (7d9c0e44cb46, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (80% hot-bin contention) | 0.436 | 0.450 | 2.78 | — | `7d9c0e44cb` |
| `cinch-seq` | U32 256-bin histogram (80% hot-bin contention) | 0.432 | 0.452 | 3.78 | — | `7d9c0e44cb` |
| `futhark-mc` | U32 256-bin histogram (80% hot-bin contention) | 0.114 | 0.132 | 3.31 | — | `7d9c0e44cb` |
| `cinch-cpu` | U32 256-bin histogram (80% hot-bin contention) | 0.015 | 0.020 | 3.72 | — | `7d9c0e44cb` |
| `cinch-ispc` | U32 256-bin histogram (80% hot-bin contention) | 0.238 | 0.226 | 4.75 | — | `7d9c0e44cb` |
| `futhark-ocl` | U32 256-bin histogram (80% hot-bin contention) | 0.259 | 0.297 | 30.06 | — | `7d9c0e44cb` |
| `cinch-opencl` | U32 256-bin histogram (80% hot-bin contention) | 0.213 | 0.539 | 22.73 | 0.25 | `7d9c0e44cb` |
| `cinch-metal` | U32 256-bin histogram (80% hot-bin contention) | 0.260 | 0.252 | 18.45 | 0.25 | `7d9c0e44cb` |

### Histogram U8 80%-Hot-Bin (4M)

- **Verification**: BIT-EXACT (d61efeb126d9, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (80% hot-bin contention) | 6.889 | 7.002 | 10.02 | — | `d61efeb126` |
| `cinch-seq` | U32 256-bin histogram (80% hot-bin contention) | 6.933 | 7.145 | 18.81 | — | `d61efeb126` |
| `futhark-mc` | U32 256-bin histogram (80% hot-bin contention) | 0.809 | 0.846 | 10.58 | — | `d61efeb126` |
| `cinch-cpu` | U32 256-bin histogram (80% hot-bin contention) | 0.180 | 0.380 | 11.42 | — | `d61efeb126` |
| `cinch-ispc` | U32 256-bin histogram (80% hot-bin contention) | 0.902 | 0.981 | 19.62 | — | `d61efeb126` |
| `futhark-ocl` | U32 256-bin histogram (80% hot-bin contention) | 0.602 | 0.672 | 46.81 | — | `d61efeb126` |
| `cinch-opencl` | U32 256-bin histogram (80% hot-bin contention) | 0.376 | 0.771 | 26.20 | 4.00 | `d61efeb126` |
| `cinch-metal` | U32 256-bin histogram (80% hot-bin contention) | 0.396 | 0.458 | 25.92 | 4.00 | `d61efeb126` |

### Histogram U8 80%-Hot-Bin (16M)

- **Verification**: BIT-EXACT (8cfc8296fd03, len=256)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U32 256-bin histogram (80% hot-bin contention) | 27.561 | 27.992 | 34.02 | — | `8cfc8296fd` |
| `cinch-seq` | U32 256-bin histogram (80% hot-bin contention) | 27.085 | 27.678 | 66.81 | — | `8cfc8296fd` |
| `futhark-mc` | U32 256-bin histogram (80% hot-bin contention) | 2.966 | 2.968 | 34.58 | — | `8cfc8296fd` |
| `cinch-cpu` | U32 256-bin histogram (80% hot-bin contention) | 0.566 | 0.888 | 35.41 | — | `8cfc8296fd` |
| `cinch-ispc` | U32 256-bin histogram (80% hot-bin contention) | 3.372 | 3.658 | 67.59 | — | `8cfc8296fd` |
| `futhark-ocl` | U32 256-bin histogram (80% hot-bin contention) | 0.728 | 1.054 | 78.92 | — | `8cfc8296fd` |
| `cinch-opencl` | U32 256-bin histogram (80% hot-bin contention) | 0.437 | 1.064 | 38.64 | 16.00 | `8cfc8296fd` |
| `cinch-metal` | U32 256-bin histogram (80% hot-bin contention) | 0.522 | 0.776 | 49.98 | 16.00 | `8cfc8296fd` |

### 2D 3x3 Stencil F32 3-step (512x512)

- **Verification**: MATCH (val=131072.0045, max_rel_err=0.00e+00)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.824 | 0.820 | 7.03 | — | `131072.0045` |
| `cinch-seq` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 1.875 | 1.925 | 8.72 | — | `131072.0045` |
| `futhark-mc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.342 | 0.376 | 9.55 | — | `131072.0045` |
| `cinch-cpu` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.036 | 0.085 | 11.28 | — | `131072.0045` |
| `cinch-ispc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.579 | 0.556 | 10.36 | — | `131072.0045` |
| `futhark-ocl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.484 | 0.589 | 33.69 | — | `131072.0045` |
| `cinch-opencl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.250 | 0.693 | 24.56 | 3.00 | `131072.0045` |
| `cinch-metal` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.257 | 0.305 | 21.94 | 3.00 | `131072.0045` |

### 2D 3x3 Stencil F32 3-step (1024x1024)

- **Verification**: MATCH (val=524288.0197, max_rel_err=0.00e+00)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 3.220 | 3.458 | 22.06 | — | `524288.0197` |
| `cinch-seq` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 7.416 | 7.642 | 26.81 | — | `524288.0197` |
| `futhark-mc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.675 | 0.788 | 26.59 | — | `524288.0197` |
| `cinch-cpu` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.173 | 0.311 | 23.27 | — | `524288.0197` |
| `cinch-ispc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.719 | 0.947 | 27.53 | — | `524288.0197` |
| `futhark-ocl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.749 | 0.808 | 51.66 | — | `524288.0197` |
| `cinch-opencl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.219 | 0.665 | 30.55 | 12.00 | `524288.0197` |
| `cinch-metal` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.232 | 0.367 | 33.83 | 12.00 | `524288.0197` |

### 2D 3x3 Stencil F32 3-step (2048x2048)

- **Verification**: MATCH (val=2097152.0669, max_rel_err=0.00e+00)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 12.767 | 13.343 | 82.06 | — | `2097152.0669` |
| `cinch-seq` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 29.125 | 29.366 | 98.81 | — | `2097152.0669` |
| `futhark-mc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 1.910 | 2.389 | 98.59 | — | `2097152.0669` |
| `cinch-cpu` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.647 | 1.086 | 83.28 | — | `2097152.0669` |
| `cinch-ispc` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 1.430 | 2.108 | 99.58 | — | `2097152.0669` |
| `futhark-ocl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 1.122 | 1.508 | 94.20 | — | `2097152.0669` |
| `cinch-opencl` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.279 | 1.069 | 54.38 | 48.00 | `2097152.0669` |
| `cinch-metal` | F32 3x3 Gaussian stencil, EdgeClamp, 3 ping-pong steps | 0.272 | 0.749 | 81.89 | 48.00 | `2097152.0669` |

### Target Pipeline: Many Small Frames (1024x64x64, 3 steps)

- **Verification**: BIT-EXACT (33d8aff5e547, len=262144)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 26.248 | 26.623 | 20.08 | — | `33d8aff5e5` |
| `cinch-seq` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 38.733 | 38.332 | 13.81 | — | `33d8aff5e5` |
| `futhark-mc` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 4.375 | 4.305 | 24.66 | — | `33d8aff5e5` |
| `cinch-cpu` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 1.627 | 1.785 | 22.30 | — | `33d8aff5e5` |
| `cinch-ispc` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 4.622 | 4.663 | 14.67 | — | `33d8aff5e5` |
| `futhark-ocl` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 1.330 | 1.321 | 52.72 | — | `33d8aff5e5` |
| `cinch-opencl` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 0.520 | 0.946 | 27.91 | 13.00 | `33d8aff5e5` |
| `cinch-metal` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 0.441 | 0.565 | 32.89 | 13.00 | `33d8aff5e5` |

### Target Pipeline: Few Large Frames (2x2048x2048, 3 steps)

- **Verification**: BIT-EXACT (eeffc9880009, len=512)

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 51.762 | 52.122 | 34.09 | — | `eeffc98800` |
| `cinch-seq` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 73.325 | 74.373 | 26.81 | — | `eeffc98800` |
| `futhark-mc` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 9.842 | 9.530 | 50.81 | — | `eeffc98800` |
| `cinch-cpu` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 2.032 | 2.125 | 35.28 | — | `eeffc98800` |
| `cinch-ispc` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 7.280 | 8.756 | 35.73 | — | `eeffc98800` |
| `futhark-ocl` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 2.041 | 2.210 | 100.47 | — | `eeffc98800` |
| `cinch-opencl` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 0.595 | 1.001 | 30.38 | 24.00 | `eeffc98800` |
| `cinch-metal` | U8 3-step 3x3 EdgeClamp stencil -> per-frame 256-bin U32 histogram (1 upload, 1 download) | 0.614 | 0.747 | 33.95 | 24.00 | `eeffc98800` |

### CSR SpMV F32 w/ 10% Empty Rows (4096 rows, ~65k nnz)

- **Verification**: MATCH (val=272.6875, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)
- **Dimensions**: `rows=4096,nnz=65536`

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.028 | 0.037 | 3.11 | — | `272.6875` |
| `cinch-seq` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.037 | 0.044 | 3.81 | — | `272.6875` |
| `futhark-mc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.033 | 0.045 | 3.62 | — | `272.6875` |
| `cinch-cpu` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.010 | 0.037 | 4.83 | — | `272.6875` |
| `cinch-cpu-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.023 | 0.032 | 4.28 | — | `272.6875` |
| `cinch-ispc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.167 | 0.182 | 4.31 | — | `272.6875` |
| `futhark-ocl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.167 | 0.215 | 31.78 | — | `272.6875` |
| `cinch-opencl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.179 | 0.982 | 23.06 | 0.55 | `272.6875` |
| `cinch-opencl-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.187 | 0.974 | 23.03 | 0.55 | `272.6875` |
| `cinch-metal` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.189 | 0.187 | 18.98 | 0.55 | `272.6875` |
| `cinch-metal-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.225 | 0.234 | 18.91 | 0.55 | `272.6875` |

### CSR SpMV F32 w/ 10% Empty Rows (32768 rows, ~524k nnz)

- **Verification**: MATCH (val=419.5938, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)
- **Dimensions**: `rows=32768,nnz=524288`

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.229 | 0.274 | 10.81 | — | `419.5938` |
| `cinch-seq` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.259 | 0.347 | 11.75 | — | `419.5938` |
| `futhark-mc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.078 | 0.145 | 11.45 | — | `419.5938` |
| `cinch-cpu` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.033 | 0.117 | 12.17 | — | `419.5938` |
| `cinch-cpu-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.103 | 0.186 | 12.34 | — | `419.5938` |
| `cinch-ispc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.206 | 0.322 | 12.33 | — | `419.5938` |
| `futhark-ocl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.278 | 0.402 | 35.39 | — | `419.5938` |
| `cinch-opencl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.225 | 1.115 | 26.44 | 4.38 | `419.5938` |
| `cinch-opencl-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.222 | 1.075 | 26.48 | 4.38 | `419.5938` |
| `cinch-metal` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.184 | 0.267 | 26.59 | 4.38 | `419.5938` |
| `cinch-metal-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.239 | 0.299 | 26.48 | 4.38 | `419.5938` |

### CSR SpMV F32 w/ 10% Empty Rows (131072 rows, ~2.1M nnz)

- **Verification**: MATCH (val=950.4375, max_rel_err=0.00e+00, FloatExactTree CPU==OpenCL==Metal: BIT-EXACT)
- **Dimensions**: `rows=131072,nnz=2097136`

| Backend | Numerical Contract | Warm Resident (ms) | Transfer-Inclusive (ms) | Peak Host RSS (MB) | Peak Device Mem (MB) | Result |
| :--- | :--- | ---: | ---: | ---: | ---: | ---: |
| `futhark-c` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 1.106 | 1.375 | 37.09 | — | `950.4375` |
| `cinch-seq` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 1.036 | 1.387 | 38.27 | — | `950.4375` |
| `futhark-mc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.146 | 0.397 | 37.59 | — | `950.4375` |
| `cinch-cpu` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.075 | 0.387 | 38.78 | — | `950.4375` |
| `cinch-cpu-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.230 | 0.594 | 38.80 | — | `950.4375` |
| `cinch-ispc` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.264 | 0.580 | 39.17 | — | `950.4375` |
| `futhark-ocl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.387 | 0.788 | 55.75 | — | `950.4375` |
| `cinch-opencl` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.278 | 1.551 | 39.19 | 17.50 | `950.4375` |
| `cinch-opencl-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.361 | 1.406 | 39.25 | 17.50 | `950.4375` |
| `cinch-metal` | F32 CSR SpMV w/ 10% empty rows (FloatRelaxed) | 0.272 | 0.535 | 52.83 | 17.50 | `950.4375` |
| `cinch-metal-exact` | F32 CSR SpMV w/ 10% empty rows (FloatExactTree) | 0.306 | 0.683 | 52.81 | 17.50 | `950.4375` |

