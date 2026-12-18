//! Packed byte vectors use the same low-word-first representation as
//! integers. A vector of predicates occupies one bit per lane.
use super::*;

impl Input<'_> {
    pub(super) fn vector_start(&self) -> bool {
        let mut look = Input { ..*self };
        look.next() == Some(b"<")
    }

    fn vector(&mut self) -> Option<(u32, u32)> {
        self.expect(b"<")?;
        let lanes = match self.next()? {
            b"8" => 8,
            b"16" => 16,
            _ => return None,
        };
        self.expect(b"x")?;
        let bits = self.width()?;
        self.expect(b">")?;
        matches!(bits, 1 | 8).then_some((lanes, bits))
    }

    pub(super) fn packed_width(&mut self) -> Option<u32> {
        if !self.vector_start() {
            return self.width();
        }
        let (lanes, bits) = self.vector()?;
        Some(lanes * bits)
    }
}

// Compare eight independent bytes. No carry or borrow may propagate
// across a byte boundary. Gather bit 7 of each byte in address order.
fn compare_bytes(c: &mut LocalCoreChunk, code: u16, mut a: u32, mut b: u32) -> u32 {
    let high = literal(c, 0x8080_8080_8080_8080);
    let low = literal(c, 0x7f7f_7f7f_7f7f_7f7f);
    let flags = if matches!(code, PRIM_EQ | PRIM_NEQ) {
        let x = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, a, b);
        let bottom = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, x, low);
        let nonzero = c.push(CORE_PRIMOP, CT_I64, PRIM_ADD, bottom, low);
        c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_OR, nonzero, x)
    } else {
        if matches!(code, PRIM_GT | PRIM_LE | PRIM_UGT | PRIM_ULE) {
            std::mem::swap(&mut a, &mut b);
        }
        // With identical sign bits the guarded subtraction reports a >= b.
        // Otherwise the sign of a decides, reversed for signed comparisons.
        let left = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_OR, a, high);
        let right = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, b, low);
        let diff = c.push(CORE_PRIMOP, CT_I64, PRIM_SUB, left, right);
        let signs = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, a, b);
        let first = if matches!(code, PRIM_LT | PRIM_LE | PRIM_GT | PRIM_GE) {
            b
        } else {
            a
        };
        let change = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, first, diff);
        let select = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, signs, change);
        c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, diff, select)
    };
    let mut bits = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, flags, high);
    if matches!(code, PRIM_EQ | PRIM_LT | PRIM_GT | PRIM_ULT | PRIM_UGT) {
        bits = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, bits, high);
    }
    let gather = literal(c, 0x0002_0408_1020_4081);
    let word = c.push(CORE_PRIMOP, CT_I64, PRIM_MUL, bits, gather);
    let shift = literal(c, 56);
    c.push(CORE_PRIMOP, CT_I64, PRIM_SHR, word, shift)
}

// Spread each predicate bit to the low bit of its own byte. Multiplying
// by 255 fills just those lanes whose predicate was true.
fn expand_mask(c: &mut LocalCoreChunk, mut x: u32) -> u32 {
    for (shift, mask) in [
        (28, 0x0000_000f_0000_000f),
        (14, 0x0003_0003_0003_0003),
        (7, 0x0101_0101_0101_0101),
    ] {
        let amount = literal(c, shift);
        let moved = c.push(CORE_PRIMOP, CT_I64, PRIM_SHL, x, amount);
        let combined = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_OR, x, moved);
        let select = literal(c, mask);
        x = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, combined, select);
    }
    let byte = literal(c, 255);
    c.push(CORE_PRIMOP, CT_I64, PRIM_MUL, x, byte)
}

