//! Lower straight-line integer LLVM fragments to ordinary Core operations.
//! Keep narrow values as low bits in a word. Signed instructions explicitly
//! sign-extend their operands. The fragment, including its widths, is the ABI.
mod vector;
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::type_slab::{CT_BOOL, CT_I64};

struct Input<'a> {
    tokens: &'a CpuTokenSlab,
    bytes: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> Input<'a> {
    fn next(&mut self) -> Option<&'a [u8]> {
        if self.pos >= self.end {
            return None;
        }
        let i = self.pos;
        self.pos += 1;
        let start = self.tokens.off[i] as usize;
        self.bytes.get(start..start + self.tokens.len[i] as usize)
    }

    fn expect(&mut self, token: &[u8]) -> Option<()> {
        (self.next()? == token).then_some(())
    }

    fn width(&mut self) -> Option<u32> {
        match self.next()? {
            b"i1" => Some(1),
            b"i8" => Some(8),
            b"i16" => Some(16),
            b"i32" => Some(32),
            b"i64" => Some(64),
            b"i128" => Some(128),
            _ => None,
        }
    }
}

fn literal(c: &mut LocalCoreChunk, value: u64) -> u32 {
    c.push(CORE_LIT_INT, CT_I64, 0, value as u32, (value >> 32) as u32)
}

fn narrow(c: &mut LocalCoreChunk, value: u32, width: u32) -> u32 {
    if width == 64 {
        return value;
    }
    let mask = literal(c, (1u64 << width) - 1);
    c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, value, mask)
}

fn signed(c: &mut LocalCoreChunk, value: u32, width: u32) -> u32 {
    if width == 64 {
        return value;
    }
    let sign = literal(c, 1u64 << (width - 1));
    let biased = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, value, sign);
    c.push(CORE_PRIMOP, CT_I64, PRIM_SUB, biased, sign)
}

fn comparison(pred: &[u8]) -> Option<u16> {
    Some(match pred {
        b"eq" => PRIM_EQ,
        b"ne" => PRIM_NEQ,
        b"ult" => PRIM_ULT,
        b"ule" => PRIM_ULE,
        b"ugt" => PRIM_UGT,
        b"uge" => PRIM_UGE,
        b"slt" => PRIM_LT,
        b"sle" => PRIM_LE,
        b"sgt" => PRIM_GT,
        b"sge" => PRIM_GE,
        _ => return None,
    })
}

struct Fragment<'a> {
    input: Input<'a>,
    arity: u16,
    // LLVM names map to the corresponding local slot, width and binding.
    bindings: Vec<(&'a [u8], u32, u32)>,
}

