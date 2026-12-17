//! Module-local shape and effect declarations. Expand before name resolution
//! so generated code takes the same visibility, usage and effect checks as
//! hand-written projections and updates.
use super::*;
use std::collections::BTreeMap;

type Fields = Vec<(Name, Type)>;
type Shapes = BTreeMap<String, Fields>;
type Rows = BTreeMap<String, EffectRow>;

fn path(label: &str, sp: Span) -> ConPath {
    ConPath {
        segments: vec![Name::new(label, sp)],
    }
}
fn head(t: &Type) -> Option<&str> {
    match t {
        Type::Con(p, _) if p.segments.len() == 1 => Some(&p.segments[0].text),
        _ => None,
    }
}
fn application(label: &str, args: Vec<Type>, sp: Span) -> Type {
    args.into_iter()
        .fold(Type::Con(path(label, sp), sp), |h, x| {
            Type::App(Box::new(h), Box::new(x), sp)
        })
}
fn variable(label: &str, sp: Span) -> Term {
    Term::Var(VarPath {
        quals: vec![],
        name: Name::new(label, sp),
    })
}
fn var(label: &str, sp: Span) -> Type {
    Type::Var(Name::new(label, sp), sp)
}
fn binder(label: &str, sp: Span) -> TypeBinder {
    TypeBinder {
        name: Name::new(label, sp),
        ann: None,
        specificity: Specificity::Specified,
        slot: None,
    }
}
fn pattern(label: &str, sp: Span) -> Pat {
    Pat::Var(Name::new(label, sp), sp)
}
fn arrow(a: Type, b: Type, span: Span) -> Type {
    Type::Fun {
        arg: Box::new(a),
        mult: None,
        res: Box::new(b),
        span,
    }
}
fn field(label: &str, ty: Type, span: Span) -> FieldDecl {
    FieldDecl::Field(FieldItem {
        name: Name::new(label, span),
        ty,
        span,
        erased: false,
        attrs: vec![],
    })
}

