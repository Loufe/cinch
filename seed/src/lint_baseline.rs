//! Subset-monotone `.cinch-lint.baseline`, `[lints]` / `[lints.style]`
//! `package.toml` governance, and `lint-rules/*.cinch` discovery
//! (`design/lint-and-deslop.md` §3.2).
//!
//! Mirrors `compiler/cinch/lint/types.cinch` and `compiler/cinch/lint/baseline.cinch`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LintSeverity {
    Error,
    Warning,
    Hint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppChainStyle {
    Preserve,
    PreferPipe,
    PreferDollar,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointFreeStyle {
    LambdasOnly,
    Aggressive,
    Off,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StyleConfig {
    pub application_chains: AppChainStyle,
    pub point_free: PointFreeStyle,
    pub prefer_explicit_case: bool,
    pub allow_single_line_do: bool,
}

impl Default for StyleConfig {
    fn default() -> Self {
        Self {
            application_chains: AppChainStyle::Preserve,
            point_free: PointFreeStyle::LambdasOnly,
            prefer_explicit_case: true,
            allow_single_line_do: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LintConfig {
    pub forbid_inline_allow: Vec<String>,
    pub require_allow_reason: bool,
    pub warn: Vec<String>,
    pub deny: Vec<String>,
    pub allow: Vec<String>,
    pub only_packs: Vec<String>,
    pub style: StyleConfig,
}

impl Default for LintConfig {
    fn default() -> Self {
        Self {
            forbid_inline_allow: vec!["arch/*".to_string(), "slop/*".to_string()],
            require_allow_reason: false,
            warn: Vec::new(),
            deny: Vec::new(),
            allow: Vec::new(),
            only_packs: Vec::new(),
            style: StyleConfig::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BaselineEntry {
    pub code: String,
    pub key: String,
}

pub fn lint_pattern_matches(pat: &str, code: &str) -> bool {
    if matches!(pat, "*" | "all" | "warnings") || pat == code {
        return true;
    }
    if let Some(prefix) = pat.strip_suffix("/*") {
        return code.starts_with(prefix) && code.as_bytes().get(prefix.len()) == Some(&b'/');
    }
    code.starts_with(pat) && code.as_bytes().get(pat.len()) == Some(&b'/')
}

impl LintConfig {
    pub fn effective_severity(
        &self,
        pack: &str,
        code: &str,
        base: LintSeverity,
    ) -> Option<LintSeverity> {
        if !self.only_packs.is_empty()
            && !self
                .only_packs
                .iter()
                .any(|p| p == pack || lint_pattern_matches(p, code))
        {
            return None;
        }
        if self.allow.iter().any(|p| lint_pattern_matches(p, code)) {
            return None;
        }
        if self.deny.iter().any(|p| lint_pattern_matches(p, code)) {
            return Some(LintSeverity::Error);
        }
        if self.warn.iter().any(|p| lint_pattern_matches(p, code)) {
            return Some(LintSeverity::Warning);
        }
        Some(base)
    }

    pub fn is_inline_allow_forbidden(&self, code: &str) -> bool {
        self.forbid_inline_allow
            .iter()
            .any(|p| lint_pattern_matches(p, code))
    }
}

pub fn parse_baseline(raw: &str) -> Vec<BaselineEntry> {
    raw.lines()
        .filter_map(|line| {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                return None;
            }
            let (code, rest) = t.split_once(' ')?;
            let key = rest.trim();
            if code.is_empty() || key.is_empty() {
                None
            } else {
                Some(BaselineEntry {
                    code: code.to_string(),
                    key: key.to_string(),
                })
            }
        })
        .collect()
}

pub fn render_baseline(entries: &[BaselineEntry]) -> String {
    let set: BTreeSet<&BaselineEntry> = entries.iter().collect();
    let mut out = String::from(
        "# .cinch-lint.baseline — subset-monotone architectural & lint debt ratchet\n# Shrinking a cycle or fan-out count passes automatically; run `cinch lint --ratchet` to tighten.\n",
    );
    for e in set {
        out.push_str(&e.code);
        out.push(' ');
        out.push_str(&e.key);
        out.push('\n');
    }
    out
}

fn extract_brace_set(key: &str) -> Option<(&str, BTreeSet<&str>)> {
    let (tag, rest) = key.split_once(":{")?;
    let inner = rest.strip_suffix('}')?;
    let elems: BTreeSet<&str> = inner
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if elems.is_empty() {
        None
    } else {
        Some((tag, elems))
    }
}

fn extract_le_bound(key: &str) -> Option<(&str, usize)> {
    let (pfx, num) = key.split_once("<=")?;
    let n = num.parse::<usize>().ok()?;
    Some((pfx, n))
}

/// Subset-monotone debt coverage:
/// 1. Exact `(code, key)` match.
/// 2. Node-set shrinkage: `cycle:{a,b}` is covered by `cycle:{a,b,c}`.
/// 3. Count shrinkage: `Owner.field<=3` is covered by `Owner.field<=5`.
pub fn baseline_covers(entry: &BaselineEntry, code: &str, key: &str) -> bool {
    if entry.code != code {
        return false;
    }
    if entry.key == key {
        return true;
    }
    if let (Some((tag_b, sup)), Some((tag_f, sub))) =
        (extract_brace_set(&entry.key), extract_brace_set(key))
    {
        return tag_b == tag_f && sub.is_subset(&sup);
    }
    if let (Some((pfx_b, max_n)), Some((pfx_f, cur_n))) =
        (extract_le_bound(&entry.key), extract_le_bound(key))
    {
        return pfx_b == pfx_f && cur_n <= max_n;
    }
    false
}

/// Tighten an existing baseline monotonically against current `(code, key)` findings.
pub fn ratchet_baseline(
    existing: &[BaselineEntry],
    current_findings: &[(String, String)],
) -> Vec<BaselineEntry> {
    let mut active: BTreeSet<BaselineEntry> = BTreeSet::new();
    for (code, key) in current_findings {
        if existing.iter().any(|b| baseline_covers(b, code, key)) {
            active.insert(BaselineEntry {
                code: code.clone(),
                key: key.clone(),
            });
        }
    }
    active.into_iter().collect()
}

pub fn parse_package_lint_config(toml_text: &str) -> LintConfig {
    let mut cfg = LintConfig::default();
    let Ok(doc) = toml_text.parse::<toml::Table>() else {
        return cfg;
    };
    let Some(lints) = doc.get("lints").and_then(|v| v.as_table()) else {
        return cfg;
    };

    let str_list = |tbl: &toml::Table, key: &str| -> Option<Vec<String>> {
        tbl.get(key)?.as_array().map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
    };

    if let Some(xs) = str_list(lints, "forbid_inline_allow") {
        cfg.forbid_inline_allow = xs;
    }
    if let Some(b) = lints.get("require_allow_reason").and_then(|v| v.as_bool()) {
        cfg.require_allow_reason = b;
    }
    if let Some(xs) = str_list(lints, "warn") {
        cfg.warn = xs;
    }
    if let Some(xs) = str_list(lints, "deny") {
        cfg.deny = xs;
    }
    if let Some(xs) = str_list(lints, "allow") {
        cfg.allow = xs;
    }

    if let Some(style) = lints.get("style").and_then(|v| v.as_table()) {
        if let Some(ac) = style.get("application_chains").and_then(|v| v.as_str()) {
            cfg.style.application_chains = match ac {
                "prefer-pipe" => AppChainStyle::PreferPipe,
                "prefer-dollar" => AppChainStyle::PreferDollar,
                _ => AppChainStyle::Preserve,
            };
        }
        if let Some(pf) = style.get("point_free").and_then(|v| v.as_str()) {
            cfg.style.point_free = match pf {
                "aggressive" => PointFreeStyle::Aggressive,
                "off" => PointFreeStyle::Off,
                _ => PointFreeStyle::LambdasOnly,
            };
        }
        if let Some(ec) = style.get("prefer_explicit_case").and_then(|v| v.as_bool()) {
            cfg.style.prefer_explicit_case = ec;
        }
        if let Some(sd) = style.get("allow_single_line_do").and_then(|v| v.as_bool()) {
            cfg.style.allow_single_line_do = sd;
        }
    }

    cfg
}

pub fn discover_lint_rule_files(root: &Path) -> Vec<PathBuf> {
    let dir = root.join("lint-rules");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("cinch") && p.is_file())
        .collect();
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subset_monotone_baseline_covers_shrunk_cycles_and_ratchets() {
        let base = parse_baseline(
            "# comment\narch/sibling-cycle cycle:{a,b,c}\narch/field-leak Account.balance<=5\n",
        );
        assert_eq!(base.len(), 2);
        // Shrinking `{a,b,c}` to `{a,b}` is covered!
        assert!(baseline_covers(&base[0], "arch/sibling-cycle", "cycle:{a,b}"));
        // Growing `{a,b,c}` to `{a,b,d}` is NOT covered!
        assert!(!baseline_covers(&base[0], "arch/sibling-cycle", "cycle:{a,b,d}"));
        // Reducing leaked callers from 5 to 3 is covered!
        assert!(baseline_covers(&base[1], "arch/field-leak", "Account.balance<=3"));
        assert!(!baseline_covers(&base[1], "arch/field-leak", "Account.balance<=6"));

        let tightened = ratchet_baseline(
            &base,
            &[("arch/sibling-cycle".into(), "cycle:{a,b}".into())],
        );
        assert_eq!(
            tightened,
            vec![BaselineEntry {
                code: "arch/sibling-cycle".into(),
                key: "cycle:{a,b}".into(),
            }]
        );
    }

    #[test]
    fn parses_package_toml_lints_and_house_style() {
        let toml = r#"
[lints]
forbid_inline_allow = ["arch/*", "slop/*", "perf/n-plus-one"]
require_allow_reason = true
deny = ["slop/totality-dodge"]

[lints.style]
application_chains = "prefer-pipe"
point_free = "lambdas-only"
prefer_explicit_case = true
"#;
        let cfg = parse_package_lint_config(toml);
        assert!(cfg.require_allow_reason);
        assert!(cfg.is_inline_allow_forbidden("arch/sibling-cycle"));
        assert!(cfg.is_inline_allow_forbidden("perf/n-plus-one"));
        assert!(!cfg.is_inline_allow_forbidden("idiom/redundant-if"));
        assert_eq!(cfg.style.application_chains, AppChainStyle::PreferPipe);
        assert_eq!(
            cfg.effective_severity("slop", "slop/totality-dodge", LintSeverity::Warning),
            Some(LintSeverity::Error)
        );
    }
}
