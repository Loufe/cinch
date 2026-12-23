//! Compact Binary `IRSLAB1` Wire Protocol for Streaming `IrSlab` Over Unix Sockets.
//!
//! Eliminates the 197+ MB ASCII `.ll` formatting & re-lexing tax on release builds:
//!   - Header (32 B): magic `"IRSLAB1\0"`, version `1`, `opt_level` (0..3), `emit_kind`
//!     (0=object `.o`, 1=executable, 2=jit_run), `fn_count`, `inst_count`, `rodata_len`,
//!     `entry_fn_idx`.
//!   - Function table (`fn_count * 24 B`): `(def_id, mod_id, name_hash, inst_start, inst_len, arity_vregs)`.
//!   - Instruction stream (`inst_count * 16 B`): `(op, rep, pad, dst, src_a, src_b)`.
//!   - Rodata bytes (`rodata_len B`).

use std::io::{Read, Write};

pub const IRSLAB_MAGIC: &[u8; 8] = b"IRSLAB1\0";
pub const IRSLAB_VERSION: u32 = 1;

pub const EMIT_OBJECT: u8 = 0;
pub const EMIT_EXECUTABLE: u8 = 1;
pub const EMIT_JIT_RUN: u8 = 2;

/// Opcode mirror matching `tools/cinch-stage4/src/ir_slab.rs`.
pub const OP_NOP: u8 = 0;
pub const OP_CONST_I64: u8 = 1;
pub const OP_CONST_F64: u8 = 2;
pub const OP_CONST_STR: u8 = 3;
pub const OP_PARAM: u8 = 4;
pub const OP_MOV: u8 = 5;
pub const OP_ADD: u8 = 6;
pub const OP_SUB: u8 = 7;
pub const OP_MUL: u8 = 8;
pub const OP_DIV: u8 = 9;
pub const OP_MOD: u8 = 10;
pub const OP_NEG: u8 = 11;
pub const OP_CMP_EQ: u8 = 12;
pub const OP_CMP_NE: u8 = 13;
pub const OP_CMP_LT: u8 = 14;
pub const OP_CMP_LE: u8 = 15;
pub const OP_CMP_GT: u8 = 16;
pub const OP_CMP_GE: u8 = 17;
pub const OP_AND: u8 = 18;
pub const OP_OR: u8 = 19;
pub const OP_CALL_DIRECT: u8 = 20;
pub const OP_CALL_INDIRECT: u8 = 21;
pub const OP_ALLOC_OBJ: u8 = 22;
pub const OP_LOAD_FIELD: u8 = 23;
pub const OP_STORE_FIELD: u8 = 24;
pub const OP_RC_DUP: u8 = 25;
pub const OP_RC_DROP: u8 = 26;
pub const OP_BR: u8 = 27;
pub const OP_BR_IF_ZERO: u8 = 28;
pub const OP_LABEL: u8 = 29;
pub const OP_RET: u8 = 30;
pub const OP_GLOBAL_ADDR: u8 = 31;
pub const OP_LOAD_TAG: u8 = 32;
pub const OP_ALLOC_CLOSURE: u8 = 33;
pub const OP_CALL_EXTERN: u8 = 34;
pub const OP_ARG: u8 = 38;
pub const OP_BIT_AND: u8 = 39;
pub const OP_BIT_OR: u8 = 40;
pub const OP_BIT_XOR: u8 = 41;
pub const OP_SHL: u8 = 42;
pub const OP_SHR: u8 = 43;
pub const OP_CMP_ULT: u8 = 44;
pub const OP_CMP_ULE: u8 = 45;
pub const OP_CMP_UGT: u8 = 46;
pub const OP_CMP_UGE: u8 = 47;
pub const OP_UDIV: u8 = 48;
pub const OP_UMOD: u8 = 49;
pub const OP_NOT: u8 = 50;
pub const OP_BNOT: u8 = 51;
pub const OP_CALL_RT: u8 = 52;
pub const OP_CALL_DIRECT_N: u8 = 53;
pub const OP_CALL_INDIRECT_N: u8 = 54;

pub const NO_VREG: u32 = u32::MAX;

