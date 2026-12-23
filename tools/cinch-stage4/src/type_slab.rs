//! Flat Structure-of-Arrays (SoA) `TypeSlab` & thread-local union-find `CellStore`.
//!
//! Zero heap boxes, zero Rc, zero String keys: every type is a dense `u32` (`TypeId`)
//! and every unification variable lives in a reusable thread-local `Vec<u32>` cell array!

pub const NO_TYPE: u32 = u32::MAX;

// ── Type node tags ──────────────────────────────────────────────────────────
pub const TY_PRIM_UNIT: u8 = 0;
pub const TY_PRIM_INT: u8 = 1;
pub const TY_PRIM_FLOAT: u8 = 2;
pub const TY_PRIM_BOOL: u8 = 3;
pub const TY_PRIM_CHAR: u8 = 4;
pub const TY_PRIM_STR: u8 = 5;
pub const TY_PRIM_PTR: u8 = 6;
pub const TY_CON: u8 = 7;      // data_a = declaration index or NO_NODE, data_b = arity
pub const TY_APP: u8 = 8;      // data_a = fn TypeId, data_b = arg TypeId
pub const TY_ARROW: u8 = 9;    // data_a = param TypeId, data_b = ret TypeId, flags = mult|eff
pub const TY_FORALL: u8 = 10;  // data_a = binder count, data_b = body TypeId
pub const TY_TUPLE: u8 = 11;   // data_a = extra_start, data_b = extra_len
pub const TY_LIST: u8 = 12;    // data_a = elem TypeId
pub const TY_RIGID: u8 = 13;   // data_a = hash low (quantified type var)
pub const TY_META: u8 = 14;    // data_a = local cell id in `CellStore`
pub const TY_ANY: u8 = 15;     // dynamic/error recovery hole
pub const TY_PRIM_WIDE: u8 = 16; // low and high machine words

// ── Multiplicity & effect bitflags stored in `TypeSlab.flags` ───────────────
pub const MULT_MANY: u8 = 0;
pub const MULT_ERASED: u8 = 1;
pub const MULT_LINEAR: u8 = 2;
pub const MULT_AFFINE: u8 = 3;

pub const EFF_PURE: u8 = 0;
pub const EFF_IO: u8 = 1 << 2;
pub const EFF_STATE: u8 = 1 << 3;
pub const EFF_EXN: u8 = 1 << 4;
pub const EFF_ALLOC: u8 = 1 << 5;

// ── Pre-interned primitive TypeIds ────────
pub const TID_UNIT: u32 = 0;
pub const TID_INT: u32 = 1;
pub const TID_FLOAT: u32 = 2;
pub const TID_BOOL: u32 = 3;
pub const TID_CHAR: u32 = 4;
pub const TID_STR: u32 = 5;
pub const TID_PTR: u32 = 6;
pub const TID_ANY: u32 = 7;
pub const TID_WIDE: u32 = 8;
// Integer literals can unify with either word type. Retain the
// unsigned carrier on resolved words to select comparisons and division.
pub const TID_UINT: u32 = 9;
pub const TID_BYTES: u32 = 10;
pub const TID_U8: u32 = 11;
pub const PRIMITIVE_COUNT: u32 = TID_U8 + 1;

/// Compact 1-byte machine representation tag lowered from `TypeId` for CoreSlab / IrSlab / AArch64.
pub const CT_UNIT: u8 = 0;
pub const CT_I64: u8 = 1;
pub const CT_F64: u8 = 2;
pub const CT_BOOL: u8 = 3;
pub const CT_PTR: u8 = 4;
pub const CT_CLOSURE: u8 = 5;

pub struct TypeSlab {
    pub tag: Vec<u8>,
    pub flags: Vec<u8>,
    pub data_a: Vec<u32>,
    pub data_b: Vec<u32>,
    pub extra: Vec<u32>,
}

impl TypeSlab {
    /// Quantifiers introduce no runtime arguments. The slab stores a
    /// scheme after its body, so each step follows an earlier node.
    #[inline]
    pub(crate) fn scheme_body(&self, mut ty: u32) -> u32 {
        while self.tag.get(ty as usize) == Some(&TY_FORALL) {
            let body = self.data_b[ty as usize];
            debug_assert!(body < ty);
            ty = body;
        }
        ty
    }

