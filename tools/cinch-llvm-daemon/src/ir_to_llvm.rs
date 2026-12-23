//! In-Memory `IRSLAB1` -> LLVM IR Stream Lowerer (Zero `.ll` Disk Artifacts!).
//!
//! Feeds decoded binary `IRSLAB1` functions directly into an in-memory byte buffer
//! piped straight into `clang -x ir -O{0..3} -` stdin (or directly into `llvm::IRBuilder`
//! when built with the optional C++ `libLLVM` backend in `cpp/llvm_daemon.cpp`).

use crate::protocol::*;
use std::collections::HashMap;
use std::fmt::Write as _;

/// Lower a `WireModule` into compact, SSA-clean LLVM IR in RAM (ready to pipe directly
/// into `clang -x ir -O2 -` with zero `.ll` files written to disk!).
pub fn lower_wire_module_to_llvm_ir(m: &WireModule) -> String {
    let mut out = String::with_capacity(m.insts.len() * 40 + 512);
    out.push_str("; cinch-llvm-daemon streamed from binary IRSLAB1\n");
    out.push_str("declare ptr @calloc(i64, i64)\n\n");

    let mut def_to_fn: HashMap<u32, usize> = HashMap::with_capacity(m.fns.len() * 2);
    for (idx, f) in m.fns.iter().enumerate() {
        def_to_fn.insert(f.def_id, idx);
    }

    // Forward declarations for all functions in the module
    for (fi, f) in m.fns.iter().enumerate() {
        let _ = write!(out, "define internal fastcc i64 @cinch_fn_{fi}(");
        for a in 0..f.arity {
            if a > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "i64 %arg{a}");
        }
        out.push_str(") {\nentry:\n");

        // Allocate alloca slots for every virtual register (LLVM `mem2reg` promotes all of them
        // into pure SSA registers in microseconds at `-O1`/`-O2`/`-O3`!)
        let nv = f.vreg_count as usize;
        for v in 0..nv {
            let _ = writeln!(out, "  %v{v} = alloca i64, align 8");
        }
        let mut tmp_id = 0usize;
        let mut next_tmp = || {
            let t = tmp_id;
            tmp_id += 1;
            t
        };

        let mut pending_args: Vec<(u32, u32)> = Vec::new();
        let mut block_terminated = false;
        let s0 = f.inst_start as usize;
        let s1 = (s0 + f.inst_len as usize).min(m.insts.len());

        for ins in &m.insts[s0..s1] {
            if ins.op == OP_NOP {
                continue;
            }
            if ins.op == OP_LABEL {
                if !block_terminated {
                    let _ = writeln!(out, "  br label %L{}", ins.dst);
                }
                let _ = writeln!(out, "L{}:", ins.dst);
                block_terminated = false;
                continue;
            }
            if block_terminated {
                // Dead instruction after unconditional `br`/`ret` before next label
                continue;
            }
            match ins.op {
                OP_CONST_I64 | OP_CONST_F64 => {
                    let val = ((ins.src_b as u64) << 32 | (ins.src_a as u64)) as i64;
                    if (ins.dst as usize) < nv {
                        let _ = writeln!(out, "  store i64 {val}, ptr %v{}", ins.dst);
                    }
                }
                OP_PARAM => {
                    if (ins.dst as usize) < nv && (ins.src_a as u16) < f.arity {
                        let _ = writeln!(out, "  store i64 %arg{}, ptr %v{}", ins.src_a, ins.dst);
                    }
                }
                OP_ARG => {
                    pending_args.push((ins.dst, ins.src_a));
                }
                OP_MOV => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let t = next_tmp();
                        let _ = writeln!(out, "  %t{t} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  store i64 %t{t}, ptr %v{}", ins.dst);
                    }
                }
                OP_ADD | OP_SUB | OP_MUL | OP_DIV | OP_MOD | OP_UDIV | OP_UMOD | OP_AND | OP_OR
                | OP_BIT_AND | OP_BIT_OR | OP_BIT_XOR | OP_SHL | OP_SHR => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv && (ins.src_b as usize) < nv {
                        let ta = next_tmp();
                        let tb = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tb} = load i64, ptr %v{}", ins.src_b);
                        let llvm_op = match ins.op {
                            OP_ADD => "add",
                            OP_SUB => "sub",
                            OP_MUL => "mul",
                            OP_DIV => "sdiv",
                            OP_MOD => "srem",
                            OP_UDIV => "udiv",
                            OP_UMOD => "urem",
                            OP_AND | OP_BIT_AND => "and",
                            OP_OR | OP_BIT_OR => "or",
                            OP_BIT_XOR => "xor",
                            OP_SHL => "shl",
                            _ => "lshr",
                        };
                        let _ = writeln!(out, "  %t{tr} = {llvm_op} i64 %t{ta}, %t{tb}");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_NEG => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ta = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tr} = sub i64 0, %t{ta}");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_NOT => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ta = next_tmp();
                        let tc = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tc} = icmp eq i64 %t{ta}, 0");
                        let _ = writeln!(out, "  %t{tr} = zext i1 %t{tc} to i64");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_BNOT => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ta = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tr} = xor i64 %t{ta}, -1");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_CMP_EQ | OP_CMP_NE | OP_CMP_LT | OP_CMP_LE | OP_CMP_GT | OP_CMP_GE
                | OP_CMP_ULT | OP_CMP_ULE | OP_CMP_UGT | OP_CMP_UGE => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv && (ins.src_b as usize) < nv {
                        let ta = next_tmp();
                        let tb = next_tmp();
                        let tc = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tb} = load i64, ptr %v{}", ins.src_b);
                        let pred = match ins.op {
                            OP_CMP_EQ => "eq",
                            OP_CMP_NE => "ne",
                            OP_CMP_LT => "slt",
                            OP_CMP_LE => "sle",
                            OP_CMP_GT => "sgt",
                            OP_CMP_GE => "sge",
                            OP_CMP_ULT => "ult",
                            OP_CMP_ULE => "ule",
                            OP_CMP_UGT => "ugt",
                            _ => "uge",
                        };
                        let _ = writeln!(out, "  %t{tc} = icmp {pred} i64 %t{ta}, %t{tb}");
                        let _ = writeln!(out, "  %t{tr} = zext i1 %t{tc} to i64");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_CALL_DIRECT => {
                    if let Some(&callee_fi) = def_to_fn.get(&ins.src_a) {
                        let arity = m.fns[callee_fi].arity;
                        let mut arg_tmps = Vec::new();
                        if arity == 1 && ins.src_b != NO_VREG && (ins.src_b as usize) < nv {
                            let ta = next_tmp();
                            let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_b);
                            arg_tmps.push(ta);
                        }
                        let tr = next_tmp();
                        let _ = write!(out, "  %t{tr} = call fastcc i64 @cinch_fn_{callee_fi}(");
                        for k in 0..arity as usize {
                            if k > 0 {
                                out.push_str(", ");
                            }
                            if let Some(&t) = arg_tmps.get(k) {
                                let _ = write!(out, "i64 %t{t}");
                            } else {
                                out.push_str("i64 0");
                            }
                        }
                        out.push_str(")\n");
                        if (ins.dst as usize) < nv {
                            let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                        }
                    }
                }
                OP_CALL_DIRECT_N => {
                    pending_args.sort_unstable_by_key(|&(idx, _)| idx);
                    if let Some(&callee_fi) = def_to_fn.get(&ins.src_a) {
                        let arity = m.fns[callee_fi].arity as usize;
                        let mut arg_tmps = vec![None; arity];
                        for &(idx, v) in &pending_args {
                            if (idx as usize) < arity && (v as usize) < nv {
                                let ta = next_tmp();
                                let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{v}");
                                arg_tmps[idx as usize] = Some(ta);
                            }
                        }
                        let tr = next_tmp();
                        let _ = write!(out, "  %t{tr} = call fastcc i64 @cinch_fn_{callee_fi}(");
                        for k in 0..arity {
                            if k > 0 {
                                out.push_str(", ");
                            }
                            if let Some(t) = arg_tmps[k] {
                                let _ = write!(out, "i64 %t{t}");
                            } else {
                                out.push_str("i64 0");
                            }
                        }
                        out.push_str(")\n");
                        if (ins.dst as usize) < nv {
                            let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                        }
                    }
                    pending_args.clear();
                }
                OP_ALLOC_OBJ => {
                    // Heap ADT layout: [tag: i64, field0: i64, ..., field_{n-1}: i64]
                    if (ins.dst as usize) < nv {
                        let words = (ins.src_b as u64) + 1;
                        let tp = next_tmp();
                        let ti = next_tmp();
                        let _ = writeln!(out, "  %t{tp} = call ptr @calloc(i64 {words}, i64 8)");
                        let _ = writeln!(out, "  store i64 {}, ptr %t{tp}", ins.src_a as i64);
                        let _ = writeln!(out, "  %t{ti} = ptrtoint ptr %t{tp} to i64");
                        let _ = writeln!(out, "  store i64 %t{ti}, ptr %v{}", ins.dst);
                    }
                }
                OP_LOAD_TAG => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ti = next_tmp();
                        let tp = next_tmp();
                        let tr = next_tmp();
                        let _ = writeln!(out, "  %t{ti} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tp} = inttoptr i64 %t{ti} to ptr");
                        let _ = writeln!(out, "  %t{tr} = load i64, ptr %t{tp}");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_LOAD_FIELD => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ti = next_tmp();
                        let tp = next_tmp();
                        let tgep = next_tmp();
                        let tr = next_tmp();
                        let fidx = (ins.src_b as u64) + 1;
                        let _ = writeln!(out, "  %t{ti} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tp} = inttoptr i64 %t{ti} to ptr");
                        let _ = writeln!(out, "  %t{tgep} = getelementptr inbounds i64, ptr %t{tp}, i64 {fidx}");
                        let _ = writeln!(out, "  %t{tr} = load i64, ptr %t{tgep}");
                        let _ = writeln!(out, "  store i64 %t{tr}, ptr %v{}", ins.dst);
                    }
                }
                OP_STORE_FIELD => {
                    if (ins.dst as usize) < nv && (ins.src_a as usize) < nv {
                        let ti = next_tmp();
                        let tp = next_tmp();
                        let tgep = next_tmp();
                        let tv = next_tmp();
                        let fidx = (ins.src_b as u64) + 1;
                        let _ = writeln!(out, "  %t{ti} = load i64, ptr %v{}", ins.dst);
                        let _ = writeln!(out, "  %t{tp} = inttoptr i64 %t{ti} to ptr");
                        let _ = writeln!(out, "  %t{tgep} = getelementptr inbounds i64, ptr %t{tp}, i64 {fidx}");
                        let _ = writeln!(out, "  %t{tv} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  store i64 %t{tv}, ptr %t{tgep}");
                    }
                }
                OP_BR => {
                    let _ = writeln!(out, "  br label %L{}", ins.dst);
                    block_terminated = true;
                }
                OP_BR_IF_ZERO => {
                    if (ins.src_a as usize) < nv {
                        let ta = next_tmp();
                        let tc = next_tmp();
                        let fall = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  %t{tc} = icmp eq i64 %t{ta}, 0");
                        let _ = writeln!(out, "  br i1 %t{tc}, label %L{}, label %F{fall}", ins.dst);
                        let _ = writeln!(out, "F{fall}:");
                    }
                }
                OP_RET => {
                    if ins.src_a != NO_VREG && (ins.src_a as usize) < nv {
                        let ta = next_tmp();
                        let _ = writeln!(out, "  %t{ta} = load i64, ptr %v{}", ins.src_a);
                        let _ = writeln!(out, "  ret i64 %t{ta}");
                    } else {
                        out.push_str("  ret i64 0\n");
                    }
                    block_terminated = true;
                }
                _ => {}
            }
        }
        if !block_terminated {
            out.push_str("  ret i64 0\n");
        }
        out.push_str("}\n\n");
    }

    // C `main()` entry wrapper invoking `@cinch_fn_{entry}`
    if (m.entry_fn_idx as usize) < m.fns.len() {
        let entry = m.entry_fn_idx as usize;
        let _ = writeln!(out, "define i32 @main() {{");
        let _ = writeln!(out, "  %r = call fastcc i64 @cinch_fn_{entry}()");
        let _ = writeln!(out, "  %c = trunc i64 %r to i32");
        let _ = writeln!(out, "  ret i32 %c");
        let _ = writeln!(out, "}}");
    }
    out
}
