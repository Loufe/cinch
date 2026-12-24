//! Lazy post-failure structural type-mismatch diffing and diagnostic enrichment.
//!
//! Inspired by bidirectional/constraint error-localization techniques in:
//! - Thunderseethe, *Making a Language* (`thunderseethe.dev`)
//! - Alexis King (`lexi-lambda.github.io`)
//! - Elm / GHC structural anti-unification type diffs
//!
//! Runs strictly on unification failure (zero allocations on the success path),
//! preserving the primary `"type mismatch: ..."` headline while attaching:
//! - the outer composite types and exact structural path to the differing leaf;
//! - function arity mismatch counts;
//! - swapped function-argument pair detection; and
//! - tuple / type-constructor arity mismatch counts.

use super::{EffRow, ITerm, Mult, Ty, Unifier};

const MAX_DIFF_DEPTH: usize = 16;
const MAX_SWAP_PARAMS: usize = 8;

/// Enrich a unification error message using the zonked outer types `a` and `b`.
/// Never alters non-mismatch errors or messages that already carry context.
pub(super) fn enrich_type_mismatch(uni: &Unifier, a: &Ty, b: &Ty, msg: String) -> String {
    if !should_enrich(&msg) {
        return msg;
    }
    let za = uni.zonk(a);
    let zb = uni.zonk(b);
    if za == zb {
        return msg;
    }

    let mut path: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    collect_arrow_notes(&za, &zb, &mut notes);
    collect_diff_path(&za, &zb, 0, &mut path, &mut notes);

    if path.is_empty() && notes.is_empty() {
        return msg;
    }

    let mut out = msg;
    if !path.is_empty() {
        let outer_a = crate::diagnostic!("{}", za);
        let outer_b = crate::diagnostic!("{}", zb);
        out.push_str(&format!("\n  while unifying `{outer_a}` with `{outer_b}`"));
        out.push_str(&format!("\n  at {}", path.join(" -> ")));
    }
    for note in notes {
        out.push_str(&format!("\n  note: {note}"));
    }
    out
}

fn should_enrich(msg: &str) -> bool {
    let eligible = msg.starts_with("type mismatch:")
        || msg.starts_with("effect rows do not match:")
        || msg.starts_with("effect row type mismatch:")
        || msg.starts_with("multiplicity mismatch:");
    if !eligible {
        return false;
    }
    !msg.contains("\n  while unifying")
        && !msg.contains("\n  at ")
        && !msg.contains("\n  note:")
        && !msg.contains("representation mismatch")
        && !msg.contains("pointer role mismatch")
        && !msg.contains("clock mismatch")
        && !msg.contains("Later and Thunk are distinct types")
        && !msg.contains("boundary pointer role")
}

fn push_unique(notes: &mut Vec<String>, note: String) {
    if !notes.contains(&note) {
        notes.push(note);
    }
}

fn count_label(n: usize, singular: &str, plural: &str) -> String {
    if n == 1 {
        format!("1 {singular}")
    } else {
        format!("{n} {plural}")
    }
}

fn fun_arity_label(n: usize) -> String {
    if n == 0 {
        "non-function".to_string()
    } else {
        format!("{n}-argument function")
    }
}

fn short_name(raw: &str) -> &str {
    raw.rsplit('.').next().unwrap_or(raw)
}

fn is_arrow(ty: &Ty) -> bool {
    matches!(ty, Ty::Fun(..) | Ty::Pi { .. })
}

fn arrow_parts(ty: &Ty) -> Option<(Option<&str>, &Ty, Mult, &EffRow, &Ty)> {
    match ty {
        Ty::Fun(dom, mult, eff, cod) => Some((None, dom, *mult, eff, cod)),
        Ty::Pi { var, dom, mult, eff, cod } => Some((Some(var.as_str()), dom, *mult, eff, cod)),
        _ => None,
    }
}

/// Peel curried computational arrows to inspect total arity and detect swapped arguments.
fn peel_arrows<'a>(mut ty: &'a Ty) -> (Vec<&'a Ty>, bool) {
    let mut args = Vec::new();
    let mut has_dep = false;
    while let Some((var_opt, dom, _mult, _eff, cod)) = arrow_parts(ty) {
        if let Some(v) = var_opt {
            if cod.mentions_idx(v) {
                has_dep = true;
            }
        }
        args.push(dom);
        ty = cod;
    }
    (args, has_dep)
}