#[derive(Clone, Copy, Debug)]
pub struct WireFn {
    pub def_id: u32,
    pub mod_id: u32,
    pub name_hash: u64,
    pub inst_start: u32,
    pub inst_len: u32,
    pub arity: u16,
    pub vreg_count: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct WireInst {
    pub op: u8,
    pub rep: u8,
    pub dst: u32,
    pub src_a: u32,
    pub src_b: u32,
}

#[derive(Clone, Debug)]
pub struct WireModule {
    pub opt_level: u8,
    pub emit_kind: u8,
    pub entry_fn_idx: u32,
    pub fns: Vec<WireFn>,
    pub insts: Vec<WireInst>,
    pub rodata: Vec<u8>,
}

impl WireModule {
    /// Encode to compact binary `IRSLAB1` bytes.
    pub fn encode(&self) -> Vec<u8> {
        let total = 32 + self.fns.len() * 28 + self.insts.len() * 16 + self.rodata.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(IRSLAB_MAGIC);
        out.extend_from_slice(&IRSLAB_VERSION.to_le_bytes());
        out.push(self.opt_level);
        out.push(self.emit_kind);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&(self.fns.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.insts.len() as u32).to_le_bytes());
        out.extend_from_slice(&(self.rodata.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.entry_fn_idx.to_le_bytes());

        for f in &self.fns {
            out.extend_from_slice(&f.def_id.to_le_bytes());
            out.extend_from_slice(&f.mod_id.to_le_bytes());
            out.extend_from_slice(&f.name_hash.to_le_bytes());
            out.extend_from_slice(&f.inst_start.to_le_bytes());
            out.extend_from_slice(&f.inst_len.to_le_bytes());
            out.extend_from_slice(&f.arity.to_le_bytes());
            out.extend_from_slice(&f.vreg_count.to_le_bytes());
        }
        for ins in &self.insts {
            out.push(ins.op);
            out.push(ins.rep);
            out.extend_from_slice(&0u16.to_le_bytes());
            out.extend_from_slice(&ins.dst.to_le_bytes());
            out.extend_from_slice(&ins.src_a.to_le_bytes());
            out.extend_from_slice(&ins.src_b.to_le_bytes());
        }
        out.extend_from_slice(&self.rodata);
        out
    }

    /// Decode from binary `IRSLAB1` bytes.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() < 32 || &bytes[0..8] != IRSLAB_MAGIC {
            return Err("invalid IRSLAB1 magic or truncated header".into());
        }
        let ver = u32::from_le_bytes(bytes[8..12].try_into().unwrap());
        if ver != IRSLAB_VERSION {
            return Err(format!("unsupported IRSLAB1 version {ver}"));
        }
        let opt_level = bytes[12];
        let emit_kind = bytes[13];
        let fn_count = u32::from_le_bytes(bytes[16..20].try_into().unwrap()) as usize;
        let inst_count = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize;
        let rodata_len = u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize;
        let entry_fn_idx = u32::from_le_bytes(bytes[28..32].try_into().unwrap());

        let expected = 32usize
            .checked_add(fn_count.checked_mul(28).ok_or("fn_count overflow")?)
            .and_then(|v| v.checked_add(inst_count.checked_mul(16)?))
            .and_then(|v| v.checked_add(rodata_len))
            .ok_or("IRSLAB1 size overflow")?;
        if bytes.len() < expected {
            return Err(format!("truncated IRSLAB1 payload: {} < {expected}", bytes.len()));
        }

        let mut off = 32usize;
        let mut fns = Vec::with_capacity(fn_count);
        for _ in 0..fn_count {
            fns.push(WireFn {
                def_id: u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap()),
                mod_id: u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap()),
                name_hash: u64::from_le_bytes(bytes[off + 8..off + 16].try_into().unwrap()),
                inst_start: u32::from_le_bytes(bytes[off + 16..off + 20].try_into().unwrap()),
                inst_len: u32::from_le_bytes(bytes[off + 20..off + 24].try_into().unwrap()),
                arity: u16::from_le_bytes(bytes[off + 24..off + 26].try_into().unwrap()),
                vreg_count: u16::from_le_bytes(bytes[off + 26..off + 28].try_into().unwrap()),
            });
            off += 28;
        }
        let mut insts = Vec::with_capacity(inst_count);
        for _ in 0..inst_count {
            insts.push(WireInst {
                op: bytes[off],
                rep: bytes[off + 1],
                dst: u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap()),
                src_a: u32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap()),
                src_b: u32::from_le_bytes(bytes[off + 12..off + 16].try_into().unwrap()),
            });
            off += 16;
        }
        let rodata = bytes[off..off + rodata_len].to_vec();
        Ok(Self {
            opt_level,
            emit_kind,
            entry_fn_idx,
            fns,
            insts,
            rodata,
        })
    }
}

/// Framed message I/O over Unix stream socket: `[u8 tag][u32 len][payload...]`.
pub const REQ_PING: u8 = 1;
pub const REQ_COMPILE_IRSLAB: u8 = 2;
pub const REQ_SHUTDOWN: u8 = 3;

pub const RESP_OK: u8 = 0;
pub const RESP_ERR: u8 = 1;

pub fn write_frame<W: Write>(w: &mut W, tag: u8, payload: &[u8]) -> std::io::Result<()> {
    let mut hdr = [0u8; 5];
    hdr[0] = tag;
    hdr[1..5].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    w.write_all(&hdr)?;
    if !payload.is_empty() {
        w.write_all(payload)?;
    }
    w.flush()
}

pub fn read_frame<R: Read>(r: &mut R) -> std::io::Result<(u8, Vec<u8>)> {
    let mut hdr = [0u8; 5];
    r.read_exact(&mut hdr)?;
    let tag = hdr[0];
    let len = u32::from_le_bytes(hdr[1..5].try_into().unwrap()) as usize;
    let mut payload = vec![0u8; len];
    if len > 0 {
        r.read_exact(&mut payload)?;
    }
    Ok((tag, payload))
}
