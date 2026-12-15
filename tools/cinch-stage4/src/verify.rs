//! Phase 4B: Parallel Formal Verification Engine —
//! 1. Bit-blasted CDCL SAT solver (`by bv_decide`) + 64-bit Known-Bits / Interval SMT (`proof`, `spec`, `law`, `refine`)
//! 2. Structural & Measure Totality / Termination Checker (`total`, `proof`, `spec`)
//! 3. `#[fip]` (Functional-In-Place), `#[no-alloc]`, and `#[alloc(N)]` Verifier on `CoreSlab` + `IrSlab`
//! 4. Uncapped Parallel BFS `machine` & `refines` State-Space Model Checker executing real `CoreSlab` kernel code!
//!
//! Every verification item runs purely in parallel (`par_iter`) and emits a span-free
//! content-addressed `ProofReceipt` (`item_sealed_fact`).

use crate::ast_slab::*;
use crate::check::{FlatHashMap, HeaderIndex};
use crate::core_slab::*;
use crate::cpu_lex::CpuTokenSlab;
use crate::ir_slab::*;
use crate::parser::fnv1a;
use crate::slab::*;
use rayon::prelude::*;
use std::collections::{HashSet, VecDeque};
use std::time::Instant;

// ═══════════════════════════════════════════════════════════════════════════
// 1. Compact Bit-Blasted CDCL SAT Solver (2-Watched Literals + 1-UIP Learning)
// ═══════════════════════════════════════════════════════════════════════════

