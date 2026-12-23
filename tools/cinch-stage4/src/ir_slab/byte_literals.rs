use super::*;
use crate::runtime_abi::{RT_BUF_NEW, RT_BUF_PUSH_STR, RT_BUF_PUSH_U8};

impl FnLowerer<'_> {
    // The runtime's length-prefixed constant format is binary-safe. Copy
    // constant runs into a fresh buffer: writes must never alias rodata.
    pub(super) fn lower_bytes(&mut self, start: u32, len: u32, depth: u32) -> u32 {
        self.is_leaf = false;
        let size = self.alloc_vreg();
        self.chunk.emit(IR_CONST_I64, CT_I64, size, len, 0);
        let mut buf = self.buffer_call(RT_BUF_NEW, &[size]);
        let mut i = start as usize;
        let end = i + len as usize;
        while i < end {
            let node = self.core.extra[i];
            if self.core.tag[node as usize] != CORE_LIT_INT {
                let byte = self.lower_node(node, depth + 1, false);
                buf = self.buffer_call(RT_BUF_PUSH_U8, &[buf, byte]);
                i += 1;
                continue;
            }
            let data = &mut self.chunk.rodata;
            let off = data.len().next_multiple_of(8);
            data.resize(off + 8, 0);
            let first = i;
            while i < end {
                let n = self.core.extra[i] as usize;
                if self.core.tag[n] != CORE_LIT_INT {
                    break;
                }
                data.push(self.core.data_a[n] as u8);
                i += 1;
            }
            let count = i - first;
            data[off..off + 8].copy_from_slice(&(count as u64).to_le_bytes());
            data.resize(data.len().next_multiple_of(8), 0);
            let literal = self.alloc_vreg();
            self.chunk
                .emit(IR_CONST_STR, CT_PTR, literal, off as u32, count as u32);
            buf = self.buffer_call(RT_BUF_PUSH_STR, &[buf, literal]);
        }
        buf
    }

    fn buffer_call(&mut self, id: u16, args: &[u32]) -> u32 {
        for (i, &arg) in args.iter().enumerate() {
            self.chunk.emit(IR_ARG, CT_I64, i as u32, arg, NO_VREG);
        }
        let result = self.alloc_vreg();
        self.chunk
            .emit(IR_CALL_RT, CT_PTR, result, id as u32, args.len() as u32);
        result
    }
}