fn collect_arrow_notes(a: &Ty, b: &Ty, notes: &mut Vec<String>) {
    let (args_a, dep_a) = peel_arrows(a);
    let (args_b, dep_b) = peel_arrows(b);
    if args_a.is_empty() && args_b.is_empty() {
        return;
    }
    if args_a.len() != args_b.len() {
        push_unique(
            notes,
            format!(
                "function arity differs ({} vs {})",
                fun_arity_label(args_a.len()),
                fun_arity_label(args_b.len())
            ),
        );
        return;
    }
    if !dep_a && !dep_b && args_a.len() >= 2 {
        let limit = args_a.len().min(MAX_SWAP_PARAMS);
        for i in 0..limit {
            if args_a[i] == args_b[i] {
                continue;
            }
            for j in (i + 1)..limit {
                if args_a[j] != args_b[j]
                    && args_a[i] == args_b[j]
                    && args_a[j] == args_b[i]
                {
                    push_unique(
                        notes,
                        format!("argument {} and argument {} types appear swapped", i + 1, j + 1),
                    );
                    return;
                }
            }
        }
    }
}

fn flatten_app_spine<'a>(ty: &'a Ty) -> (&'a Ty, Vec<&'a Ty>) {
    match ty {
        Ty::App(head, args) => {
            let (root, mut prefix) = flatten_app_spine(head);
            prefix.extend(args.iter());
            (root, prefix)
        }
        other => (other, Vec::new()),
    }
}

fn head_label(ty: &Ty) -> String {
    match ty {
        Ty::Adt(name, args) if args.is_empty() => short_name(name.as_str()).to_string(),
        Ty::Param(name) => name.to_string(),
        _ => crate::diagnostic!("{}", ty),
    }
}

