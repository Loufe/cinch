//! User-facing signatures only. Do not feed display strings back into
//! interface hashes, type checking, search ranking or code generation.
use crate::doc_search::{format_type, parse_type_expr, TypeExpr};
use crate::interface::{Iface, JsonValue as J};
use crate::lexer::{lex, Span, Tok};
use std::collections::HashMap;

pub(crate) struct Item {
    pub name: String,
    pub site: Span,
    pub kind: &'static str,
    pub spelling: String,
    pub last_line: u32,
}

pub(crate) fn declaration(name: &str, text: &str) -> String {
    if ["data ", "type ", "shape ", "effects "]
        .iter()
        .any(|prefix| text.starts_with(prefix))
    {
        text.to_string()
    } else {
        format!("{name}: {text}")
    }
}

pub(crate) fn generated(name: &str) -> bool {
    ["Shape$", "View$", "view$", "change$"]
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

// Use layout boundaries, including explicit semicolons. A nested field or a
// dependent binder is not the start of another function signature.
pub(crate) fn items(source: &str) -> Vec<Item> {
    let Ok(tokens) = lex(source).and_then(crate::layout::layout) else {
        return vec![];
    };
    let lines: Vec<_> = source.split_inclusive('\n').collect();
    let mut offsets = vec![0];
    for line in &lines {
        offsets.push(offsets.last().unwrap() + line.len());
    }
    let offset = |span: Span| {
        let line = span.line().saturating_sub(1) as usize;
        let Some(text) = lines.get(line) else {
            return source.len();
        };
        offsets[line]
            + text
                .char_indices()
                .nth(span.col().saturating_sub(1) as usize)
                .map_or(text.len(), |(byte, _)| byte)
    };
    let mut out = vec![];
    let mut i = 0;
    while i + 2 < tokens.len() {
        let t = &tokens[i..];
        let (kind, name, key, start) = match (&t[0].tok, &t[1].tok, &t[2].tok) {
            (Tok::VarId(name), Tok::Colon, _) => ("value", name, 0, 2),
            (Tok::Data | Tok::TypeKw, Tok::ConId(name), Tok::At) => ("slots", name, 1, 0),
            (Tok::VarId(word), Tok::ConId(name), Tok::Equals) if word == "shape" => {
                ("shape", name, 1, 0)
            }
            (Tok::VarId(word), Tok::ConId(name), Tok::Equals) if word == "effects" => {
                ("effects", name, 1, 0)
            }
            _ => {
                i += 1;
                continue;
            }
        };
        let mut depth = 0;
        let mut end = start;
        while end < t.len() {
            match t[end].tok {
                Tok::Semicolon | Tok::RBrace if depth == 0 => break,
                Tok::Eof => break,
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth == 0 && kind == "slots" {
                        end += 1;
                        break;
                    }
                }
                _ => {}
            }
            end += 1;
        }
        if end > start {
            let last = t[end - 1].span;
            let limit = t.get(end).map_or(source.len(), |next| offset(next.span));
            let stop = limit.min(offsets.get(last.line() as usize).copied().unwrap_or(limit));
            let raw = source.get(offset(t[start].span)..stop).unwrap_or_default();
            let spelling = raw
                .lines()
                .map(|line| {
                    if line.contains('"') {
                        line
                    } else {
                        line.split("--").next().unwrap_or_default()
                    }
                })
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            out.push(Item {
                name: name.clone(),
                site: t[key].span,
                kind,
                spelling,
                last_line: last.line(),
            });
        }
        i += end.max(1);
    }
    out
}

#[derive(Default)]
pub(crate) struct Slots(HashMap<String, Vec<String>>);

impl Slots {
    fn insert(&mut self, module: &str, owner: &str, labels: Vec<String>) {
        if labels.is_empty() {
            return;
        }
        if let Some((home, name)) = owner.rsplit_once('.') {
            if home == module {
                self.0.insert(name.into(), labels.clone());
            }
        }
        self.0.insert(owner.into(), labels);
    }

    pub fn from_interfaces<'a>(module: &str, interfaces: impl Iterator<Item = &'a Iface>) -> Self {
        let mut slots = Slots::default();
        for iface in interfaces {
            let Some(J::Arr(rows)) = iface.exports.extra.get("type_slots") else {
                continue;
            };
            for row in rows {
                let J::Obj(fields) = row else { continue };
                if let (Some(J::Str(owner)), Some(J::Arr(params))) =
                    (fields.get("identity"), fields.get("slots"))
                {
                    let names = params
                        .iter()
                        .filter_map(|p| {
                            p.as_object()
                                .ok()?
                                .get("name")?
                                .as_str()
                                .ok()
                                .map(str::to_owned)
                        })
                        .collect();
                    slots.insert(module, owner, names);
                }
            }
        }
        slots
    }

    pub fn from_json(iface: &serde_json::Value) -> Self {
        let mut slots = Slots::default();
        let module = iface["module"].as_str().unwrap_or_default();
        if let Some(rows) = iface["exports"]["type_slots"].as_array() {
            for row in rows {
                if let (Some(owner), Some(params)) =
                    (row["identity"].as_str(), row["slots"].as_array())
                {
                    let names = params
                        .iter()
                        .filter_map(|p| p["name"].as_str().map(str::to_owned))
                        .collect();
                    slots.insert(module, owner, names);
                }
            }
        }
        slots
    }

    pub fn display(&self, raw: &str) -> String {
        if self.0.is_empty() {
            return raw.to_owned();
        }
        let Some(mut ty) = parse_type_expr(raw) else {
            return raw.to_owned();
        };
        if self.apply(&mut ty) {
            format_type(&ty, false)
        } else {
            raw.to_owned()
        }
    }

    #[crate::grows_stack]
    fn apply(&self, ty: &mut TypeExpr) -> bool {
        use TypeExpr::*;
        match ty {
            Forall { body, .. } => self.apply(body),
            Qual { constraints, body } => {
                constraints.iter_mut().fold(self.apply(body), |changed, c| {
                    self.apply(&mut c.ty) || changed
                })
            }
            Arrow { from, to, .. } => self.apply(from) | self.apply(to),
            Sigma { ty, body, .. } => self.apply(ty) | self.apply(body),
            Refine { carrier, .. } => self.apply(carrier),
            Tuple(xs) => xs
                .iter_mut()
                .fold(false, |changed, x| self.apply(x) || changed),
            App(xs) => {
                // Both "T a b" and the interface spelling "((T a) b)".
                while matches!(xs.first(), Some(App(_))) {
                    let App(mut head) = xs.remove(0) else {
                        unreachable!()
                    };
                    head.append(xs);
                    *xs = head;
                }
                let changed = xs
                    .iter_mut()
                    .fold(false, |changed, x| self.apply(x) || changed);
                let Some((Con(owner), args)) = xs.split_first() else {
                    return changed;
                };
                let Some(names) = self.0.get(owner).filter(|ns| ns.len() == args.len()) else {
                    return changed;
                };
                let fields = names
                    .iter()
                    .zip(args)
                    .map(|(name, arg)| format!("{name} = {}", format_type(arg, false)))
                    .collect::<Vec<_>>();
                *ty = Raw(format!("{owner} {{ {} }}", fields.join(", ")));
                true
            }
            _ => false,
        }
    }
}
