//! Structural box-drawing topology diagnostics (`DiagPicture`) and `FixPolicy`
//! contracts (`design/lint-and-deslop.md` §3.1).
//!
//! Mirrors `compiler/cinch/report/picture.cinch` 1-to-1.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FixPolicy {
    /// Behavior-preserving rewrite safe for unattended `cinch fix`.
    SafeAuto,
    /// Likely improvement requiring `--suggested` or interactive confirmation.
    Suggested,
    /// Design/boundary finding requiring human or holistic architectural judgment.
    Architectural,
}

impl FixPolicy {
    pub fn as_str(self) -> &'static str {
        match self {
            FixPolicy::SafeAuto => "safe-auto",
            FixPolicy::Suggested => "suggested",
            FixPolicy::Architectural => "architectural",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw {
            "safe-auto" | "SafeAuto" => FixPolicy::SafeAuto,
            "suggested" | "Suggested" => FixPolicy::Suggested,
            _ => FixPolicy::Architectural,
        }
    }
}

/// Visual structural topologies inspired by `deslop-please`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagPicture {
    /// Directed dependency cycle `[(from, to, ref_weight)]` with `min_cut = (from, to)`.
    Cycle {
        edges: Vec<(String, String, usize)>,
        min_cut: (String, String),
    },
    /// External field projection/update fan-out tree.
    Spread {
        owner: String,
        field: String,
        callers: Vec<(String, usize)>,
        sibling_leaks: Vec<String>,
        kept_private: Vec<String>,
    },
    /// Ousterhoutian module depth (`shown` vs `hidden` working functions vs `HELD_IN_MIND = 7`).
    DepthBars {
        shown: usize,
        hidden: usize,
        threshold: usize,
    },
    /// Single metric capacity bar (`LOC`, `imports`, `entries`, `params`).
    Bar {
        label: String,
        actual: usize,
        limit: usize,
        unit: String,
    },
    /// Call/effect reachability tree `[(callee, count, note)]`.
    CallTree {
        root: String,
        children: Vec<(String, usize, String)>,
    },
}

fn bar_cells(value: usize, scale: usize, width: usize) -> String {
    let denom = scale.max(1);
    let mut filled = (value * width) / denom;
    if filled > width {
        filled = width;
    } else if value > 0 && filled == 0 {
        filled = 1;
    }
    let empty = width.saturating_sub(filled);
    format!("{}{}", "█".repeat(filled), "░".repeat(empty))
}

fn pad_right(width: usize, s: &str) -> String {
    let len = s.chars().count();
    if len >= width {
        s.to_string()
    } else {
        format!("{s}{}", " ".repeat(width - len))
    }
}