#[crate::grows_stack]
fn collect_diff_path(
    a: &Ty,
    b: &Ty,
    depth: usize,
    path: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    if depth >= MAX_DIFF_DEPTH || a == b {
        return;
    }

    if is_arrow(a) && is_arrow(b) {
        collect_arrow_diff_path(a, b, depth, path, notes);
        return;
    }

    match (a, b) {
        (Ty::Adt(n1, xs), Ty::Adt(n2, ys)) if n1 == n2 => {
            let label = short_name(n1.as_str());
            if xs.len() != ys.len() {
                push_unique(
                    notes,
                    format!(
                        "type constructor `{label}` applied to {} vs {}",
                        count_label(xs.len(), "type argument", "type arguments"),
                        count_label(ys.len(), "type argument", "type arguments")
                    ),
                );
                return;
            }
            for (i, (x, y)) in xs.iter().zip(ys.iter()).enumerate() {
                if x != y {
                    path.push(format!("type argument {} of `{label}`", i + 1));
                    collect_diff_path(x, y, depth + 1, path, notes);
                    return;
                }
            }
        }
        (Ty::App(..), Ty::App(..)) => {
            let (h1, xs) = flatten_app_spine(a);
            let (h2, ys) = flatten_app_spine(b);
            if h1 == h2 {
                let label = head_label(h1);
                if xs.len() != ys.len() {
                    push_unique(
                        notes,
                        format!(
                            "type constructor `{label}` applied to {} vs {}",
                            count_label(xs.len(), "type argument", "type arguments"),
                            count_label(ys.len(), "type argument", "type arguments")
                        ),
                    );
                    return;
                }
                for (i, (x, y)) in xs.iter().zip(ys.iter()).enumerate() {
                    if x != y {
                        path.push(format!("type argument {} of `{label}`", i + 1));
                        collect_diff_path(x, y, depth + 1, path, notes);
                        return;
                    }
                }
            }
        }
        (Ty::Tuple(xs), Ty::Tuple(ys)) => {
            if xs.len() != ys.len() {
                push_unique(
                    notes,
                    format!(
                        "tuple length differs ({} vs {})",
                        count_label(xs.len(), "element", "elements"),
                        count_label(ys.len(), "element", "elements")
                    ),
                );
                return;
            }
            for (i, (x, y)) in xs.iter().zip(ys.iter()).enumerate() {
                if x != y {
                    path.push(format!("tuple element {}", i + 1));
                    collect_diff_path(x, y, depth + 1, path, notes);
                    return;
                }
            }
        }
        (Ty::Ref(r1, i1), Ty::Ref(r2, i2)) => {
            if r1 != r2 {
                path.push("region of `Ref`".to_string());
            } else if i1 != i2 {
                path.push("referent of `Ref`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            }
        }
        (Ty::Mut(r1, i1), Ty::Mut(r2, i2)) => {
            if r1 != r2 {
                path.push("region of `Mut`".to_string());
            } else if i1 != i2 {
                path.push("referent of `Mut`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            }
        }
        (Ty::Thunk { eff: e1, inner: i1 }, Ty::Thunk { eff: e2, inner: i2 }) => {
            if e1 != e2 {
                path.push("effect row of `Thunk`".to_string());
            } else if i1 != i2 {
                path.push("target of `Thunk`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            }
        }
        (Ty::Later { clock: c1, inner: i1 }, Ty::Later { clock: c2, inner: i2 }) => {
            if c1 != c2 {
                path.push("clock of `Later`".to_string());
            } else if i1 != i2 {
                path.push("target of `Later`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            }
        }
        (
            Ty::Lazy { eff: e1, region: r1, inner: i1 },
            Ty::Lazy { eff: e2, region: r2, inner: i2 },
        ) => {
            if r1 != r2 {
                path.push("region of `Lazy`".to_string());
            } else if e1 != e2 {
                path.push("effect row of `Lazy`".to_string());
            } else if i1 != i2 {
                path.push("target of `Lazy`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            }
        }
        (Ty::Ptr { role: r1, pointee: p1 }, Ty::Ptr { role: r2, pointee: p2 }) if r1 == r2 => {
            if p1 != p2 {
                path.push(format!("pointee of `{r1}` pointer"));
                collect_diff_path(p1, p2, depth + 1, path, notes);
            }
        }
        (
            Ty::Sigma { var: v1, dom: d1, cod: c1 },
            Ty::Sigma { var: v2, dom: d2, cod: c2 },
        ) => {
            if d1 != d2 {
                path.push("first component of dependent pair".to_string());
                collect_diff_path(d1, d2, depth + 1, path, notes);
            } else {
                let fresh = format!("$diff_sigma_{depth}");
                let s1 = c1.subst_idx(v1, &ITerm::Var(fresh.clone().into()));
                let s2 = c2.subst_idx(v2, &ITerm::Var(fresh.into()));
                if s1 != s2 {
                    path.push("second component of dependent pair".to_string());
                    collect_diff_path(&s1, &s2, depth + 1, path, notes);
                }
            }
        }
        (Ty::Qual(c1, b1), Ty::Qual(c2, b2)) => {
            if c1 != c2 {
                path.push("constraint of qualified type".to_string());
            } else if b1 != b2 {
                path.push("body of qualified type".to_string());
                collect_diff_path(b1, b2, depth + 1, path, notes);
            }
        }
        (
            Ty::Handler { label: l1, input: i1, output: o1, eff: e1, resumption: m1 },
            Ty::Handler { label: l2, input: i2, output: o2, eff: e2, resumption: m2 },
        ) if l1.head == l2.head => {
            if l1.arg != l2.arg || l1.ty_arg != l2.ty_arg {
                path.push("effect label of `Handler`".to_string());
            } else if m1 != m2 {
                path.push("resumption multiplicity of `Handler`".to_string());
            } else if e1 != e2 {
                path.push("effect row of `Handler`".to_string());
            } else if i1 != i2 {
                path.push("input type of `Handler`".to_string());
                collect_diff_path(i1, i2, depth + 1, path, notes);
            } else if o1 != o2 {
                path.push("output type of `Handler`".to_string());
                collect_diff_path(o1, o2, depth + 1, path, notes);
            }
        }
        _ => {}
    }
}

#[crate::grows_stack]
fn collect_arrow_diff_path(
    a: &Ty,
    b: &Ty,
    depth: usize,
    path: &mut Vec<String>,
    notes: &mut Vec<String>,
) {
    let mut cur_a = a.clone();
    let mut cur_b = b.clone();
    let mut arg_idx = 1usize;

    loop {
        if depth + arg_idx > MAX_DIFF_DEPTH + 8 {
            return;
        }
        let Some((v1_opt, d1, m1, e1, c1)) = arrow_parts(&cur_a) else {
            break;
        };
        let Some((v2_opt, d2, m2, e2, c2)) = arrow_parts(&cur_b) else {
            break;
        };
        if m1 != m2 && m1 != Mult::Flex && m2 != Mult::Flex {
            path.push(format!("multiplicity of argument {arg_idx}"));
            return;
        }
        if d1 != d2 {
            path.push(format!("argument {arg_idx} of function"));
            collect_diff_path(d1, d2, depth + 1, path, notes);
            return;
        }
        if e1 != e2 {
            if arg_idx == 1 && !is_arrow(c1) && !is_arrow(c2) {
                path.push("effect row of function".to_string());
            } else {
                path.push(format!("effect row at argument {arg_idx} of function"));
            }
            return;
        }
        let (next_a, next_b) = match (v1_opt, v2_opt) {
            (None, None) => (c1.clone(), c2.clone()),
            _ => {
                let mut fresh = format!("$diff_pi_{depth}_{arg_idx}");
                while c1.mentions_idx(&fresh) || c2.mentions_idx(&fresh) {
                    fresh.push('$');
                }
                let term = ITerm::Var(fresh.into());
                let na = match v1_opt {
                    Some(v1) => c1.subst_idx(v1, &term),
                    None => c1.clone(),
                };
                let nb = match v2_opt {
                    Some(v2) => c2.subst_idx(v2, &term),
                    None => c2.clone(),
                };
                (na, nb)
            }
        };
        cur_a = next_a;
        cur_b = next_b;
        arg_idx += 1;
    }

    if arg_idx > 1 && cur_a != cur_b {
        path.push("return type of function".to_string());
        collect_diff_path(&cur_a, &cur_b, depth + 1, path, notes);
    }
}