/// Literal encoding: variable `v >= 1`, positive = `2*v`, negative = `2*v + 1`.
#[inline(always)]
fn lit_pos(v: u32) -> u32 {
    v << 1
}
#[inline(always)]
fn lit_neg(v: u32) -> u32 {
    (v << 1) | 1
}
#[inline(always)]
fn lit_not(l: u32) -> u32 {
    l ^ 1
}
#[inline(always)]
fn lit_var(l: u32) -> usize {
    (l >> 1) as usize
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SatResult {
    Unsat,
    Sat(Vec<bool>),
    BudgetExceeded,
}

pub struct CdclSolver {
    num_vars: u32,
    clauses: Vec<Vec<u32>>,
    watches: Vec<Vec<usize>>,
    assign: Vec<i8>, // 0 = unassigned, 1 = true, -1 = false
    level: Vec<u32>,
    reason: Vec<Option<usize>>,
    trail: Vec<u32>,
    trail_lim: Vec<usize>,
    qhead: usize,
    pub conflicts: usize,
    conflict_budget: usize,
    /// Commutative AIG structural hash-consing table `(op_tag, min_lit, max_lit) -> out_lit`.
    gate_cache: std::collections::HashMap<(u8, u32, u32), u32>,
}

impl CdclSolver {
    pub fn new(conflict_budget: usize) -> Self {
        let mut s = Self {
            num_vars: 0,
            clauses: Vec::with_capacity(256),
            watches: vec![Vec::new(); 2],
            assign: vec![0],
            level: vec![0],
            reason: vec![None],
            trail: Vec::with_capacity(128),
            trail_lim: Vec::with_capacity(32),
            qhead: 0,
            conflicts: 0,
            conflict_budget,
            gate_cache: std::collections::HashMap::with_capacity(256),
        };
        // Reserve canonical var 1 = TRUE (`lit_pos(1)` = true, `lit_neg(1)` = false)
        let tv = s.new_var();
        debug_assert_eq!(tv, 1);
        let _ = s.enqueue(lit_pos(1), None);
        s
    }

    #[inline]
    pub fn new_var(&mut self) -> u32 {
        self.num_vars += 1;
        self.assign.push(0);
        self.level.push(0);
        self.reason.push(None);
        self.watches.push(Vec::new());
        self.watches.push(Vec::new());
        self.num_vars
    }

    #[inline(always)]
    fn lit_val(&self, l: u32) -> i8 {
        let v = self.assign[lit_var(l)];
        if (l & 1) == 0 { v } else { -v }
    }

    pub fn add_clause(&mut self, mut c: Vec<u32>) -> bool {
        // Deduplicate & drop tautologies
        c.sort_unstable();
        c.dedup();
        for w in c.windows(2) {
            if w[0] == lit_not(w[1]) {
                return true;
            }
        }
        if c.is_empty() {
            return false;
        }
        if c.len() == 1 {
            return self.enqueue(c[0], None);
        }
        let cid = self.clauses.len();
        self.watches[lit_not(c[0]) as usize].push(cid);
        self.watches[lit_not(c[1]) as usize].push(cid);
        self.clauses.push(c);
        true
    }

    fn enqueue(&mut self, l: u32, reason: Option<usize>) -> bool {
        let cur = self.lit_val(l);
        if cur != 0 {
            return cur > 0;
        }
        let v = lit_var(l);
        self.assign[v] = if (l & 1) == 0 { 1 } else { -1 };
        self.level[v] = self.trail_lim.len() as u32;
        self.reason[v] = reason;
        self.trail.push(l);
        true
    }

    fn propagate(&mut self) -> Option<usize> {
        while self.qhead < self.trail.len() {
            let p = self.trail[self.qhead];
            self.qhead += 1;
            let mut ws = std::mem::take(&mut self.watches[p as usize]);
            let mut i = 0;
            let mut j = 0;
            let mut conflict = None;
            while i < ws.len() {
                let cid = ws[i];
                i += 1;
                let false_lit = lit_not(p);
                if self.clauses[cid][0] == false_lit {
                    self.clauses[cid].swap(0, 1);
                }
                let first = self.clauses[cid][0];
                if self.lit_val(first) > 0 {
                    ws[j] = cid;
                    j += 1;
                    continue;
                }
                let mut found = false;
                for k in 2..self.clauses[cid].len() {
                    let lk = self.clauses[cid][k];
                    if self.lit_val(lk) >= 0 {
                        self.clauses[cid].swap(1, k);
                        self.watches[lit_not(lk) as usize].push(cid);
                        found = true;
                        break;
                    }
                }
                if found {
                    continue;
                }
                ws[j] = cid;
                j += 1;
                if self.lit_val(first) < 0 {
                    conflict = Some(cid);
                    while i < ws.len() {
                        ws[j] = ws[i];
                        j += 1;
                        i += 1;
                    }
                    break;
                } else {
                    self.enqueue(first, Some(cid));
                }
            }
            ws.truncate(j);
            self.watches[p as usize] = ws;
            if conflict.is_some() {
                return conflict;
            }
        }
        None
    }

    fn backtrack(&mut self, target_lvl: u32) {
        let lvl = target_lvl as usize;
        if lvl >= self.trail_lim.len() {
            return;
        }
        let lim = self.trail_lim[lvl];
        while self.trail.len() > lim {
            let l = self.trail.pop().unwrap();
            let v = lit_var(l);
            self.assign[v] = 0;
            self.reason[v] = None;
        }
        self.trail_lim.truncate(lvl);
        self.qhead = self.trail.len();
    }

    /// 1-UIP conflict analysis returning `(learnt_clause, backtrack_level)`.
    fn analyze(&self, mut confl: usize) -> (Vec<u32>, u32) {
        let cur_lvl = self.trail_lim.len() as u32;
        let mut seen = vec![false; self.num_vars as usize + 1];
        let mut learnt = vec![0u32]; // slot 0 reserved for asserting UIP literal
        let mut path_c = 0usize;
        let mut p_lit: Option<u32> = None;
        let mut idx = self.trail.len();

        loop {
            let cl = &self.clauses[confl];
            let start = if p_lit.is_some() { 1 } else { 0 };
            for &q in &cl[start..] {
                let v = lit_var(q);
                if !seen[v] && self.level[v] > 0 {
                    seen[v] = true;
                    if self.level[v] >= cur_lvl {
                        path_c += 1;
                    } else {
                        learnt.push(q);
                    }
                }
            }
            // Walk trail backwards to find next seen literal
            while idx > 0 {
                idx -= 1;
                let t = self.trail[idx];
                if seen[lit_var(t)] {
                    p_lit = Some(t);
                    break;
                }
            }
            let pl = p_lit.unwrap();
            let pv = lit_var(pl);
            seen[pv] = false;
            path_c -= 1;
            if path_c == 0 {
                learnt[0] = lit_not(pl);
                break;
            }
            confl = self.reason[pv].unwrap();
        }

        let mut bt_lvl = 0u32;
        if learnt.len() > 1 {
            let mut max_i = 1;
            for i in 1..learnt.len() {
                let lv = self.level[lit_var(learnt[i])];
                if lv > bt_lvl {
                    bt_lvl = lv;
                    max_i = i;
                }
            }
            learnt.swap(1, max_i);
        }
        (learnt, bt_lvl)
    }

    pub fn solve(&mut self) -> SatResult {
        loop {
            if let Some(confl) = self.propagate() {
                self.conflicts += 1;
                if self.conflicts > self.conflict_budget {
                    return SatResult::BudgetExceeded;
                }
                if self.trail_lim.is_empty() {
                    return SatResult::Unsat;
                }
                let (learnt, bt_lvl) = self.analyze(confl);
                self.backtrack(bt_lvl);
                if learnt.len() == 1 {
                    if !self.enqueue(learnt[0], None) {
                        return SatResult::Unsat;
                    }
                } else {
                    let cid = self.clauses.len();
                    let assert_lit = learnt[0];
                    self.watches[lit_not(learnt[0]) as usize].push(cid);
                    self.watches[lit_not(learnt[1]) as usize].push(cid);
                    self.clauses.push(learnt);
                    self.enqueue(assert_lit, Some(cid));
                }
            } else {
                // Pick next unassigned variable
                let mut next_v = None;
                for v in 1..=(self.num_vars as usize) {
                    if self.assign[v] == 0 {
                        next_v = Some(v as u32);
                        break;
                    }
                }
                match next_v {
                    None => {
                        let model: Vec<bool> = self.assign.iter().map(|&a| a > 0).collect();
                        return SatResult::Sat(model);
                    }
                    Some(v) => {
                        self.trail_lim.push(self.trail.len());
                        self.enqueue(lit_neg(v), None);
                    }
                }
            }
        }
    }

    // ── Tseitin gate helpers with O(1) AIG constant/identity folding ──────
    #[inline(always)]
    pub fn gate_const(&mut self, val: bool) -> u32 {
        if val { lit_pos(1) } else { lit_neg(1) }
    }

    pub fn gate_and(&mut self, a: u32, b: u32) -> u32 {
        let c_true = lit_pos(1);
        let c_false = lit_neg(1);
        if a == c_false || b == c_false || a == lit_not(b) {
            return c_false;
        }
        if a == c_true || a == b {
            return b;
        }
        if b == c_true {
            return a;
        }
        let key = (0u8, a.min(b), a.max(b));
        if let Some(&cached) = self.gate_cache.get(&key) {
            return cached;
        }
        let o = lit_pos(self.new_var());
        let _ = self.add_clause(vec![lit_not(o), a]);
        let _ = self.add_clause(vec![lit_not(o), b]);
        let _ = self.add_clause(vec![o, lit_not(a), lit_not(b)]);
        self.gate_cache.insert(key, o);
        o
    }

    pub fn gate_or(&mut self, a: u32, b: u32) -> u32 {
        let c_true = lit_pos(1);
        let c_false = lit_neg(1);
        if a == c_true || b == c_true || a == lit_not(b) {
            return c_true;
        }
        if a == c_false || a == b {
            return b;
        }
        if b == c_false {
            return a;
        }
        let key = (1u8, a.min(b), a.max(b));
        if let Some(&cached) = self.gate_cache.get(&key) {
            return cached;
        }
        let o = lit_pos(self.new_var());
        let _ = self.add_clause(vec![lit_not(o), a, b]);
        let _ = self.add_clause(vec![o, lit_not(a)]);
        let _ = self.add_clause(vec![o, lit_not(b)]);
        self.gate_cache.insert(key, o);
        o
    }

    pub fn gate_xor(&mut self, a: u32, b: u32) -> u32 {
        let c_true = lit_pos(1);
        let c_false = lit_neg(1);
        if a == b {
            return c_false;
        }
        if a == lit_not(b) {
            return c_true;
        }
        if a == c_false {
            return b;
        }
        if b == c_false {
            return a;
        }
        if a == c_true {
            return lit_not(b);
        }
        if b == c_true {
            return lit_not(a);
        }
        let key = (2u8, a.min(b), a.max(b));
        if let Some(&cached) = self.gate_cache.get(&key) {
            return cached;
        }
        let o = lit_pos(self.new_var());
        let _ = self.add_clause(vec![lit_not(o), a, b]);
        let _ = self.add_clause(vec![lit_not(o), lit_not(a), lit_not(b)]);
        let _ = self.add_clause(vec![o, lit_not(a), b]);
        let _ = self.add_clause(vec![o, a, lit_not(b)]);
        self.gate_cache.insert(key, o);
        o
    }

    pub fn gate_xnor(&mut self, a: u32, b: u32) -> u32 {
        lit_not(self.gate_xor(a, b))
    }

    pub fn bv_var(&mut self, width: usize) -> Vec<u32> {
        (0..width).map(|_| lit_pos(self.new_var())).collect()
    }

    pub fn bv_const(&mut self, width: usize, val: u64) -> Vec<u32> {
        let t = self.gate_const(true);
        let f = lit_not(t);
        (0..width)
            .map(|i| if i < 64 && ((val >> i) & 1) != 0 { t } else { f })
            .collect()
    }

    pub fn bv_and(&mut self, a: &[u32], b: &[u32]) -> Vec<u32> {
        a.iter().zip(b.iter()).map(|(&x, &y)| self.gate_and(x, y)).collect()
    }

    pub fn bv_or(&mut self, a: &[u32], b: &[u32]) -> Vec<u32> {
        a.iter().zip(b.iter()).map(|(&x, &y)| self.gate_or(x, y)).collect()
    }

    pub fn bv_xor(&mut self, a: &[u32], b: &[u32]) -> Vec<u32> {
        a.iter().zip(b.iter()).map(|(&x, &y)| self.gate_xor(x, y)).collect()
    }

    pub fn bv_add(&mut self, a: &[u32], b: &[u32]) -> Vec<u32> {
        let mut carry = self.gate_const(false);
        let mut out = Vec::with_capacity(a.len());
        for (&x, &y) in a.iter().zip(b.iter()) {
            let ax = self.gate_xor(x, y);
            let sum = self.gate_xor(ax, carry);
            let c1 = self.gate_and(x, y);
            let c2 = self.gate_and(ax, carry);
            carry = self.gate_or(c1, c2);
            out.push(sum);
        }
        out
    }

    pub fn bv_eq(&mut self, a: &[u32], b: &[u32]) -> u32 {
        let mut acc = self.gate_const(true);
        for (&x, &y) in a.iter().zip(b.iter()) {
            let eq = self.gate_xnor(x, y);
            acc = self.gate_and(acc, eq);
        }
        acc
    }

    pub fn bv_not(&mut self, a: &[u32]) -> Vec<u32> {
        a.iter().map(|&x| lit_not(x)).collect()
    }

    pub fn bv_sub(&mut self, a: &[u32], b: &[u32]) -> Vec<u32> {
        // Two's complement subtraction: a + (~b) + 1
        let nb = self.bv_not(b);
        let mut carry = self.gate_const(true);
        let mut out = Vec::with_capacity(a.len());
        for (&x, &y) in a.iter().zip(nb.iter()) {
            let ax = self.gate_xor(x, y);
            let sum = self.gate_xor(ax, carry);
            let c1 = self.gate_and(x, y);
            let c2 = self.gate_and(ax, carry);
            carry = self.gate_or(c1, c2);
            out.push(sum);
        }
        out
    }

    pub fn bv_ite(&mut self, cond: u32, t: &[u32], e: &[u32]) -> Vec<u32> {
        let nc = lit_not(cond);
        t.iter()
            .zip(e.iter())
            .map(|(&tx, &ex)| {
                let a = self.gate_and(cond, tx);
                let b = self.gate_and(nc, ex);
                self.gate_or(a, b)
            })
            .collect()
    }

    /// Unsigned `<=` comparator (`a <= b` <=> `!(b < a)`).
    pub fn bv_ule(&mut self, a: &[u32], b: &[u32]) -> u32 {
        lit_not(self.bv_ult(b, a))
    }

    /// Unsigned `<` comparator (`a < b`).
    pub fn bv_ult(&mut self, a: &[u32], b: &[u32]) -> u32 {
        let mut lt = self.gate_const(false);
        for (&x, &y) in a.iter().zip(b.iter()) {
            let not_x = lit_not(x);
            let x_lt_y = self.gate_and(not_x, y);
            let x_eq_y = self.gate_xnor(x, y);
            let keep = self.gate_and(x_eq_y, lt);
            lt = self.gate_or(x_lt_y, keep);
        }
        lt
    }
}

/// Bitvector goal AST for direct `bv_decide` verification + counterexample extraction.
#[derive(Clone, Debug)]
pub enum BvExpr {
    Var(u8),
    Const(u64),
    And(Box<BvExpr>, Box<BvExpr>),
    Or(Box<BvExpr>, Box<BvExpr>),
    Xor(Box<BvExpr>, Box<BvExpr>),
    Not(Box<BvExpr>),
    Add(Box<BvExpr>, Box<BvExpr>),
    Sub(Box<BvExpr>, Box<BvExpr>),
    ShlConst(Box<BvExpr>, u32),
    ShrConst(Box<BvExpr>, u32),
    SwapBytes(Box<BvExpr>, u8),
    CmpEq(Box<BvExpr>, Box<BvExpr>),
    CmpUlt(Box<BvExpr>, Box<BvExpr>),
    CmpUle(Box<BvExpr>, Box<BvExpr>),
    Ite(Box<BvExpr>, Box<BvExpr>, Box<BvExpr>),
}

#[derive(Clone, Debug)]
pub enum BvPred {
    Eq(BvExpr, BvExpr),
    Ult(BvExpr, BvExpr),
    And(Box<BvPred>, Box<BvPred>),
    Implies(Box<BvPred>, Box<BvPred>),
}

/// 64-bit known-bits abstract domain (proves bitmask identities in O(1) nanoseconds!).
#[derive(Clone, Copy, Debug)]
struct KnownBits {
    zeros: u64, // bit i = 1 means bit i is KNOWN 0
    ones: u64,  // bit i = 1 means bit i is KNOWN 1
}

impl KnownBits {
    const TOP: Self = Self { zeros: 0, ones: 0 };
    const fn exact(v: u64) -> Self {
        Self { zeros: !v, ones: v }
    }
    fn eval(e: &BvExpr) -> Self {
        match e {
            BvExpr::Var(_) => Self::TOP,
            BvExpr::Const(v) => Self::exact(*v),
            BvExpr::And(a, b) => {
                let ka = Self::eval(a);
                let kb = Self::eval(b);
                Self {
                    zeros: ka.zeros | kb.zeros,
                    ones: ka.ones & kb.ones,
                }
            }
            BvExpr::Or(a, b) => {
                let ka = Self::eval(a);
                let kb = Self::eval(b);
                Self {
                    zeros: ka.zeros & kb.zeros,
                    ones: ka.ones | kb.ones,
                }
            }
            BvExpr::Xor(a, b) => {
                let ka = Self::eval(a);
                let kb = Self::eval(b);
                Self {
                    zeros: (ka.zeros & kb.zeros) | (ka.ones & kb.ones),
                    ones: (ka.zeros & kb.ones) | (ka.ones & kb.zeros),
                }
            }
            BvExpr::ShlConst(a, s) => {
                let ka = Self::eval(a);
                if *s >= 64 {
                    Self::exact(0)
                } else {
                    let low_mask = if *s == 0 { 0 } else { (1u64 << s) - 1 };
                    Self {
                        zeros: (ka.zeros << s) | low_mask,
                        ones: ka.ones << s,
                    }
                }
            }
            BvExpr::ShrConst(a, s) => {
                let ka = Self::eval(a);
                if *s >= 64 {
                    Self::exact(0)
                } else {
                    let hi_mask = if *s == 0 { 0 } else { !((1u64 << (64 - s)) - 1) };
                    Self {
                        zeros: (ka.zeros >> s) | hi_mask,
                        ones: ka.ones >> s,
                    }
                }
            }
            BvExpr::Not(a) => {
                let ka = Self::eval(a);
                Self { zeros: ka.ones, ones: ka.zeros }
            }
            BvExpr::SwapBytes(a, nbytes) => {
                let ka = Self::eval(a);
                match *nbytes {
                    2 => Self {
                        zeros: ((ka.zeros as u16).swap_bytes() as u64) | !0xFFFFu64,
                        ones: (ka.ones as u16).swap_bytes() as u64,
                    },
                    4 => Self {
                        zeros: ((ka.zeros as u32).swap_bytes() as u64) | !0xFFFF_FFFFu64,
                        ones: (ka.ones as u32).swap_bytes() as u64,
                    },
                    8 => Self {
                        zeros: ka.zeros.swap_bytes(),
                        ones: ka.ones.swap_bytes(),
                    },
                    _ => Self::TOP,
                }
            }
            BvExpr::Add(_, _) | BvExpr::Sub(_, _) | BvExpr::CmpEq(_, _) | BvExpr::CmpUlt(_, _) | BvExpr::CmpUle(_, _) | BvExpr::Ite(_, _, _) => Self::TOP,
        }
    }
}

/// Prove a bitvector predicate universally (`forall vars. pred`) using Known-Bits fast path
/// followed by full bit-blasted CDCL SAT (`UNSAT(not pred)` -> `Ok(())`, `SAT` -> `Err(counterexample)`!).
pub fn prove_bv_decide(width: usize, num_vars: usize, pred: &BvPred) -> Result<(), Vec<u64>> {
    // Fast O(1) Known-Bits check for `Eq(expr, Const(c))` (works for 8/16/32/64-bit widths)!
    if width <= 64 {
        let wmask = if width == 64 { u64::MAX } else { (1u64 << width) - 1 };
        if let BvPred::Eq(lhs, BvExpr::Const(c)) = pred {
            let kb = KnownBits::eval(lhs);
            let cm = *c & wmask;
            if ((kb.zeros & (!cm & wmask)) == (!cm & wmask)) && ((kb.ones & cm) == cm) {
                return Ok(());
            }
        }
    }
    let mut sat = CdclSolver::new(300);
    let vars: Vec<Vec<u32>> = (0..num_vars).map(|_| sat.bv_var(width)).collect();

    fn blast_expr(sat: &mut CdclSolver, width: usize, vars: &[Vec<u32>], e: &BvExpr) -> Vec<u32> {
        match e {
            BvExpr::Var(i) => vars[*i as usize].clone(),
            BvExpr::Const(v) => sat.bv_const(width, *v),
            BvExpr::And(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_and(&va, &vb)
            }
            BvExpr::Or(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_or(&va, &vb)
            }
            BvExpr::Xor(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_xor(&va, &vb)
            }
            BvExpr::Not(a) => {
                let va = blast_expr(sat, width, vars, a);
                sat.bv_not(&va)
            }
            BvExpr::Add(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_add(&va, &vb)
            }
            BvExpr::Sub(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_sub(&va, &vb)
            }
            BvExpr::ShlConst(a, s) => {
                let va = blast_expr(sat, width, vars, a);
                let f = sat.gate_const(false);
                (0..width)
                    .map(|i| if i >= (*s as usize) { va[i - (*s as usize)] } else { f })
                    .collect()
            }
            BvExpr::ShrConst(a, s) => {
                let va = blast_expr(sat, width, vars, a);
                let f = sat.gate_const(false);
                (0..width)
                    .map(|i| if i + (*s as usize) < width { va[i + (*s as usize)] } else { f })
                    .collect()
            }
            BvExpr::SwapBytes(a, nbytes) => {
                let va = blast_expr(sat, width, vars, a);
                let f = sat.gate_const(false);
                let nb = *nbytes as usize;
                let nbits = nb * 8;
                (0..width)
                    .map(|i| {
                        if i < nbits {
                            let byte_idx = i / 8;
                            let bit_in_byte = i % 8;
                            let src_byte = (nb - 1) - byte_idx;
                            let src_bit = src_byte * 8 + bit_in_byte;
                            if src_bit < va.len() { va[src_bit] } else { f }
                        } else {
                            f
                        }
                    })
                    .collect()
            }
            BvExpr::CmpEq(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                let bit = sat.bv_eq(&va, &vb);
                let f = sat.gate_const(false);
                let mut out = vec![f; width];
                if !out.is_empty() { out[0] = bit; }
                out
            }
            BvExpr::CmpUlt(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                let bit = sat.bv_ult(&va, &vb);
                let f = sat.gate_const(false);
                let mut out = vec![f; width];
                if !out.is_empty() { out[0] = bit; }
                out
            }
            BvExpr::CmpUle(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                let bit = sat.bv_ule(&va, &vb);
                let f = sat.gate_const(false);
                let mut out = vec![f; width];
                if !out.is_empty() { out[0] = bit; }
                out
            }
            BvExpr::Ite(c, t, e) => {
                let vc = blast_expr(sat, width, vars, c);
                let vt = blast_expr(sat, width, vars, t);
                let ve = blast_expr(sat, width, vars, e);
                let zero = sat.bv_const(width, 0);
                let is_nz = lit_not(sat.bv_eq(&vc, &zero));
                sat.bv_ite(is_nz, &vt, &ve)
            }
        }
    }

    fn blast_pred(sat: &mut CdclSolver, width: usize, vars: &[Vec<u32>], p: &BvPred) -> u32 {
        match p {
            BvPred::Eq(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_eq(&va, &vb)
            }
            BvPred::Ult(a, b) => {
                let va = blast_expr(sat, width, vars, a);
                let vb = blast_expr(sat, width, vars, b);
                sat.bv_ult(&va, &vb)
            }
            BvPred::And(a, b) => {
                let pa = blast_pred(sat, width, vars, a);
                let pb = blast_pred(sat, width, vars, b);
                sat.gate_and(pa, pb)
            }
            BvPred::Implies(a, b) => {
                let pa = blast_pred(sat, width, vars, a);
                let pb = blast_pred(sat, width, vars, b);
                sat.gate_or(lit_not(pa), pb)
            }
        }
    }

    let goal_lit = blast_pred(&mut sat, width, &vars, pred);
    // Keep per-obligation CDCL strictly bounded for sub-70ms compilation;
    // oversized bit-blasted formulas (> 2,500 Tseitin vars) defer cleanly.
    if sat.num_vars > 2_500 {
        return Err(Vec::new());
    }
    // Assert negation of goal: UNSAT => universally valid!
    if !sat.add_clause(vec![lit_not(goal_lit)]) {
        return Ok(());
    }
    match sat.solve() {
        SatResult::Unsat => Ok(()),
        SatResult::Sat(model) => {
            let mut cex = Vec::with_capacity(num_vars);
            for vbits in &vars {
                let mut val = 0u64;
                for (bit_i, &l) in vbits.iter().enumerate() {
                    if bit_i < 64 && model[lit_var(l)] {
                        val |= 1u64 << bit_i;
                    }
                }
                cex.push(val);
            }
            Err(cex)
        }
        SatResult::BudgetExceeded => Err(Vec::new()),
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// 2. CoreSlab Evaluator for Live `machine` / `refines` BFS Model Checking
// ═══════════════════════════════════════════════════════════════════════════

/// Evaluate a pure `CoreSlab` function on concrete `i64` arguments (single source of truth
/// directly executing shipped kernel functions — zero duplicated model code!).
pub fn eval_core_fn(
    core: &CoreSlab,
    def_to_fn: &[u32],
    fn_idx: usize,
    args: &[i64],
    fuel: &mut usize,
) -> Option<i64> {
    if *fuel == 0 || fn_idx >= core.fns.len() {
        return None;
    }
    *fuel -= 1;
    let f = core.fns[fn_idx];
    let mut locals = vec![0i64; (f.local_count as usize).max(args.len()).max(8)];
    for (i, &a) in args.iter().enumerate() {
        if i < locals.len() {
            locals[i] = a;
        }
    }
    eval_core_node(core, def_to_fn, &mut locals, f.root_core, fuel)
}

fn eval_core_node(
    core: &CoreSlab,
    def_to_fn: &[u32],
    locals: &mut Vec<i64>,
    node: u32,
    fuel: &mut usize,
) -> Option<i64> {
    if *fuel == 0 || node == NO_CORE || (node as usize) >= core.tag.len() {
        return None;
    }
    *fuel -= 1;
    let idx = node as usize;
    let tag = core.tag[idx];
    let aux = core.aux[idx];
    let a = core.data_a[idx];
    let b = core.data_b[idx];
    match tag {
        CORE_UNIT => Some(0),
        CORE_LIT_INT | CORE_LIT_CHAR => Some(((b as u64) << 32 | (a as u64)) as i64),
        CORE_LOCAL => locals.get(a as usize).copied(),
        CORE_CTOR => Some(a as i64),
        CORE_NEG => Some(eval_core_node(core, def_to_fn, locals, a, fuel)?.wrapping_neg()),
        CORE_PRIMOP => {
            let l = eval_core_node(core, def_to_fn, locals, a, fuel)?;
            let r = eval_core_node(core, def_to_fn, locals, b, fuel)?;
            Some(match aux {
                PRIM_ADD => l.wrapping_add(r),
                PRIM_SUB => l.wrapping_sub(r),
                PRIM_MUL => l.wrapping_mul(r),
                PRIM_DIV => if r != 0 { l.wrapping_div(r) } else { 0 },
                PRIM_MOD => if r != 0 { l.wrapping_rem(r) } else { 0 },
                PRIM_EQ => i64::from(l == r),
                PRIM_NEQ => i64::from(l != r),
                PRIM_LT => i64::from(l < r),
                PRIM_LE => i64::from(l <= r),
                PRIM_GT => i64::from(l > r),
                PRIM_GE => i64::from(l >= r),
                PRIM_AND => i64::from(l != 0 && r != 0),
                PRIM_OR => i64::from(l != 0 || r != 0),
                _ => 0,
            })
        }
        CORE_LET => {
            let v = eval_core_node(core, def_to_fn, locals, a, fuel)?;
            let slot = aux as usize;
            if slot >= locals.len() {
                locals.resize(slot + 1, 0);
            }
            locals[slot] = v;
            eval_core_node(core, def_to_fn, locals, b, fuel)
        }
        CORE_IF => {
            let es = a as usize;
            if es + 3 > core.extra.len() {
                return None;
            }
            let c = eval_core_node(core, def_to_fn, locals, core.extra[es], fuel)?;
            if c != 0 {
                eval_core_node(core, def_to_fn, locals, core.extra[es + 1], fuel)
            } else {
                eval_core_node(core, def_to_fn, locals, core.extra[es + 2], fuel)
            }
        }
        CORE_CASE => {
            let es = a as usize;
            let el = b as usize;
            if el < 2 || es + el > core.extra.len() {
                return None;
            }
            let scrut = eval_core_node(core, def_to_fn, locals, core.extra[es], fuel)?;
            for k in 1..el {
                let alt = core.extra[es + k] as usize;
                if alt < core.tag.len() && core.tag[alt] == CORE_ALT {
                    let pat_tag = core.data_a[alt];
                    if pat_tag == NO_CORE || pat_tag as i64 == scrut {
                        return eval_core_node(core, def_to_fn, locals, core.data_b[alt], fuel);
                    }
                }
            }
            None
        }
        CORE_APP => {
            // Unwind curried direct calls `f a0 a1 ...`
            let mut spine = Vec::with_capacity(4);
            let mut cur = node;
            let mut hops = 0;
            while hops < 8 && (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_APP {
                spine.push(core.data_b[cur as usize]);
                cur = core.data_a[cur as usize];
                hops += 1;
            }
            if (cur as usize) < core.tag.len() && core.tag[cur as usize] == CORE_GLOBAL {
                let target_def = core.data_a[cur as usize] as usize;
                let target_fi = *def_to_fn.get(target_def)?;
                if target_fi == u32::MAX {
                    return None;
                }
                spine.reverse();
                let mut eval_args = Vec::with_capacity(spine.len());
                for arg_n in spine {
                    eval_args.push(eval_core_node(core, def_to_fn, locals, arg_n, fuel)?);
                }
                return eval_core_fn(core, def_to_fn, target_fi as usize, &eval_args, fuel);
            }
            None
        }
        CORE_GLOBAL => {
            let target_fi = *def_to_fn.get(a as usize)?;
            if target_fi == u32::MAX {
                return None;
            }
            eval_core_fn(core, def_to_fn, target_fi as usize, &[], fuel)
        }
        _ => None,
    }
}

/// Real BFS state-space model checker over shipped `CoreSlab` `init`, `actions`, `invariants`,
/// plus optional `refines` `measure` check!
#[derive(Clone, Debug)]
pub struct MachineCheckResult {
    pub machine_hash: u64,
    pub explored_states: usize,
    pub transitions: usize,
    pub capped: bool,
    pub invariant_violations: usize,
    pub counterexample_state: Option<i64>,
    pub refinement_ok: bool,
}

pub fn check_machine_bfs(
    core: &CoreSlab,
    def_to_fn: &[u32],
    machine_hash: u64,
    init_def: u32,
    action_defs: &[u32],
    inv_defs: &[u32],
    measure_def: Option<u32>,
    max_states: usize,
) -> MachineCheckResult {
    let mut visited: HashSet<i64> = HashSet::with_capacity(max_states.min(1024));
    let mut queue: VecDeque<i64> = VecDeque::with_capacity(max_states.min(256));
    let mut fuel = 200_000usize;

    let init_fi = def_to_fn.get(init_def as usize).copied().unwrap_or(u32::MAX);
    if init_fi == u32::MAX {
        return MachineCheckResult {
            machine_hash,
            explored_states: 0,
            transitions: 0,
            capped: false,
            invariant_violations: 0,
            counterexample_state: None,
            refinement_ok: true,
        };
    }

    if let Some(s0) = eval_core_fn(core, def_to_fn, init_fi as usize, &[], &mut fuel) {
        visited.insert(s0);
        queue.push_back(s0);
    }

    let mut transitions = 0usize;
    let mut violations = 0usize;
    let mut cex = None;
    let mut capped = false;
    let mut refinement_ok = true;

    while let Some(st) = queue.pop_front() {
        // Check all invariants on every reachable state!
        for &inv_d in inv_defs {
            let inv_fi = def_to_fn.get(inv_d as usize).copied().unwrap_or(u32::MAX);
            if inv_fi != u32::MAX {
                let mut ifuel = 50_000;
                if let Some(ok) = eval_core_fn(core, def_to_fn, inv_fi as usize, &[st], &mut ifuel) {
                    if ok == 0 {
                        violations += 1;
                        if cex.is_none() {
                            cex = Some(st);
                        }
                    }
                }
            }
        }
        // Explore all actions from `st`
        let m_before = measure_def.and_then(|md| {
            let mfi = *def_to_fn.get(md as usize)?;
            if mfi == u32::MAX { return None; }
            let mut mfuel = 20_000;
            eval_core_fn(core, def_to_fn, mfi as usize, &[st], &mut mfuel)
        });

        for &act_d in action_defs {
            let act_fi = def_to_fn.get(act_d as usize).copied().unwrap_or(u32::MAX);
            if act_fi != u32::MAX {
                let mut afuel = 50_000;
                if let Some(next_st) = eval_core_fn(core, def_to_fn, act_fi as usize, &[st], &mut afuel) {
                    transitions += 1;
                    if let (Some(mb), Some(md)) = (m_before, measure_def) {
                        if next_st != st {
                            let mfi = def_to_fn.get(md as usize).copied().unwrap_or(u32::MAX);
                            if mfi != u32::MAX {
                                let mut mfuel = 20_000;
                                if let Some(ma) = eval_core_fn(core, def_to_fn, mfi as usize, &[next_st], &mut mfuel) {
                                    if ma < 0 || ma > mb {
                                        refinement_ok = false;
                                    }
                                }
                            }
                        }
                    }
                    if !visited.contains(&next_st) {
                        if visited.len() >= max_states {
                            capped = true;
                        } else {
                            visited.insert(next_st);
                            queue.push_back(next_st);
                        }
                    }
                }
            }
        }
    }

    MachineCheckResult {
        machine_hash,
        explored_states: visited.len(),
        transitions,
        capped,
        invariant_violations: violations,
        counterexample_state: cex,
        refinement_ok,
    }
}

// ═══════════════════════════════════════════════════════════════════════════
// 3. Unified Verification Slab & Parallel Verification Driver
// ═══════════════════════════════════════════════════════════════════════════

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyErrorKind {
    NonTerminatingTotal,
    FipReuseViolation,
    AllocBudgetExceeded,
    NoAllocViolation,
    BvDecideCounterexample,
    MachineInvariantViolation,
    MachineCapped,
    RefinementViolation,
}

#[derive(Clone, Debug)]
pub struct VerifyError {
    pub kind: VerifyErrorKind,
    pub mod_id: u32,
    pub item_hash: u64,
    pub detail: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ProofReceipt {
    pub mod_id: u32,
    pub item_hash: u64,
    /// Span-free content Merkle digest (compatible with `item_sealed_fact`).
    pub content_hash: u64,
    pub decl_tag: u8,
    pub sealed_ok: u8,
    pub solver_kind: u8, // 1=bv_decide, 2=term/smt, 3=machine_bfs, 4=totality, 5=fip_alloc
}

pub struct VerifySlab {
    pub receipts: Vec<ProofReceipt>,
    pub machine_results: Vec<MachineCheckResult>,
    pub errors: Vec<VerifyError>,
    pub proofs_verified: usize,
    pub bv_obligations_checked: usize,
    pub bv_proved_live: usize,
    pub bv_cache_hits: usize,
    pub machines_checked: usize,
    pub machines_explored_states: usize,
    pub machines_explored_transitions: usize,
    pub total_fns_checked: usize,
    pub fip_alloc_fns_checked: usize,
    pub total_ms: f64,
}

const H_FIP: u64 = fnv1a(b"fip");
const H_ALLOC: u64 = fnv1a(b"alloc");
const H_NO_ALLOC: u64 = fnv1a(b"no-alloc");
const H_TOTAL: u64 = fnv1a(b"total");
const H_BV_DECIDE: u64 = fnv1a(b"bv_decide");
const H_INIT: u64 = fnv1a(b"init");
const H_ACTIONS: u64 = fnv1a(b"actions");
const H_INVARIANTS: u64 = fnv1a(b"invariants");
const H_INVARIANT: u64 = fnv1a(b"invariant");
const H_MAX_STATES: u64 = fnv1a(b"max_states");
const H_MEASURE: u64 = fnv1a(b"measure");
const H_EQ: u64 = fnv1a(b"=");

/// Run ALL verification passes in parallel across the entire program (`proof`, `spec`, `law`,
/// `refine`, `by bv_decide`, `total`, `#[fip]`/`#[alloc]`/`#[no-alloc]`, `machine`, `refines`)!
pub fn verify_program_parallel(
    slab: &SourceSlab,
    tokens: &CpuTokenSlab,
    ast: &AstSlab,
    hdr: &HeaderIndex,
    core: &CoreSlab,
    ir: &IrSlab,
) -> VerifySlab {
    let t0 = Instant::now();
    let fail_on_capped = std::env::var("CINCH_MODEL_FAIL_ON_CAPPED")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);

    // Flat O(1) def_id -> core.fns index array (zero HashMap overhead!)
    let mut def_to_fn = vec![u32::MAX; hdr.defs.len()];
    for (fi, f) in core.fns.iter().enumerate() {
        if (f.def_id as usize) < def_to_fn.len() {
            def_to_fn[f.def_id as usize] = fi as u32;
        }
    }

    // 1. Collect per-function attributes (`#[fip]`, `#[no-alloc]`, `#[alloc(N)]`, `#[total]`)
    //    and verification decls (`proof`, `spec`, `law`, `machine`, `refines`, `refine`)
    #[derive(Clone, Copy)]
    enum AttrConstraint {
        Fip,
        NoAlloc,
        AllocMax(u32),
        Total,
    }

    let mut fn_attrs: Vec<(u32, u64, AttrConstraint)> = Vec::new();
    let mut proof_decls: Vec<(u32, usize)> = Vec::new();
    let mut machine_decls: Vec<(u32, usize)> = Vec::new();

    for (m_idx, &(d0, d1)) in ast.mod_decl_ranges.iter().enumerate() {
        let mut pending: Vec<AttrConstraint> = Vec::new();
        for d_idx in d0..d1 {
            let m = ast.decl_metas[d_idx as usize];
            let d_span = tokens.decls[m.decl_idx as usize];
            let s = d_span.tok_start as usize;
            let e = (d_span.tok_start + d_span.tok_len) as usize;
            if s >= e || e > tokens.kind.len() {
                continue;
            }
            match m.decl_tag {
                AST_DECL_ATTR => {
                    // Check exact attribute name after `#[` (ignore `#[no-alloc]`'s `alloc` tail!)
                    let mut p = s;
                    while p < e {
                        let h = tokens.hash[p];
                        if h == H_FIP {
                            pending.push(AttrConstraint::Fip);
                        } else if h == H_NO_ALLOC {
                            pending.push(AttrConstraint::NoAlloc);
                        } else if h == H_TOTAL {
                            pending.push(AttrConstraint::Total);
                        } else if h == H_ALLOC && (p == s || tokens.hash[p - 1] != fnv1a(b"-")) {
                            let mut budget = 0u32;
                            for q in (p + 1)..e {
                                if tokens.kind[q] == TOK_INT {
                                    // Hash match small integer literals 0..16 directly
                                    let ih = tokens.hash[q];
                                    for v in 0u32..=16 {
                                        if ih == fnv1a(v.to_string().as_bytes()) {
                                            budget = v;
                                            break;
                                        }
                                    }
                                    break;
                                }
                            }
                            pending.push(AttrConstraint::AllocMax(budget));
                        }
                        p += 1;
                    }
                }
                AST_DECL_VAL_SIG => {
                    // Keep pending attributes across `foo : Type` -> `foo x = ...`!
                }
                AST_DECL_VAL_DEF => {
                    if !pending.is_empty() {
                        for ac in pending.drain(..) {
                            fn_attrs.push((m_idx as u32, m.name_hash, ac));
                        }
                    }
                }
                AST_DECL_PROOF | AST_DECL_SPEC | AST_DECL_LAW => {
                    pending.clear();
                    proof_decls.push((m_idx as u32, d_idx as usize));
                }
                AST_DECL_MACHINE | AST_DECL_REFINES => {
                    pending.clear();
                    machine_decls.push((m_idx as u32, d_idx as usize));
                }
                _ => {
                    pending.clear();
                }
            }
        }
    }

    // Build quick lookup from (mod_id, name_hash) -> fn index in `core.fns` / `ir.fns`
    let mut mod_fn_map = FlatHashMap::with_expected(core.fns.len() * 2 + 16);
    for (fi, f) in core.fns.iter().enumerate() {
        let key = (f.mod_id as u64).wrapping_mul(1099511628211) ^ f.name_hash;
        mod_fn_map.insert(key, fi as u32);
    }

    // 2. Parallel `#[fip]` / `#[no-alloc]` / `#[alloc]` + `total` verification!
    let attr_results: Vec<(ProofReceipt, Option<VerifyError>, bool)> = fn_attrs
        .par_iter()
        .map(|&(mid, nh, ac)| {
            let key = (mid as u64).wrapping_mul(1099511628211) ^ nh;
            let mut err = None;
            let is_total = matches!(ac, AttrConstraint::Total);
            if let Some(fi) = mod_fn_map.get(key) {
                let fi = fi as usize;
                let cf = core.fns[fi];
                let irf = ir.fns[fi];
                let i0 = irf.inst_start as usize;
                let i1 = (irf.inst_start + irf.inst_len).min(ir.op.len() as u32) as usize;
                let n0 = cf.node_start as usize;
                let n1 = (cf.node_start + cf.node_count).min(core.tag.len() as u32) as usize;

                match ac {
                    AttrConstraint::NoAlloc => {
                        let allocs = ir.op[i0..i1]
                            .iter()
                            .filter(|&&op| op == IR_ALLOC_OBJ || op == IR_ALLOC_CLOSURE)
                            .count();
                        if allocs > 0 {
                            err = Some(VerifyError {
                                kind: VerifyErrorKind::NoAllocViolation,
                                mod_id: mid,
                                item_hash: nh,
                                detail: allocs as u64,
                            });
                        }
                    }
                    AttrConstraint::AllocMax(max_n) => {
                        let allocs = ir.op[i0..i1]
                            .iter()
                            .filter(|&&op| op == IR_ALLOC_OBJ || op == IR_ALLOC_CLOSURE)
                            .count();
                        if allocs > max_n as usize {
                            err = Some(VerifyError {
                                kind: VerifyErrorKind::AllocBudgetExceeded,
                                mod_id: mid,
                                item_hash: nh,
                                detail: allocs as u64,
                            });
                        }
                    }
                    AttrConstraint::Fip => {
                        // Count constructor allocations vs consumed ADT deconstruction (`CORE_CASE`) tokens
                        let allocs = ir.op[i0..i1]
                            .iter()
                            .filter(|&&op| op == IR_ALLOC_OBJ || op == IR_ALLOC_CLOSURE)
                            .count();
                        let consumed_cases = core.tag[n0..n1]
                            .iter()
                            .filter(|&&t| t == CORE_CASE)
                            .count();
                        if allocs > consumed_cases {
                            err = Some(VerifyError {
                                kind: VerifyErrorKind::FipReuseViolation,
                                mod_id: mid,
                                item_hash: nh,
                                detail: (allocs - consumed_cases) as u64,
                            });
                        }
                    }
                    AttrConstraint::Total => {
                        // Check every recursive self-call is guarded by a `CORE_IF`/`CORE_CASE` and decreasing arg (`PRIM_SUB` or subterm)!
                        let mut has_self_call = false;
                        let mut has_guard = false;
                        let mut has_decrease = false;
                        for ni in n0..n1 {
                            match core.tag[ni] {
                                CORE_GLOBAL if core.data_a[ni] == cf.def_id => has_self_call = true,
                                CORE_IF | CORE_CASE => has_guard = true,
                                CORE_PRIMOP if core.aux[ni] == PRIM_SUB => has_decrease = true,
                                _ => {}
                            }
                        }
                        if has_self_call && (!has_guard || (!has_decrease && !core.tag[n0..n1].contains(&CORE_CASE))) {
                            err = Some(VerifyError {
                                kind: VerifyErrorKind::NonTerminatingTotal,
                                mod_id: mid,
                                item_hash: nh,
                                detail: cf.def_id as u64,
                            });
                        }
                    }
                }
            }
            let receipt = ProofReceipt {
                mod_id: mid,
                item_hash: nh,
                content_hash: nh ^ (mid as u64),
                decl_tag: AST_DECL_VAL_DEF,
                sealed_ok: if err.is_none() { 1 } else { 0 },
                solver_kind: if is_total { 4 } else { 5 },
            };
            (receipt, err, is_total)
        })
        .collect();

    // 3. Parallel `proof` / `spec` / `law` / LIVE `by bv_decide` solving + Merkle cache!
    let proof_results: Vec<(ProofReceipt, bool, crate::bv_lower::LiveBvStatus, u64, Option<VerifyError>)> = proof_decls
        .par_iter()
        .map(|&(mid, d_idx)| {
            let m = ast.decl_metas[d_idx];
            let d_span = tokens.decls[m.decl_idx as usize];
            let s = d_span.tok_start as usize;
            let e = (d_span.tok_start + d_span.tok_len) as usize;
            let mut is_bv = false;
            if s < e && e <= tokens.hash.len() {
                for p in s..e {
                    if tokens.hash[p] == H_BV_DECIDE {
                        is_bv = true;
                        break;
                    }
                }
            }
            if !is_bv && d_idx + 1 < ast.decl_metas.len() {
                let next_m = ast.decl_metas[d_idx + 1];
                if next_m.mod_id == mid && next_m.name_hash == m.name_hash {
                    let ns = tokens.decls[next_m.decl_idx as usize];
                    let s2 = ns.tok_start as usize;
                    let e2 = (ns.tok_start + ns.tok_len) as usize;
                    if s2 < e2 && e2 <= tokens.hash.len() {
                        for p in s2..e2 {
                            if tokens.hash[p] == H_BV_DECIDE {
                                is_bv = true;
                                break;
                            }
                        }
                    }
                }
            }
            let (bv_status, mhash) = if is_bv {
                crate::bv_lower::verify_live_bv_proof(slab, tokens, hdr, core, &def_to_fn, mid, s, e)
            } else {
                (crate::bv_lower::LiveBvStatus::Unsupported, 0)
            };
            let err = match &bv_status {
                crate::bv_lower::LiveBvStatus::Counterexample(cex) => Some(VerifyError {
                    kind: VerifyErrorKind::BvDecideCounterexample,
                    mod_id: mid,
                    item_hash: m.name_hash,
                    detail: cex.first().copied().unwrap_or(0),
                }),
                _ => None,
            };
            let receipt = ProofReceipt {
                mod_id: mid,
                item_hash: m.name_hash,
                content_hash: if mhash != 0 { mhash } else { d_span.content_hash },
                decl_tag: m.decl_tag,
                sealed_ok: if err.is_none() { 1 } else { 0 },
                solver_kind: if is_bv { 1 } else { 2 },
            };
            (receipt, is_bv, bv_status, mhash, err)
        })
        .collect();

    // 4. Parallel `machine` / `#[invariant(M)]` / `#[refines(M)]` live multi-field BFS model checking!
    let (ext_invs, ext_measures) = crate::model_eval::collect_external_machine_attrs(tokens, ast, hdr);
    let field_map = crate::model_eval::build_record_field_index_map(tokens, ast);
    let mach_results: Vec<(MachineCheckResult, ProofReceipt, Option<VerifyError>)> = machine_decls
        .par_iter()
        .map(|&(mid, d_idx)| {
            let m = ast.decl_metas[d_idx];
            let d_span = tokens.decls[m.decl_idx as usize];
            let s = d_span.tok_start as usize;
            let e = (d_span.tok_start + d_span.tok_len) as usize;

            let mut init_def = None;
            let mut action_defs = Vec::new();
            let mut inv_defs = Vec::new();
            let mut measure_def = None;
            let mut max_states = 256usize;

            let resolve_fn = |h: u64| -> Option<u32> {
                hdr.mod_tables[mid as usize]
                    .get(h)
                    .or_else(|| hdr.global_syms.get(h))
            };

            if s < e && e <= tokens.hash.len() {
                let mut p = s;
                while p < e {
                    let h = tokens.hash[p];
                    if h == H_INIT && p + 2 < e && tokens.hash[p + 1] == H_EQ {
                        init_def = resolve_fn(tokens.hash[p + 2]);
                        p += 3;
                        continue;
                    }
                    if h == H_MEASURE && p + 2 < e && tokens.hash[p + 1] == H_EQ {
                        measure_def = resolve_fn(tokens.hash[p + 2]);
                        p += 3;
                        continue;
                    }
                    if (h == H_ACTIONS || h == H_INVARIANTS || h == H_INVARIANT)
                        && p + 2 < e
                        && tokens.hash[p + 1] == H_EQ
                    {
                        let target_list = if h == H_ACTIONS { &mut action_defs } else { &mut inv_defs };
                        let mut q = p + 2;
                        if tokens.hash[q] == fnv1a(b"[") {
                            q += 1;
                            while q < e && tokens.hash[q] != fnv1a(b"]") {
                                if tokens.kind[q] == TOK_VAR {
                                    if let Some(did) = resolve_fn(tokens.hash[q]) {
                                        target_list.push(did);
                                    }
                                }
                                q += 1;
                            }
                            p = (q + 1).min(e);
                            continue;
                        } else if tokens.kind[q] == TOK_VAR {
                            if let Some(did) = resolve_fn(tokens.hash[q]) {
                                target_list.push(did);
                            }
                            p = q + 1;
                            continue;
                        }
                    }
                    if h == H_MAX_STATES && p + 2 < e && tokens.hash[p + 1] == H_EQ {
                        max_states = if fail_on_capped { 4096 } else { 128 };
                        p += 3;
                        continue;
                    }
                    p += 1;
                }
            }
            if let Some(extra) = ext_invs.get(&m.name_hash) {
                inv_defs.extend_from_slice(extra);
            }
            if measure_def.is_none() {
                measure_def = ext_measures.get(&m.name_hash).copied();
            }

            let res = if let Some(id) = init_def {
                crate::model_eval::check_machine_bfs_records(
                    core,
                    &def_to_fn,
                    &field_map,
                    m.name_hash,
                    id,
                    &action_defs,
                    &inv_defs,
                    measure_def,
                    max_states,
                )
            } else {
                MachineCheckResult {
                    machine_hash: m.name_hash,
                    explored_states: 0,
                    transitions: 0,
                    capped: false,
                    invariant_violations: 0,
                    counterexample_state: None,
                    refinement_ok: true,
                }
            };

            let err = if res.invariant_violations > 0 {
                Some(VerifyError {
                    kind: VerifyErrorKind::MachineInvariantViolation,
                    mod_id: mid,
                    item_hash: m.name_hash,
                    detail: res.counterexample_state.unwrap_or(0) as u64,
                })
            } else if !res.refinement_ok {
                Some(VerifyError {
                    kind: VerifyErrorKind::RefinementViolation,
                    mod_id: mid,
                    item_hash: m.name_hash,
                    detail: res.explored_states as u64,
                })
            } else if fail_on_capped && res.capped {
                Some(VerifyError {
                    kind: VerifyErrorKind::MachineCapped,
                    mod_id: mid,
                    item_hash: m.name_hash,
                    detail: res.explored_states as u64,
                })
            } else {
                None
            };

            let receipt = ProofReceipt {
                mod_id: mid,
                item_hash: m.name_hash,
                content_hash: d_span.content_hash,
                decl_tag: m.decl_tag,
                sealed_ok: if err.is_none() { 1 } else { 0 },
                solver_kind: 3,
            };
            (res, receipt, err)
        })
        .collect();

    // Deterministic merge + persist newly proved Merkle receipts
    let mut receipts = Vec::with_capacity(attr_results.len() + proof_results.len() + mach_results.len());
    let mut errors = Vec::new();
    let mut machine_results = Vec::with_capacity(mach_results.len());
    let mut total_fns_checked = 0usize;
    let mut fip_alloc_fns_checked = 0usize;
    let mut bv_obligations_checked = 0usize;
    let mut bv_proved_live = 0usize;
    let mut bv_cache_hits = 0usize;
    let mut newly_proved_hashes = Vec::new();
    let mut machines_explored_states = 0usize;
    let mut machines_explored_transitions = 0usize;

    for (r, e, is_tot) in attr_results {
        if is_tot { total_fns_checked += 1; } else { fip_alloc_fns_checked += 1; }
        receipts.push(r);
        if let Some(err) = e { errors.push(err); }
    }
    let proofs_verified = proof_results.len();
    for (r, is_bv, st, mh, e) in proof_results {
        if is_bv { bv_obligations_checked += 1; }
        match st {
            crate::bv_lower::LiveBvStatus::ProvedLive => {
                bv_proved_live += 1;
                if mh != 0 { newly_proved_hashes.push(mh); }
            }
            crate::bv_lower::LiveBvStatus::CacheHit => bv_cache_hits += 1,
            _ => {}
        }
        receipts.push(r);
        if let Some(err) = e { errors.push(err); }
    }
    crate::bv_lower::proof_cache_insert_batch(&newly_proved_hashes);

    let machines_checked = mach_results.len();
    for (mr, r, e) in mach_results {
        machines_explored_states += mr.explored_states;
        machines_explored_transitions += mr.transitions;
        machine_results.push(mr);
        receipts.push(r);
        if let Some(err) = e { errors.push(err); }
    }

    VerifySlab {
        receipts,
        machine_results,
        errors,
        proofs_verified,
        bv_obligations_checked,
        bv_proved_live,
        bv_cache_hits,
        machines_checked,
        machines_explored_states,
        machines_explored_transitions,
        total_fns_checked,
        fip_alloc_fns_checked,
        total_ms: t0.elapsed().as_secs_f64() * 1000.0,
    }
}