#[crate::grows_stack]
fn expand_fields(fields: &Fields, shapes: &Shapes, stack: &mut Vec<String>) -> Result<Fields> {
    let mut result = vec![];
    for (n, ty) in fields {
        if n.text == ".." {
            let name = head(ty).unwrap_or("");
            if stack.iter().any(|k| k == name) {
                return Err(Error::at(n.span, "cyclic shape"));
            }
            let source = shapes
                .get(name)
                .ok_or_else(|| Error::at(n.span, format!("unknown shape {name}")))?;
            stack.push(name.into());
            result.extend(expand_fields(source, shapes, stack)?);
            stack.pop();
        } else {
            result.push((n.clone(), ty.clone()));
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (n, _) in &result {
        if !seen.insert(&n.text) {
            return Err(Error::at(
                n.span,
                format!("duplicate shape field {}", n.text),
            ));
        }
    }
    Ok(result)
}

#[crate::grows_stack]
fn expand_row(row: &EffectRow, rows: &Rows, stack: &mut Vec<String>) -> Result<EffectRow> {
    let mut out = EffectRow {
        labels: vec![],
        label_tys: vec![],
        tail: row.tail.clone(),
        span: row.span,
    };
    for (i, (p, args)) in row.labels.iter().enumerate() {
        if let Some(key) = p.segments[0].text.strip_prefix("..") {
            if stack.iter().any(|k| k == key) {
                return Err(Error::at(p.span(), "cyclic effect alias"));
            }
            let nested = rows
                .get(key)
                .ok_or_else(|| Error::at(p.span(), format!("unknown effect alias {key}")))?;
            stack.push(key.into());
            let item = expand_row(nested, rows, stack)?;
            stack.pop();
            if item.tail.is_some() {
                return Err(Error::at(p.span(), "effect alias must be closed"));
            }
            out.labels.extend(item.labels);
            out.label_tys.extend(item.label_tys);
        } else {
            out.labels.push((p.clone(), args.clone()));
            out.label_tys.push(row.label_tys.get(i).cloned().flatten());
        }
    }
    Ok(out)
}

fn effects(t: &mut Type, rows: &Rows) -> Result<()> {
    match t {
        Type::Comp(row, _, _) => *row = expand_row(row, rows, &mut vec![])?,
        Type::App(h, value, sp) => {
            if let Some(row) = head(h).and_then(|k| rows.get(k)) {
                *t = Type::Comp(expand_row(row, rows, &mut vec![])?, value.clone(), *sp);
            }
        }
        _ => {}
    }
    Ok(())
}

#[derive(Clone)]
struct View {
    index: usize,
    labels: Vec<String>,
    key: String,
    update: bool,
}

fn shape(t: &Type, shapes: &Shapes) -> Result<Option<(Fields, Option<String>)>> {
    if let Type::Named(app, _) = t {
        if app.head.parts() == ["$shape"] {
            return Ok(Some((
                expand_fields(&app.fields, shapes, &mut vec![])?,
                app.rest.as_ref().map(|n| n.text.clone()),
            )));
        }
    }
    Ok(head(t)
        .and_then(|n| shapes.get(n))
        .map(|fields| (fields.clone(), None)))
}

fn signature(ty: &mut Type, shapes: &Shapes) -> Result<Vec<View>> {
    let mut views = Vec::new();
    let mut obligations = Vec::new();
    let (body, mut explicit) = match ty {
        Type::Forall(ps, body, _) => (body.as_mut(), Some(ps)),
        _ => (ty, None),
    };
    let mut current = &mut *body;
    let mut index = 0;
    while let Type::Fun { arg, res, .. } = current {
        if let Some((mut fields, tail)) = shape(arg, shapes)? {
            let sp = arg.span();
            fields.sort_by(|a, b| a.0.text.cmp(&b.0.text));
            let labels: Vec<_> = fields.iter().map(|(n, _)| n.text.clone()).collect();
            let key = labels.join("$");
            let row = format!("source${index}");
            let update = if let Some(rest) = tail {
                let Some((mut result, Some(name))) = shape(res, shapes)? else {
                    return Err(Error::at(sp, "open shape must preserve its row"));
                };
                result.sort_by(|a, b| a.0.text.cmp(&b.0.text));
                let same = fields.iter().zip(&result).all(|((x, a), (y, b))| {
                    x.text == y.text
                        && crate::type_expr::render(a, &mut Default::default()).ok()
                            == crate::type_expr::render(b, &mut Default::default()).ok()
                });
                if !same || result.len() != fields.len() || name != rest {
                    return Err(Error::at(sp, "open shape must preserve its row"));
                }
                **res = var(&row, sp);
                true
            } else {
                false
            };
            if let Some(ps) = &mut explicit {
                let mut p = binder(&row, sp);
                p.specificity = Specificity::Inferred;
                ps.insert(0, p);
            }
            **arg = var(&row, sp);
            let mut args = vec![var(&row, sp)];
            args.extend(fields.into_iter().map(|(_, ty)| ty));
            obligations.push(Oblig::Class(Constraint {
                name: None,
                class: path(&format!("View${key}"), sp),
                args,
                span: sp,
            }));
            views.push(View {
                labels,
                index,
                key,
                update,
            });
        }
        current = res;
        index += 1;
    }
    if !views.is_empty() {
        let sp = body.span();
        let old = std::mem::replace(body, Type::Unit(sp));
        *body = Type::Constraint(obligations, Box::new(old), sp);
    }
    Ok(views)
}

fn wrap(eq: &mut Equation, view: &View) {
    let sp = eq.span;
    // A point-free partial application already carries the constraint.
    let Some(pat) = eq.pats.get_mut(view.index) else {
        return;
    };
    let raw = format!("record${}", view.index);
    let formal = std::mem::replace(pat, pattern(&raw, sp));
    let old = std::mem::replace(&mut eq.body, Term::Unit(sp));
    eq.body = if view.update {
        Term::App(
            Box::new(variable(&format!("change${}", view.key), sp)),
            vec![
                Term::Lam(vec![formal], Box::new(old), sp),
                variable(&raw, sp),
            ],
            sp,
        )
    } else {
        let value = Term::App(
            Box::new(variable(&format!("view${}", view.key), sp)),
            vec![variable(&raw, sp)],
            sp,
        );
        Term::Let(
            vec![LocalDecl::Bind {
                pat: formal,
                body: value,
                span: sp,
            }],
            Box::new(old),
            sp,
        )
    };
}

fn project(labels: &[String], name: &str, sp: Span) -> Vec<RecordFieldInit> {
    labels
        .iter()
        .map(|label| RecordFieldInit::Field {
            path: vec![OpticSeg::Field(Name::new(label, sp))],
            value: Some(Term::Proj(
                Box::new(variable(name, sp)),
                Name::new(label, sp),
                sp,
            )),
            span: sp,
        })
        .collect()
}

fn generate(view: View, sp: Span, decls: &[Decl], out: &mut Vec<Decl>) {
    let labels = view.labels;
    let key = view.key;
    let class = format!("View${key}");
    let shape = format!("Shape${key}");
    let read = format!("view${key}");
    let write = format!("change${key}");
    let params: Vec<_> = (0..labels.len())
        .map(|i| binder(&format!("value{i}"), sp))
        .collect();
    let data_type = |data: &str, ps: &[TypeBinder]| {
        application(data, ps.iter().map(|p| var(&p.name.text, sp)).collect(), sp)
    };
    let result = data_type(&shape, &params);
    let mut methods = vec![(
        Name::new(&read, sp),
        arrow(var("record", sp), result.clone(), sp),
    )];
    if view.update {
        methods.push((
            Name::new(&write, sp),
            arrow(
                arrow(result.clone(), result, sp),
                arrow(var("record", sp), var("record", sp), sp),
                sp,
            ),
        ));
    }
    let mut ps = vec![binder("record", sp)];
    ps.extend(params.clone());
    let fields = labels
        .iter()
        .zip(&params)
        .map(|(n, p)| field(n, var(&p.name.text, sp), sp))
        .collect();
    let carrier = Decl::Data(DataDecl {
        name: Name::new(&shape, sp),
        params,
        mult: None,
        opaque: false,
        kind: None,
        body: DataBody::Record { ctor: None, fields },
        deriving: vec![],
        span: sp,
    });
    out.push(Decl::Signature(SigDecl {
        name: Name::new(&class, sp),
        params: ps,
        methods,
        type_members: vec![],
        member_decls: vec![],
        defaults: vec![],
        laws: vec![],
        span: sp,
    }));
    adapters(
        &key,
        view.update,
        sp,
        decls.iter().chain(std::iter::once(&carrier)),
        out,
    );
    out.push(carrier);
}

fn adapters<'a>(
    key: &str,
    update: bool,
    sp: Span,
    records: impl Iterator<Item = &'a Decl>,
    out: &mut Vec<Decl>,
) {
    let labels: Vec<_> = key.split('$').map(str::to_string).collect();
    let class = format!("View${key}");
    let shape = format!("Shape${key}");
    let read = format!("view${key}");
    let write = format!("change${key}");
    let data_type = |data: &str, ps: &[TypeBinder]| {
        application(data, ps.iter().map(|p| var(&p.name.text, sp)).collect(), sp)
    };
    for d in records {
        let Decl::Data(data) = d else { continue };
        let DataBody::Record { ctor, fields } = &data.body else {
            continue;
        };
        if data.opaque || data.mult.is_some() {
            continue;
        }
        let Some(types) = labels
            .iter()
            .map(|label| {
                fields
                    .iter()
                    .filter_map(FieldDecl::as_field)
                    .find(|f| f.name.text == *label && !f.erased && f.attrs.is_empty())
                    .map(|f| f.ty.clone())
            })
            .collect::<Option<Vec<_>>>()
        else {
            continue;
        };
        let mut args = vec![data_type(&data.name.text, &data.params)];
        args.extend(types);
        let method = |name: &str, pats, body| Equation {
            name: Name::new(name, sp),
            pats,
            body,
            guard: None,
            locals: vec![],
            attrs: vec![],
            span: sp,
        };
        let read_body = || Term::Record {
            con: Some(path(&shape, sp)),
            spread: None,
            fields: project(&labels, "raw", sp),
            span: sp,
        };
        let mut methods = vec![method(&read, vec![pattern("raw", sp)], read_body())];
        if update {
            let changed = Term::App(Box::new(variable("transform", sp)), vec![read_body()], sp);
            let record = Term::Record {
                con: Some(path(&ctor.as_ref().unwrap_or(&data.name).text, sp)),
                spread: Some(Box::new(variable("raw", sp))),
                fields: project(&labels, "updated", sp),
                span: sp,
            };
            let body = Term::Let(
                vec![LocalDecl::Bind {
                    pat: pattern("updated", sp),
                    body: changed,
                    span: sp,
                }],
                Box::new(record),
                sp,
            );
            methods.push(method(
                &write,
                vec![pattern("transform", sp), pattern("raw", sp)],
                body,
            ));
        }
        out.push(Decl::Instance(InstDecl {
            named: false,
            name: Some(Name::new(format!("{class}${}", data.name.text), sp)),
            params: data.params.iter().map(|p| p.name.clone()).collect(),
            forall_binders: vec![],
            ctx: vec![],
            target: application(&class, args, sp),
            methods,
            method_sigs: vec![],
            repr_builders: vec![],
            repr_justifies: vec![],
            repr_specializes: vec![],
            span: sp,
        }));
    }
}

// Use only selected, unqualified source imports. Resolve the resulting
// projections as ordinary source in the caller's scope.
pub(crate) fn imported_views(modules: &[Module]) -> Option<Vec<Module>> {
    let mut expanded = None;
    for (i, m) in modules.iter().enumerate() {
        let mut added = vec![];
        for d in &m.decls {
            let Decl::Signature(sig) = d else { continue };
            let Some(key) = sig.name.text.strip_prefix("View$") else {
                continue;
            };
            for import in &m.imports {
                if import.alias.is_some() {
                    continue;
                }
                let path = import.path.parts().join("/");
                let Some(source) = modules.iter().find(|other| other.name.text == path) else {
                    continue;
                };
                let selected = source.decls.iter().filter(|d| {
                    let Decl::Data(data) = d else { return false };
                    let label = &data.name.text;
                    !label.starts_with("Shape$") &&
                        !import.hidden.iter().any(|h| h.text == *label) &&
                        (import.members.is_empty() || import.members.iter().any(|item| item.as_name.is_none() && item.name.text == *label)) &&
                        source.decls.iter().filter_map(|d| if let Decl::Export(e) = d { Some(e) } else { None })
                            .all(|e| e.items.iter().any(|item| matches!(item, ExportItem::Full(p) if p.parts() == [label.as_str()])))
                });
                adapters(key, sig.methods.len() > 1, sig.span, selected, &mut added);
            }
        }
        if !added.is_empty() {
            expanded.get_or_insert_with(|| modules.to_vec())[i]
                .decls
                .extend(added);
        }
    }
    expanded
}

pub(super) fn lower(mut decls: Vec<Decl>) -> Result<Vec<Decl>> {
    let mut shapes = Shapes::new();
    let mut rows = Rows::new();
    for d in &decls {
        match d {
            Decl::Data(data) if data.name.text.starts_with("$shape$") => {
                if let DataBody::Record { fields, .. } = &data.body {
                    let pairs = fields
                        .iter()
                        .filter_map(FieldDecl::as_field)
                        .map(|f| (f.name.clone(), f.ty.clone()))
                        .collect();
                    if shapes
                        .insert(data.name.text[7..].to_string(), pairs)
                        .is_some()
                    {
                        return Err(Error::at(data.span, "duplicate shape"));
                    }
                }
            }
            Decl::TypeAlias(a) if a.name.text.starts_with("$effects$") => {
                if let Type::Comp(row, _, _) = &a.rhs {
                    if rows
                        .insert(a.name.text[9..].to_string(), row.clone())
                        .is_some()
                    {
                        return Err(Error::at(a.span, "duplicate effect alias"));
                    }
                }
            }
            _ => {}
        }
    }
    decls.retain(|d| {
        !matches!(d,Decl::Data(data) if data.name.text.starts_with("$shape$"))
            && !matches!(d,Decl::TypeAlias(a) if a.name.text.starts_with("$effects$"))
    });
    for row in rows.values() {
        if row.tail.is_some() {
            return Err(Error::at(row.span, "effect alias must be closed"));
        }
        expand_row(row, &rows, &mut vec![])?;
    }
    let resolved = shapes
        .iter()
        .map(|(k, fs)| Ok((k.clone(), expand_fields(fs, &shapes, &mut vec![])?)))
        .collect::<Result<Shapes>>()?;
    let mut functions = BTreeMap::new();
    let mut views = BTreeMap::new();
    for d in &mut decls {
        if !rows.is_empty() {
            let mut status = Ok(());
            d.visit_types_mut(&mut |t| {
                if status.is_ok() {
                    status = effects(t, &rows)
                }
            });
            status?;
        }
        if let Decl::Data(DataDecl {
            body: DataBody::Record { fields, .. },
            ..
        }) = d
        {
            if fields
                .iter()
                .any(|f| f.as_field().is_some_and(|item| item.name.text == ".."))
            {
                let mut all = vec![];
                for f in std::mem::take(fields) {
                    if let Some(item) = f.as_field().filter(|item| item.name.text == "..") {
                        let group = resolved
                            .get(head(&item.ty).unwrap_or(""))
                            .ok_or_else(|| Error::at(item.span, "unknown shape"))?;
                        all.extend(
                            group
                                .iter()
                                .map(|(n, ty)| field(&n.text, ty.clone(), n.span)),
                        );
                    } else {
                        all.push(f);
                    }
                }
                *fields = all;
            }
        }
        if let Decl::ValueSig { name, ty, span, .. } = d {
            let groups = signature(ty, &resolved)?;
            if groups.is_empty() {
                continue;
            }
            for view in &groups {
                let (prior, _) = views
                    .entry(view.key.clone())
                    .or_insert((view.clone(), *span));
                prior.update |= view.update;
            }
            functions.insert(name.text.clone(), groups);
        }
    }
    if views.is_empty() {
        return Ok(decls);
    }
    for d in &mut decls {
        if let Decl::Equation { eq, .. } = d {
            if let Some(groups) = functions.get(&eq.name.text) {
                for view in groups.iter().rev() {
                    wrap(std::sync::Arc::make_mut(eq), view);
                }
            }
        }
    }
    let mut generated = vec![];
    for (_, (view, sp)) in views {
        generate(view, sp, &decls, &mut generated);
    }
    decls.extend(generated);
    Ok(decls)
}