impl Fragment<'_> {
    fn bytes(&mut self, c: &mut LocalCoreChunk, lanes: u32) -> Option<(u32, u32)> {
        if self.input.pos < self.input.end
            && self.input.tokens.hash[self.input.pos] == crate::parser::fnv1a(b"zeroinitializer")
        {
            self.input.next()?;
            return Some((literal(c, 0), literal(c, 0)));
        }
        if !self.input.vector_start() {
            if lanes == 16 {
                return self.wide_operand(c);
            }
            return Some((self.operand(c, 64)?, NO_CORE));
        }
        self.input.expect(b"<")?;
        let mut words = [0u64; 2];
        for i in 0..lanes {
            if i != 0 {
                self.input.expect(b",")?;
            }
            self.input.expect(b"i8")?;
            let token = self.input.next()?;
            let negative = token == b"-";
            let digits = if negative { self.input.next()? } else { token };
            let n = std::str::from_utf8(digits).ok()?.parse::<u8>().ok()?;
            let value = if negative { n.wrapping_neg() } else { n };
            words[i as usize / 8] |= u64::from(value) << (8 * (i % 8));
        }
        self.input.expect(b">")?;
        Some((literal(c, words[0]), literal(c, words[1])))
    }

    pub(super) fn bitcast(&mut self, c: &mut LocalCoreChunk) -> Option<(u32, u32)> {
        let width = self.input.packed_width()?;
        let value = if width == 128 {
            let (lo, hi) = self.wide_operand(c)?;
            self.pair(lo, hi)
        } else {
            (width, self.operand(c, width)?)
        };
        self.input.expect(b"to")?;
        (self.input.packed_width()? == width).then_some(value)
    }

    pub(super) fn vector_instruction(
        &mut self,
        c: &mut LocalCoreChunk,
        op: &[u8],
        pred: &[u8],
    ) -> Option<(u32, u32)> {
        let (lanes, bits) = self.input.vector()?;
        if bits == 1 && op == b"sext" {
            let mask = self.operand(c, lanes)?;
            self.input.expect(b"to")?;
            if self.input.vector()? != (lanes, 8) {
                return None;
            }
            let bottom = narrow(c, mask, 8);
            let low = expand_mask(c, bottom);
            if lanes == 8 {
                return Some((64, low));
            }
            let shift = literal(c, 8);
            let top = c.push(CORE_PRIMOP, CT_I64, PRIM_SHR, mask, shift);
            return Some(self.pair(low, expand_mask(c, top)));
        }
        if bits == 1 {
            let code = match op {
                b"and" => PRIM_BIT_AND,
                b"or" => PRIM_BIT_OR,
                b"xor" => PRIM_BIT_XOR,
                _ => return None,
            };
            let a = self.operand(c, lanes)?;
            self.input.expect(b",")?;
            let b = self.operand(c, lanes)?;
            return Some((lanes, c.push(CORE_PRIMOP, CT_I64, code, a, b)));
        }
        if op == b"insertelement" {
            // Only lane zero is defined. Poison in the other lanes may
            // take any value, so choose zero until the shuffle.
            self.input.expect(b"poison")?;
            self.input.expect(b",")?;
            self.input.expect(b"i8")?;
            let first = self.operand(c, 8)?;
            self.input.expect(b",")?;
            if !matches!(self.input.width()?, 32 | 64) {
                return None;
            }
            self.input.expect(b"0")?;
            return if lanes == 8 {
                Some((64, first))
            } else {
                Some(self.pair(first, literal(c, 0)))
            };
        }
        let (a, upper_a) = self.bytes(c, lanes)?;
        self.input.expect(b",")?;
        if op == b"shufflevector" {
            if self.input.vector()? != (lanes, 8) {
                return None;
            }
            self.input.expect(b"poison")?;
            self.input.expect(b",")?;
            self.input.expect(b"<")?;
            let count = self.input.next()?;
            if count != (if lanes == 8 { b"8".as_slice() } else { b"16" }) {
                return None;
            }
            for token in [b"x".as_slice(), b"i32", b">", b"zeroinitializer"] {
                self.input.expect(token)?;
            }
            let byte = narrow(c, a, 8);
            let repeat = literal(c, 0x0101_0101_0101_0101);
            let word = c.push(CORE_PRIMOP, CT_I64, PRIM_MUL, byte, repeat);
            return if lanes == 8 {
                Some((64, word))
            } else {
                Some(self.pair(word, word))
            };
        }
        if op == b"extractelement" {
            if !matches!(self.input.width()?, 32 | 64) {
                return None;
            }
            let index = std::str::from_utf8(self.input.next()?)
                .ok()?
                .parse::<u32>()
                .ok()?;
            if index >= lanes {
                return None;
            }
            let word = if index < 8 { a } else { upper_a };
            let shift = literal(c, u64::from(index % 8) * 8);
            let shifted = c.push(CORE_PRIMOP, CT_I64, PRIM_SHR, word, shift);
            return Some((8, narrow(c, shifted, 8)));
        }
        if op != b"icmp" {
            return None;
        }
        let code = comparison(pred)?;
        let (b, upper_b) = self.bytes(c, lanes)?;
        let mut mask = compare_bytes(c, code, a, b);
        if lanes == 16 {
            let upper = compare_bytes(c, code, upper_a, upper_b);
            let shift = literal(c, 8);
            let moved = c.push(CORE_PRIMOP, CT_I64, PRIM_SHL, upper, shift);
            mask = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_OR, mask, moved);
        }
        Some((lanes, mask))
    }
}