    pub fn with_primitives(cap: usize) -> Self {
        let mut s = Self {
            tag: Vec::with_capacity(cap.max(16)),
            flags: Vec::with_capacity(cap.max(16)),
            data_a: Vec::with_capacity(cap.max(16)),
            data_b: Vec::with_capacity(cap.max(16)),
            extra: Vec::with_capacity(cap / 4),
        };
        for &(t, id_expected) in &[
            (TY_PRIM_UNIT, TID_UNIT),
            (TY_PRIM_INT, TID_INT),
            (TY_PRIM_FLOAT, TID_FLOAT),
            (TY_PRIM_BOOL, TID_BOOL),
            (TY_PRIM_CHAR, TID_CHAR),
            (TY_PRIM_STR, TID_STR),
            (TY_PRIM_PTR, TID_PTR),
            (TY_ANY, TID_ANY),
            (TY_PRIM_WIDE, TID_WIDE),
            (TY_PRIM_INT, TID_UINT),
            (TY_PRIM_PTR, TID_BYTES),
            (TY_PRIM_INT, TID_U8),
        ] {
            let id = s.push(t, 0, 0, 0);
            debug_assert_eq!(id, id_expected);
        }
        s
    }

    #[inline(always)]
    pub fn push(&mut self, tag: u8, flags: u8, data_a: u32, data_b: u32) -> u32 {
        let id = self.tag.len() as u32;
        self.tag.push(tag);
        self.flags.push(flags);
        self.data_a.push(data_a);
        self.data_b.push(data_b);
        id
    }

    #[inline(always)]
    pub fn to_core_rep(&self, tid: u32) -> u8 {
        if tid == NO_TYPE || (tid as usize) >= self.tag.len() {
            return CT_I64;
        }
        match self.tag[tid as usize] {
            TY_PRIM_UNIT => CT_UNIT,
            TY_PRIM_INT | TY_PRIM_CHAR => CT_I64,
            TY_PRIM_FLOAT => CT_F64,
            TY_PRIM_BOOL => CT_BOOL,
            TY_ARROW | TY_FORALL => CT_CLOSURE,
            TY_PRIM_STR | TY_PRIM_PTR | TY_PRIM_WIDE | TY_LIST | TY_TUPLE | TY_CON | TY_APP => CT_PTR,
            _ => CT_I64,
        }
    }
}

// Inferred list literals joined by control flow share a representation.
// Union by size; finalize each producer once after checking the body.
struct LiteralGroup {
    parent: u32,
    size: u32,
    core: Option<u32>,
    bytes_at: Option<u32>,
}

/// Thread-local union-find cell store (mirrors `compiler/cinch/type/syntax.cinch` SoA `CellStore`!).
/// Cleared in O(1) (`Vec::clear`) between function bodies — ZERO heap churn!
pub struct LocalCellStore {
    /// Either `u32::MAX` (unbound root), a `cell_id` (link to parent), or high-bit-set `0x8000_0000 | global_tid`!
    pub parent: Vec<u32>,
    /// Local type nodes created during inference of this single function body.
    pub local_tag: Vec<u8>,
    pub local_a: Vec<u32>,
    pub local_b: Vec<u32>,
    literals: Vec<LiteralGroup>,
}

pub const LINK_RESOLVED_BIT: u32 = 1u32 << 31;
pub const LOCAL_TYPE_BIT: u32 = 1u32 << 30;

impl LocalCellStore {
    pub fn new() -> Self {
        Self {
            parent: Vec::with_capacity(256),
            local_tag: Vec::with_capacity(256),
            local_a: Vec::with_capacity(256),
            local_b: Vec::with_capacity(256),
            literals: Vec::new(),
        }
    }

    #[inline(always)]
    pub fn reset(&mut self) {
        self.parent.clear();
        self.local_tag.clear();
        self.local_a.clear();
        self.local_b.clear();
        self.literals.clear();
    }

    #[inline(always)]
    pub fn fresh_var(&mut self) -> u32 {
        let id = self.parent.len() as u32;
        self.parent.push(u32::MAX);
        LOCAL_TYPE_BIT | self.push_local(TY_META, id, 0)
    }

    #[inline(always)]
    pub fn push_local(&mut self, tag: u8, a: u32, b: u32) -> u32 {
        let id = self.local_tag.len() as u32;
        self.local_tag.push(tag);
        self.local_a.push(a);
        self.local_b.push(b);
        id
    }

    #[inline(always)]
    pub fn mk_arrow(&mut self, param: u32, ret: u32) -> u32 {
        LOCAL_TYPE_BIT | self.push_local(TY_ARROW, param, ret)
    }

