//! Target selection for the flat frontend and native emitters.
use crate::cpu_lex::CpuTokenSlab;
use crate::parser::fnv1a;
use crate::slab::TOK_ATTR;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TargetKind {
    MacosArm64,
    LinuxX86_64,
    LinuxArm64,
}

impl TargetKind {
    pub fn host_default() -> Self {
        #[cfg(target_os = "macos")]
        {
            TargetKind::MacosArm64
        }
        #[cfg(all(target_os = "linux", target_arch = "aarch64"))]
        {
            TargetKind::LinuxArm64
        }
        #[cfg(all(target_os = "linux", not(target_arch = "aarch64")))]
        {
            TargetKind::LinuxX86_64
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux")))]
        {
            TargetKind::LinuxX86_64
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "macos-arm64" | "aarch64-apple-darwin" => TargetKind::MacosArm64,
            "linux-x86_64" | "x86_64-linux" | "x86_64-unknown-linux-gnu" => TargetKind::LinuxX86_64,
            "linux-arm64" | "aarch64-unknown-linux-gnu" => TargetKind::LinuxArm64,
            _ => return None,
        })
    }

    pub fn label(self) -> &'static str {
        match self {
            TargetKind::MacosArm64 => "aarch64-apple-darwin (Mach-O)",
            TargetKind::LinuxX86_64 => "x86_64-unknown-linux-gnu (ELF64)",
            TargetKind::LinuxArm64 => "aarch64-unknown-linux-gnu (ELF64)",
        }
    }
}

impl TargetKind {
    // All currently supported native targets are 64-bit little-endian.
    fn matches(self, component: u64, value: u64) -> Option<bool> {
        let darwin = self == Self::MacosArm64;
        let expected = if component == fnv1a(b"os") {
            if darwin { fnv1a(b"Darwin") } else { fnv1a(b"Linux") }
        } else if component == fnv1a(b"arch") {
            if self == Self::LinuxX86_64 { fnv1a(b"X86_64") } else { fnv1a(b"Aarch64") }
        } else if component == fnv1a(b"libc") {
            if darwin { fnv1a(b"LibSystem") } else { fnv1a(b"Glibc") }
        } else if component == fnv1a(b"endian") {
            if value != fnv1a(b"Little") && value != fnv1a(b"Big") { return None; }
            fnv1a(b"Little")
        } else if component == fnv1a(b"word-size") {
            fnv1a(b"64")
        } else if component == fnv1a(b"triple") {
            match self {
                Self::MacosArm64 => fnv1a(b"\"aarch64-apple-darwin\""),
                Self::LinuxX86_64 => fnv1a(b"\"x86_64-unknown-linux-gnu\""),
                Self::LinuxArm64 => fnv1a(b"\"aarch64-unknown-linux-gnu\""),
            }
        } else {
            return None;
        };
        Some(value == expected)
    }

    pub(crate) fn select_declarations(self, tokens: &CpuTokenSlab) -> (Vec<bool>, usize) {
        let mut active = vec![true; tokens.decls.len()];
        let mut errors = 0;
        for &(start, end) in &tokens.mod_decl_ranges {
            let mut first = start as usize;
            let mut enabled = true;
            for i in first..end as usize {
                let d = tokens.decls[i];
                if d.decl_kind == TOK_ATTR as u32 {
                    let h = &tokens.hash[d.tok_start as usize..(d.tok_start + d.tok_len) as usize];
                    if h.get(1) == Some(&fnv1a(b"when")) {
                        let mut cond = Condition { target: self, rest: &h[2..] };
                        match cond.expr(0) {
                            Some(value) if cond.rest == [fnv1a(b"]")] => enabled &= value,
                            _ => { errors += 1; enabled = false; }
                        }
                    }
                } else {
                    if !enabled { active[first..=i].fill(false); }
                    enabled = true;
                    first = i + 1;
                }
            }
        }
        (active, errors)
    }
}

// Read the token slab directly. Both sides must be consumed even if the
// left operand decides the result.
struct Condition<'a> {
    target: TargetKind,
    rest: &'a [u64],
}

impl Condition<'_> {
    fn take(&mut self) -> Option<u64> {
        let (&head, tail) = self.rest.split_first()?;
        self.rest = tail;
        Some(head)
    }

    fn eat(&mut self, token: &[u8]) -> bool {
        if self.rest.first() != Some(&fnv1a(token)) { return false; }
        self.rest = &self.rest[1..];
        true
    }

    fn expr(&mut self, min: u8) -> Option<bool> {
        let mut left = if self.eat(b"!") {
            !self.expr(3)?
        } else if self.eat(b"(") {
            let value = self.expr(0)?;
            self.eat(b")").then_some(value)?
        } else {
            if !self.eat(b"target") || !self.eat(b"/") { return None; }
            let component = self.take()?;
            if !self.eat(b"==") { return None; }
            self.target.matches(component, self.take()?)?
        };
        loop {
            if min <= 2 && self.eat(b"&&") {
                left &= self.expr(3)?;
            } else if min <= 1 && self.eat(b"||") {
                left |= self.expr(2)?;
            } else {
                return Some(left);
            }
        }
    }
}