pub fn render_picture(pic: &DiagPicture) -> String {
    match pic {
        DiagPicture::Cycle { edges, min_cut } => {
            let Some((first_from, _, _)) = edges.first() else {
                return String::new();
            };
            let mut out = format!("  ┌─▶ {first_from}\n");
            for (idx, (from_m, to_m, weight)) in edges.iter().enumerate() {
                let is_last = idx + 1 == edges.len();
                if is_last {
                    let is_cut = *from_m == min_cut.0 && *to_m == min_cut.1;
                    let arrow = if is_cut { "  ┃   " } else { "  │   " };
                    let tag = if is_cut {
                        format!("  ◀━━ minimum cut ({weight} ref(s))")
                    } else {
                        format!(" ({weight} ref(s))")
                    };
                    out.push_str(&format!("  │   {from_m}\n{arrow}▼ {to_m}{tag}\n  └───┘"));
                } else {
                    let next_m = &edges[idx + 1].1;
                    let is_cut = *from_m == min_cut.0 && *next_m == min_cut.1;
                    let tag = if is_cut {
                        format!("  ◀━━ minimum cut ({weight} ref(s))")
                    } else {
                        format!(" ({weight} ref(s))")
                    };
                    let stem = if is_cut { "  ┃   ▼" } else { "  │   ▼" };
                    out.push_str(&format!("  │   {from_m}{tag}\n{stem}\n"));
                }
            }
            out
        }
        DiagPicture::Spread {
            owner,
            field,
            callers,
            sibling_leaks,
            kept_private,
        } => {
            let hdr = format!("{owner}.{field}");
            let mut out = String::new();
            if callers.is_empty() {
                out.push_str(&format!("  {hdr} ◀━━ (0 external modules)"));
            } else if callers.len() == 1 {
                let (m, cnt) = &callers[0];
                out.push_str(&format!("  {hdr} ◀━━ {cnt}× {m}"));
            } else {
                let pad = " ".repeat(hdr.chars().count());
                for (i, (m, cnt)) in callers.iter().enumerate() {
                    if i == 0 {
                        out.push_str(&format!("  {hdr} ◀━┳━ {cnt}× {m}\n"));
                    } else if i + 1 == callers.len() {
                        out.push_str(&format!("  {pad}   ┗━ {cnt}× {m}"));
                    } else {
                        out.push_str(&format!("  {pad}   ┣━ {cnt}× {m}\n"));
                    }
                }
            }
            if !sibling_leaks.is_empty() {
                out.push_str(&format!("\n  also leaked: {}", sibling_leaks.join(", ")));
            }
            if !kept_private.is_empty() {
                out.push_str(&format!("\n  kept private: {}", kept_private.join(", ")));
            }
            out
        }
        DiagPicture::DepthBars {
            shown,
            hidden,
            threshold,
        } => {
            let top = (*shown).max(*hidden).max(*threshold);
            let shown_bar = bar_cells(*shown, top, 20);
            let hidden_bar = bar_cells(*hidden, top, 20);
            let verdict = if shown > threshold && hidden <= shown {
                format!("  ◀━━ shallow interface (> {threshold} held-in-mind)")
            } else {
                String::new()
            };
            format!(
                "  shown   {shown_bar}  {shown} exported working fn(s){verdict}\n  hidden  {hidden_bar}  {hidden} internal working fn(s)"
            )
        }
        DiagPicture::Bar {
            label,
            actual,
            limit,
            unit,
        } => {
            let scale = (*actual).max(*limit);
            let bar = bar_cells(*actual, scale, 20);
            let sfx = if unit.is_empty() {
                String::new()
            } else {
                format!(" {unit}")
            };
            format!("  {} {bar}  {actual} / {limit}{sfx}", pad_right(10, label))
        }
        DiagPicture::CallTree { root, children } => {
            let mut out = format!("  {root}\n");
            for (i, (callee, cnt, note)) in children.iter().enumerate() {
                let sfx = if note.is_empty() {
                    String::new()
                } else {
                    format!(" ({note})")
                };
                if i + 1 == children.len() {
                    out.push_str(&format!("    └─▶ {cnt}× {callee}{sfx}"));
                } else {
                    out.push_str(&format!("    ├─▶ {cnt}× {callee}{sfx}\n"));
                }
            }
            out
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DecodedDiagNotes<S> {
    pub key: Option<String>,
    pub picture: Option<String>,
    pub guidance: Option<String>,
    pub policy: FixPolicy,
    pub plain_notes: Vec<(S, String)>,
}

pub fn decode_cinch_notes<S: Clone>(
    notes: &[(S, String)],
    default_policy: FixPolicy,
) -> DecodedDiagNotes<S> {
    let mut key = None;
    let mut picture = None;
    let mut guidance = None;
    let mut policy = default_policy;
    let mut plain_notes = Vec::new();
    for (sp, msg) in notes {
        if let Some(v) = msg.strip_prefix("@cinch:key=") {
            key = Some(v.to_string());
        } else if let Some(v) = msg.strip_prefix("@cinch:picture=") {
            picture = Some(v.to_string());
        } else if let Some(v) = msg.strip_prefix("@cinch:guidance=") {
            guidance = Some(v.to_string());
        } else if let Some(v) = msg.strip_prefix("@cinch:policy=") {
            policy = FixPolicy::parse(v);
        } else {
            plain_notes.push((sp.clone(), msg.clone()));
        }
    }
    DecodedDiagNotes {
        key,
        picture,
        guidance,
        policy,
        plain_notes,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_cycle_spread_and_depth_bars() {
        let cyc = DiagPicture::Cycle {
            edges: vec![
                ("billing/invoice".into(), "billing/ledger".into(), 9),
                ("billing/ledger".into(), "billing/invoice".into(), 1),
            ],
            min_cut: ("billing/ledger".into(), "billing/invoice".into()),
        };
        let rendered = render_picture(&cyc);
        assert!(rendered.contains("┌─▶ billing/invoice"));
        assert!(rendered.contains("◀━━ minimum cut (1 ref(s))"));
        assert!(rendered.contains("└───┘"));

        let spread = DiagPicture::Spread {
            owner: "Account".into(),
            field: "balance".into(),
            callers: vec![("api/handler".into(), 4), ("cli/admin".into(), 2)],
            sibling_leaks: vec!["overdraft".into()],
            kept_private: vec!["nonce".into()],
        };
        let sp_txt = render_picture(&spread);
        assert!(sp_txt.contains("Account.balance ◀━┳━ 4× api/handler"));
        assert!(sp_txt.contains("┗━ 2× cli/admin"));
        assert!(sp_txt.contains("also leaked: overdraft"));
        assert!(sp_txt.contains("kept private: nonce"));

        let depth = DiagPicture::DepthBars {
            shown: 12,
            hidden: 3,
            threshold: 7,
        };
        let dp_txt = render_picture(&depth);
        assert!(dp_txt.contains("◀━━ shallow interface (> 7 held-in-mind)"));
    }
}