    #[inline(always)]
    pub fn mk_app(&mut self, f: u32, a: u32) -> u32 {
        LOCAL_TYPE_BIT | self.push_local(TY_APP, f, a)
    }

    #[inline(always)]
    pub(crate) fn literal_list(&mut self, elem: u32, core: Option<u32>) -> u32 {
        // Until a use fixes the representation, retain the defining literal.
        // Global list types have a zero payload and are never reinterpreted.
        let id = self.literals.len() as u32;
        self.literals.push(LiteralGroup { parent: id, size: 1, core, bytes_at: None });
        LOCAL_TYPE_BIT | self.push_local(TY_LIST, elem, id + 1)
    }

    fn literal_root(&self, origin: u32) -> usize {
        let mut id = origin - 1;
        while self.literals[id as usize].parent != id {
            id = self.literals[id as usize].parent;
        }
        id as usize
    }

    pub(crate) fn join_literals(&mut self, left: u32, right: u32) {
        let mut a = self.literal_root(left);
        if right == 0 {
            self.literals[a].core = None;
            return;
        }
        let mut b = self.literal_root(right);
        if a == b { return; }
        let groups = &mut self.literals;
        if groups[a].size < groups[b].size { std::mem::swap(&mut a, &mut b); }
        groups[b].parent = a as u32;
        groups[a].size += groups[b].size;
        groups[a].bytes_at = groups[a].bytes_at.or(groups[b].bytes_at);
    }

    pub(crate) fn require_bytes(&mut self, origin: u32, token: u32) {
        let root = self.literal_root(origin);
        self.literals[root].bytes_at = Some(token);
    }

    pub(crate) fn finish_literals(&self, tags: &mut [u8]) -> Result<(), u32> {
        for (i, group) in self.literals.iter().enumerate() {
            let root = self.literal_root(i as u32 + 1);
            if let Some(tok) = self.literals[root].bytes_at {
                let node = group.core.ok_or(tok)?;
                tags[node as usize] = crate::core_slab::CORE_BYTES;
            }
        }
        Ok(())
    }

    #[inline]
    pub fn find_cell(&mut self, mut c: u32) -> u32 {
        let mut root = c;
        let mut steps = 0;
        while steps < 64 {
            let p = self.parent[root as usize];
            if p == u32::MAX || (p & LINK_RESOLVED_BIT) != 0 {
                break;
            }
            root = p;
            steps += 1;
        }
        // Path compression
        while c != root {
            let next = self.parent[c as usize];
            if next == u32::MAX || (next & LINK_RESOLVED_BIT) != 0 {
                break;
            }
            self.parent[c as usize] = root;
            c = next;
        }
        root
    }

    /// Resolve a `tid` (either global `TypeSlab` id or `LOCAL_TYPE_BIT | idx`) through union-find.
    #[inline]
    pub fn resolve(&mut self, mut tid: u32) -> u32 {
        let mut hops = 0u32;
        while hops < 65_536 && (tid & LOCAL_TYPE_BIT) != 0 {
            let idx = (tid & !LOCAL_TYPE_BIT) as usize;
            if idx >= self.local_tag.len() || self.local_tag[idx] != TY_META {
                break;
            }
            let c = self.find_cell(self.local_a[idx]);
            let p = self.parent[c as usize];
            if p != u32::MAX && (p & LINK_RESOLVED_BIT) != 0 {
                tid = p & !LINK_RESOLVED_BIT;
                hops += 1;
            } else {
                // Canonical unbound meta cell
                return tid;
            }
        }
        tid
    }

