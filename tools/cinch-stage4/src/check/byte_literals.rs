use super::*;

impl BodyChecker<'_> {
    pub(super) fn byte_error(&mut self, tok: u32, message: &'static str) {
        self.chunk
            .byte_literal_error
            .get_or_insert((self.mod_id as u32, tok, message));
    }

    pub(super) fn is_byte_element(&mut self, node: u32, ty: u32) -> bool {
        if self.ast.tag.get(node as usize) == Some(&AST_EXPR_LIT_INT) {
            let tok = self.ast.tok[node as usize] as usize;
            let off = self.tokens.off[tok] as usize;
            return fits_byte(&self.src[off..off + self.tokens.len[tok] as usize]);
        }
        self.cells.resolve(ty) == TID_U8
    }

    pub(super) fn validate_byte_token(&mut self, tok: u32) {
        let off = self.tokens.off[tok as usize] as usize;
        let len = self.tokens.len[tok as usize] as usize;
        if !fits_byte(&self.src[off..off + len]) {
            self.byte_error(tok, "integer literal out of range for U8");
        }
    }

    // Both alternatives of an inferred conditional must use the same layout.
    // A list type with several possible producers cannot be promoted by
    // modifying just one of them. Keep those origins together until a use.
    pub(super) fn join_literal_types(&mut self, left: u32, right: u32) {
        let left = self.cells.resolve(left);
        let right = self.cells.resolve(right);
        if left == right {
            return;
        }
        let (lt, _, a) = self.cells.inspect(&self.hdr.global_types, left);
        let (rt, _, b) = self.cells.inspect(&self.hdr.global_types, right);
        if lt == TY_LIST && rt == TY_LIST && a != 0 && a != b {
            self.cells.join_literals(a, b);
        }
    }

    // A let-bound literal may first acquire its Bytes context at a use.
    // Change the producer, not the consumer: aliases must share one buffer.
    pub(super) fn resolve_byte_literal(&mut self, node: u32, ty: u32) -> u32 {
        let resolved = self.cells.resolve(ty);
        let (tag, _, origin) = self.cells.inspect(&self.hdr.global_types, resolved);
        if tag != TY_LIST {
            return ty;
        }
        let tok = self.ast.tok[node as usize];
        if origin == 0 {
            self.byte_error(tok, "expected Bytes, found a list");
            return ty;
        }
        self.is_leaf = false;
        self.cells.require_bytes(origin, tok);
        TID_BYTES
    }

    pub(super) fn byte_literal(&mut self, start: u32, len: u32, depth: u32) -> (u32, u32) {
        let outer = self.checking_byte_element;
        self.checking_byte_element = true;
        let base = self.scratch.len();
        for i in start..start + len {
            let elem = self.ast.extra[i as usize];
            let (node, _) = self.check_value_as(elem, depth + 1, TID_U8);
            self.scratch.push(node);
        }
        self.checking_byte_element = outer;
        let (offset, count) = self.chunk.push_extra(&self.scratch[base..]);
        self.scratch.truncate(base);
        self.is_leaf = false;
        (
            self.chunk.push(CORE_BYTES, CT_PTR, 0, offset, count),
            TID_BYTES,
        )
    }
}

// Check before narrowing: the general integer parser wraps at 128 bits.
fn fits_byte(raw: &[u8]) -> bool {
    let (digits, radix) = match raw {
        [b'0', b'x' | b'X', rest @ ..] => (rest, 16),
        _ => (raw, 10),
    };
    let mut value = 0u8;
    for &b in digits {
        if b == b'_' {
            continue;
        }
        let Some(digit) = (b as char).to_digit(radix) else {
            return false;
        };
        let Some(next) = value
            .checked_mul(radix as u8)
            .and_then(|n| n.checked_add(digit as u8))
        else {
            return false;
        };
        value = next;
    }
    true
}
#[cfg(test)]
mod tests {
    #[test]
    fn byte_range_is_checked_before_narrowing() {
        for text in ["0", "255", "0xff", "0xF_F"] {
            assert!(super::fits_byte(text.as_bytes()));
        }
        for text in ["256", "0x100", "340282366920938463463374607431768211456"] {
            assert!(!super::fits_byte(text.as_bytes()));
        }
    }
}