impl Fragment<'_> {
    fn operand(&mut self, c: &mut LocalCoreChunk, width: u32) -> Option<u32> {
        // Wide intermediates never cross the one-word call ABI.
        if width > 64 {
            return None;
        }
        let token = self.input.next()?;
        if token != b"%" {
            let negative = token == b"-";
            let digits = if negative { self.input.next()? } else { token };
            let n = std::str::from_utf8(digits).ok()?.parse::<u64>().ok()?;
            let value = literal(c, if negative { n.wrapping_neg() } else { n });
            return Some(narrow(c, value, width));
        }
        let name = self.input.next()?;
        if let Some(i) = self.bindings.iter().position(|b| b.0 == name) {
            if self.bindings[i].1 != width {
                return None;
            }
            return Some(c.push(CORE_LOCAL, CT_I64, 0, u32::from(self.arity) + i as u32, 0));
        }
        let slot = std::str::from_utf8(name).ok()?.parse::<u16>().ok()?;
        if slot >= self.arity {
            return None;
        }
        let arg = c.push(CORE_LOCAL, CT_I64, 0, slot.into(), 0);
        Some(narrow(c, arg, width))
    }

    // A wide SSA value uses two word locals, with the anonymous high
    // word immediately before the named low word. Neither needs a box.
    fn pair(&mut self, low: u32, high: u32) -> (u32, u32) {
        self.bindings.push((b"", 64, high));
        (128, low)
    }

    fn wide_operand(&mut self, c: &mut LocalCoreChunk) -> Option<(u32, u32)> {
        let token = self.input.next()?;
        if token != b"%" {
            let negative = token == b"-";
            let digits = if negative { self.input.next()? } else { token };
            let n = std::str::from_utf8(digits).ok()?.parse::<u128>().ok()?;
            let bits = if negative { n.wrapping_neg() } else { n };
            return Some((literal(c, bits as u64), literal(c, (bits >> 64) as u64)));
        }
        let name = self.input.next()?;
        if let Some(slot) = std::str::from_utf8(name)
            .ok()?
            .parse::<u16>()
            .ok()
            .filter(|&s| s < self.arity)
        {
            let arg = c.push(CORE_LOCAL, crate::type_slab::CT_PTR, 0, slot.into(), 0);
            let low = c.push(CORE_PROJ, CT_I64, 0, arg, 0);
            let high = c.push(CORE_PROJ, CT_I64, 0, arg, 1);
            return Some((low, high));
        }
        let i = self
            .bindings
            .iter()
            .position(|b| b.0 == name && b.1 == 128)?;
        let slot = u32::from(self.arity) + i as u32;
        let low = c.push(CORE_LOCAL, CT_I64, 0, slot, 0);
        let high = c.push(CORE_LOCAL, CT_I64, 0, slot - 1, 0);
        Some((low, high))
    }

    fn wide_instruction(&mut self, c: &mut LocalCoreChunk, op: &[u8], pred: &[u8]) -> Option<(u32, u32)> {
        let (lo, hi) = self.wide_operand(c)?;
        match op {
            b"icmp" => {
                self.input.expect(b",")?;
                let (rhs, upper) = self.wide_operand(c)?;
                let code = comparison(pred)?;
                let same = c.push(CORE_PRIMOP, CT_BOOL, PRIM_EQ, hi, upper);
                // Only the high word carries the sign. On ties, compare
                // the low words unsigned even for signed predicates.
                let low_code = match code {
                    PRIM_LT => PRIM_ULT,
                    PRIM_LE => PRIM_ULE,
                    PRIM_GT => PRIM_UGT,
                    PRIM_GE => PRIM_UGE,
                    _ => code,
                };
                let low = c.push(CORE_PRIMOP, CT_BOOL, low_code, lo, rhs);
                let result = match code {
                    PRIM_EQ => c.push(CORE_PRIMOP, CT_BOOL, PRIM_AND, same, low),
                    PRIM_NEQ => {
                        let different = c.push(CORE_PRIMOP, CT_BOOL, PRIM_NOT, same, NO_CORE);
                        c.push(CORE_PRIMOP, CT_BOOL, PRIM_OR, different, low)
                    }
                    _ => {
                        let high = c.push(CORE_PRIMOP, CT_BOOL, code, hi, upper);
                        let (start, count) = c.push_extra(&[same, low, high]);
                        c.push(CORE_IF, CT_BOOL, 0, start, count)
                    }
                };
                Some((1, result))
            }
            b"and" | b"or" | b"xor" => {
                self.input.expect(b",")?;
                let (rhs, upper) = self.wide_operand(c)?;
                let code = match op {
                    b"and" => PRIM_BIT_AND,
                    b"or" => PRIM_BIT_OR,
                    _ => PRIM_BIT_XOR,
                };
                let low = c.push(CORE_PRIMOP, CT_I64, code, lo, rhs);
                let high = c.push(CORE_PRIMOP, CT_I64, code, hi, upper);
                Some(self.pair(low, high))
            }
            b"trunc" => {
                self.input.expect(b"to")?;
                let dest = self.input.width()?;
                if dest > 64 {
                    return None;
                }
                Some((dest, narrow(c, lo, dest)))
            }
            b"lshr" => {
                self.input.expect(b",")?;
                self.input.expect(b"64")?;
                Some(self.pair(hi, literal(c, 0)))
            }
            b"mul" => {
                self.input.expect(b",")?;
                let (rhs, upper) = self.wide_operand(c)?;
                let low = c.push(CORE_PRIMOP, CT_I64, PRIM_MUL, lo, rhs);
                let mut high = c.push(CORE_PRIMOP, CT_I64, PRIM_UMULH, lo, rhs);
                // The high-high term vanishes modulo 2^128.
                for (a, b) in [(hi, rhs), (upper, lo)] {
                    if c.tag[a as usize] == CORE_LOCAL {
                        let slot = c.data_a[a as usize] as usize - self.arity as usize;
                        let binding = self.bindings[slot].2 as usize;
                        if c.tag[binding] == CORE_LIT_INT
                            && c.data_a[binding] == 0
                            && c.data_b[binding] == 0
                        {
                            continue;
                        }
                    }
                    let cross = c.push(CORE_PRIMOP, CT_I64, PRIM_MUL, a, b);
                    high = c.push(CORE_PRIMOP, CT_I64, PRIM_ADD, high, cross);
                }
                Some(self.pair(low, high))
            }
            _ => None,
        }
    }

    // Pointer bindings use width zero, distinct from all integer widths.
    // Only consume pointers introduced by inttoptr or byte addressing.
    fn pointer(&mut self, c: &mut LocalCoreChunk) -> Option<u32> {
        self.input.expect(b"ptr")?;
        self.input.expect(b"%")?;
        let name = self.input.next()?;
        let i = self.bindings.iter().position(|b| b.0 == name && b.1 == 0)?;
        Some(c.push(CORE_LOCAL, CT_I64, 0, u32::from(self.arity) + i as u32, 0))
    }

    fn instruction(&mut self, c: &mut LocalCoreChunk) -> Option<(u32, u32)> {
        let op = self.input.next()?;
        if op == b"inttoptr" {
            self.input.expect(b"i64")?;
            let address = self.operand(c, 64)?;
            self.input.expect(b"to")?;
            self.input.expect(b"ptr")?;
            return Some((0, address));
        }
        if op == b"getelementptr" {
            self.input.expect(b"i8")?;
            self.input.expect(b",")?;
            let base = self.pointer(c)?;
            self.input.expect(b",")?;
            self.input.expect(b"i64")?;
            let offset = self.operand(c, 64)?;
            return Some((0, c.push(CORE_PRIMOP, CT_I64, PRIM_ADD, base, offset)));
        }
        if op == b"bitcast" {
            return self.bitcast(c);
        }
        if op == b"load" {
            let width = self.input.packed_width()?;
            let load = match width {
                8 => PRIM_LOAD_U8,
                16 => PRIM_LOAD_U16,
                32 => PRIM_LOAD_U32,
                64 => PRIM_LOAD_U64,
                _ => return None,
            };
            self.input.expect(b",")?;
            let ptr = self.pointer(c)?;
            self.input.expect(b",")?;
            self.input.expect(b"align")?;
            let align = std::str::from_utf8(self.input.next()?).ok()?.parse::<u32>().ok()?;
            if !align.is_power_of_two() {
                return None;
            }
            return Some((width, c.push(CORE_PRIMOP, CT_I64, load, ptr, NO_CORE)));
        }
        if op == b"select" {
            self.input.expect(b"i1")?;
            let condition = self.operand(c, 1)?;
            self.input.expect(b",")?;
            let width = self.input.width()?;
            let yes = self.operand(c, width)?;
            self.input.expect(b",")?;
            if self.input.width()? != width {
                return None;
            }
            let no = self.operand(c, width)?;
            // Both operands are already bound SSA values or constants.
            let (start, count) = c.push_extra(&[condition, yes, no]);
            let rep = if width == 1 { CT_BOOL } else { CT_I64 };
            return Some((width, c.push(CORE_IF, rep, 0, start, count)));
        }
        if op == b"call" {
            let width = self.input.width()?;
            for token in [b"@".as_slice(), b"llvm", b"."] {
                self.input.expect(token)?;
            }
            let intrinsic = self.input.next()?;
            if !matches!(intrinsic, b"ctpop" | b"cttz" | b"ctlz") { return None; }
            self.input.expect(b".")?;
            if self.input.width()? != width {
                return None;
            }
            self.input.expect(b"(")?;
            if self.input.width()? != width {
                return None;
            }
            let mut value = self.operand(c, width)?;
            if intrinsic != b"ctpop" {
                self.input.expect(b",")?;
                self.input.expect(b"i1")?;
                self.input.expect(b"false")?;
                let mask = literal(c, u64::MAX >> (64 - width));
                if intrinsic == b"cttz" {
                    // (x - 1) & ~x sets exactly the trailing zero bits.
                    let one = literal(c, 1);
                    let below = c.push(CORE_PRIMOP, CT_I64, PRIM_SUB, value, one);
                    let inverted = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, value, mask);
                    value = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, below, inverted);
                } else {
                    // Fill down from the highest bit. Inverting within the
                    // input width also gives the defined result for zero.
                    let mut bits = 1;
                    while bits < width {
                        let slot = u32::from(self.arity) + self.bindings.len() as u32;
                        self.bindings.push((b"", width, value));
                        let x = c.push(CORE_LOCAL, CT_I64, 0, slot, 0);
                        let shift = literal(c, bits.into());
                        let shifted = c.push(CORE_PRIMOP, CT_I64, PRIM_SHR, x, shift);
                        value = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_OR, x, shifted);
                        bits *= 2;
                    }
                    value = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_XOR, value, mask);
                }
            }
            self.input.expect(b")")?;
            // Sum adjacent groups of bits in parallel, doubling their
            // width at each step. Bind intermediates once, as in LLVM SSA.
            let mut bits = 1;
            while bits < width {
                let slot = u32::from(self.arity) + self.bindings.len() as u32;
                self.bindings.push((b"", width, value));
                let x = c.push(CORE_LOCAL, CT_I64, 0, slot, 0);
                let shift = literal(c, bits.into());
                let mask = literal(c, u64::MAX / ((1u64 << bits) + 1));
                let shifted = c.push(CORE_PRIMOP, CT_I64, PRIM_SHR, x, shift);
                let lo = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, x, mask);
                let hi = c.push(CORE_PRIMOP, CT_I64, PRIM_BIT_AND, shifted, mask);
                value = c.push(CORE_PRIMOP, CT_I64, PRIM_ADD, lo, hi);
                bits *= 2;
            }
            return Some((width, value));
        }
        let cmp = op == b"icmp";
        let pred = if cmp { self.input.next()? } else { op };
        if self.input.vector_start() {
            return self.vector_instruction(c, op, pred);
        }
        let width = self.input.width()?;
        if width == 128 {
            return self.wide_instruction(c, op, pred);
        }
        let mut a = self.operand(c, width)?;
        if matches!(op, b"trunc" | b"sext" | b"zext") {
            self.input.expect(b"to")?;
            let dest = self.input.width()?;
            if width == dest || (width > dest) != (op == b"trunc") {
                return None;
            }
            if dest == 128 {
                return (op == b"zext").then(|| self.pair(a, literal(c, 0)));
            }
            if op == b"sext" {
                a = signed(c, a, width);
            }
            return Some((dest, narrow(c, a, dest)));
        }
        self.input.expect(b",")?;
        let mut b = self.operand(c, width)?;
        if cmp {
            let code = comparison(pred)?;
            if pred.starts_with(b"s") {
                a = signed(c, a, width);
                b = signed(c, b, width);
            }
            return Some((1, c.push(CORE_PRIMOP, CT_BOOL, code, a, b)));
        }
        let code = match op {
            b"add" => PRIM_ADD,
            b"sub" => PRIM_SUB,
            b"mul" => PRIM_MUL,
            b"udiv" => PRIM_UDIV,
            b"urem" => PRIM_UMOD,
            b"and" => PRIM_BIT_AND,
            b"or" => PRIM_BIT_OR,
            b"xor" => PRIM_BIT_XOR,
            b"shl" => PRIM_SHL,
            b"lshr" => PRIM_SHR,
            b"ashr" => {
                a = signed(c, a, width);
                PRIM_ASHR
            }
            _ => return None,
        };
        let value = c.push(CORE_PRIMOP, CT_I64, code, a, b);
        Some((width, narrow(c, value, width)))
    }

    fn lower(mut self, c: &mut LocalCoreChunk) -> Option<(u32, u16)> {
        loop {
            match self.input.next()? {
                b"ret" => {
                    let width = self.input.width()?;
                    let mut root = if width == 128 {
                        let (lo, hi) = self.wide_operand(c)?;
                        let (start, count) = c.push_extra(&[lo, hi]);
                        c.push(CORE_TUPLE, crate::type_slab::CT_PTR, 0, start, count)
                    } else { self.operand(c, width)? };
                    self.input.expect(b"}")?;
                    // Pure aliases of a word projection can be returned
                    // directly. Keep the projection visible to the caller.
                    let mut source = root;
                    while c.tag[source as usize] == CORE_LOCAL {
                        let slot = c.data_a[source as usize] as usize;
                        if slot < self.arity as usize {
                            break;
                        }
                        source = self.bindings[slot - self.arity as usize].2;
                    }
                    if c.tag[source as usize] == CORE_PROJ {
                        return Some((source, self.arity));
                    }
                    let locals = self
                        .arity
                        .checked_add(u16::try_from(self.bindings.len()).ok()?)?;
                    for (i, (_, _, rhs)) in self.bindings.into_iter().enumerate().rev() {
                        root = c.push(CORE_LET, CT_I64, self.arity + i as u16, rhs, root);
                    }
                    return Some((root, locals));
                }
                b"%" => {
                    let name = self.input.next()?;
                    self.input.expect(b"=")?;
                    let (width, rhs) = self.instruction(c)?;
                    self.bindings.push((name, width, rhs));
                }
                _ => return None,
            }
        }
    }
}

pub(crate) fn lower(
    c: &mut LocalCoreChunk,
    tokens: &CpuTokenSlab,
    bytes: &[u8],
    decl: usize,
    arity: u16,
) -> Option<(u32, u16)> {
    let span = tokens.decls[decl];
    let mut input = Input {
        tokens,
        bytes,
        pos: span.tok_start as usize,
        end: (span.tok_start + span.tok_len) as usize,
    };
    while input.next()? != b"llvm" {}
    input.expect(b"{")?;
    let start = c.tag.len();
    let extra_start = c.extra.len();
    let result = Fragment {
        input,
        arity,
        bindings: Vec::new(),
    }
    .lower(c);
    // Unsupported fragments must not leave a partial instruction stream.
    if result.is_none() {
        c.extra.truncate(extra_start);
        c.tag.truncate(start);
        c.rep.truncate(start);
        c.aux.truncate(start);
        c.data_a.truncate(start);
        c.data_b.truncate(start);
    }
    result
}