    /// Fast HM unification with union-find path compression (returns false on concrete mismatch).
    pub fn unify(&mut self, global: &TypeSlab, a: u32, b: u32, depth: u32) -> bool {
        assert!(
            depth <= 65_536,
            "stage4 type_slab: unification recursion exceeded 65,536 frames (occurs-check cycle)"
        );
        let ra = self.resolve(a);
        let rb = self.resolve(b);
        if ra == rb || ra == TID_ANY || rb == TID_ANY || ra == NO_TYPE || rb == NO_TYPE {
            return true;
        }

        // Check if either side is an unbound meta cell
        if let Some(ca) = self.as_unbound_cell(ra) {
            self.parent[ca as usize] = LINK_RESOLVED_BIT | rb;
            return true;
        }
        if let Some(cb) = self.as_unbound_cell(rb) {
            self.parent[cb as usize] = LINK_RESOLVED_BIT | ra;
            return true;
        }

        let (ta, a1, a2) = self.inspect(global, ra);
        let (tb, b1, b2) = self.inspect(global, rb);
        if ta == TY_RIGID || tb == TY_RIGID || ta == TY_ANY || tb == TY_ANY {
            return true;
        }
        // A declared list consumer fixes the representation of every alias.
        // List a lowers to TY_APP, while [a] lowers to TY_LIST. Do this before
        // the permissive mismatch path, which otherwise only raises a warning.
        if ta == TY_LIST && a2 != 0 && (tb == TY_APP || (tb == TY_LIST && b2 == 0)) {
            self.join_literals(a2, 0);
        }
        if tb == TY_LIST && b2 != 0 && (ta == TY_APP || (ta == TY_LIST && a2 == 0)) {
            self.join_literals(b2, 0);
        }
        if ta != tb {
            // Allow polymorphic `TForall` / `TCon` instantiation tolerance during Phase 3 fast-path
            return ta == TY_FORALL || tb == TY_FORALL || ta == TY_CON || tb == TY_CON;
        }
        match ta {
            TY_ARROW | TY_APP => {
                self.unify(global, a1, b1, depth + 1) && self.unify(global, a2, b2, depth + 1)
            }
            TY_LIST => self.unify(global, a1, b1, depth + 1),
            TY_CON => a1 == b1 || a1 == u32::MAX || b1 == u32::MAX,
            _ => true,
        }
    }

    #[inline(always)]
    fn as_unbound_cell(&mut self, tid: u32) -> Option<u32> {
        if (tid & LOCAL_TYPE_BIT) == 0 {
            return None;
        }
        let idx = (tid & !LOCAL_TYPE_BIT) as usize;
        if idx < self.local_tag.len() && self.local_tag[idx] == TY_META {
            let root = self.find_cell(self.local_a[idx]);
            if self.parent[root as usize] == u32::MAX {
                return Some(root);
            }
        }
        None
    }

    #[inline(always)]
    pub fn inspect(&self, global: &TypeSlab, tid: u32) -> (u8, u32, u32) {
        if (tid & LOCAL_TYPE_BIT) != 0 {
            let idx = (tid & !LOCAL_TYPE_BIT) as usize;
            if idx < self.local_tag.len() {
                return (self.local_tag[idx], self.local_a[idx], self.local_b[idx]);
            }
            return (TY_ANY, 0, 0);
        }
        let idx = tid as usize;
        if idx < global.tag.len() {
            (global.tag[idx], global.data_a[idx], global.data_b[idx])
        } else {
            (TY_ANY, 0, 0)
        }
    }

    #[inline(always)]
    pub fn core_rep(&mut self, global: &TypeSlab, tid: u32) -> u8 {
        let r = self.resolve(tid);
        if (r & LOCAL_TYPE_BIT) != 0 {
            let idx = (r & !LOCAL_TYPE_BIT) as usize;
            if idx < self.local_tag.len() {
                return match self.local_tag[idx] {
                    TY_PRIM_UNIT => CT_UNIT,
                    TY_PRIM_INT | TY_PRIM_CHAR => CT_I64,
                    TY_PRIM_FLOAT => CT_F64,
                    TY_PRIM_BOOL => CT_BOOL,
                    TY_ARROW | TY_FORALL => CT_CLOSURE,
                    TY_LIST | TY_TUPLE | TY_CON | TY_APP | TY_PRIM_STR | TY_PRIM_PTR | TY_PRIM_WIDE => CT_PTR,
                    _ => CT_I64,
                };
            }
            return CT_I64;
        }
        global.to_core_rep(r)
    }
}

#[test]
fn fresh_cells_can_be_linked_then_resolved_to_a_function() {
    let global = TypeSlab::with_primitives(16);
    let mut cells = LocalCellStore::new();
    let first = cells.fresh_var();
    let second = cells.fresh_var();
    assert_eq!(cells.resolve(first), first);
    assert!(cells.unify(&global, first, second, 0));
    let arrow = cells.mk_arrow(TID_BOOL, TID_INT);
    assert!(cells.unify(&global, second, arrow, 0));
    assert_eq!(cells.resolve(first), arrow);
    assert_eq!(cells.core_rep(&global, first), CT_CLOSURE);
}
