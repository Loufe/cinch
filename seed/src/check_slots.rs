//! Resolve surface slot applications after building module scopes. All later
//! consumers, including the alias dependency graph, see positional types.
use super::{Checker, CollectedModuleState};
use crate::ast::{
    ConPath, Decl, Name, NamedApplication, RefKind, Span, Specificity, Type, TypeBinder,
};
use crate::ast::{Module, TypeSlot};
use crate::interface::{Iface, JsonValue as J};
use crate::{Error, Result};
use std::collections::{BTreeMap, HashMap};

type Owner = (String, String);

#[derive(Default)]
struct Remainders {
    hidden: Vec<TypeBinder>,
    names: std::collections::BTreeSet<String>,
    groups: HashMap<String, BTreeMap<String, (String, Name)>>,
}

fn display(ty: &Type) -> Result<String> {
    crate::type_expr::render(ty, &mut Default::default())
}

impl Remainders {
    fn bind(&mut self, rest: &Name, omitted: &[&TypeBinder]) -> Result<BTreeMap<String, Type>> {
        let mut shape = BTreeMap::new();
        for p in omitted {
            let kind = display(p.ann.as_ref().expect("explicit slot kind"))?;
            shape.insert(p.name.text.clone(), kind);
        }
        let previous = self.groups.get(&rest.text);
        if let Some(old) = previous {
            let differences = old
                .keys()
                .chain(shape.keys())
                .filter(|k| old.get(*k).map(|p| &p.0) != shape.get(*k))
                .cloned()
                .collect::<std::collections::BTreeSet<_>>();
            if !differences.is_empty() {
                return Err(Error::at(
                    rest.span,
                    format!(
                        "incompatible type remainder ..{}: differing slots {}",
                        rest.text,
                        differences.into_iter().collect::<Vec<_>>().join(", ")
                    ),
                ));
            }
        }
        let mut group = BTreeMap::new();
        let mut values = BTreeMap::new();
        for p in omitted {
            let label = &p.name.text;
            let name = if let Some(old) = previous {
                old[label].1.clone()
            } else {
                // Interface schemes must round-trip through the source lexer.
                let mut text = format!("slot-{}-{label}", self.hidden.len());
                while !self.names.insert(text.clone()) {
                    text.push_str("-r");
                }
                let name = Name::new(text, rest.span);
                self.hidden.push(TypeBinder {
                    name: name.clone(),
                    ann: p.ann.clone(),
                    specificity: Specificity::Inferred,
                    slot: None,
                });
                name
            };
            group.insert(label.clone(), (shape[label].clone(), name.clone()));
            values.insert(label.clone(), Type::Var(name, rest.span));
        }
        if !rest.text.is_empty() {
            self.groups.insert(rest.text.clone(), group);
        }
        Ok(values)
    }
}

impl Checker {
    fn slot_owner(&self, path: &ConPath) -> Result<Owner> {
        if let Some(alias) = self.lookup_type_alias_path(path) {
            return Ok((alias.module, alias.name));
        }
        let ty = self
            .lookup_type_path(path)
            .map_err(|e| Error::at(path.span(), e.message))?;
        Ok((ty.module, ty.name))
    }

    fn expand_slots(
        &self,
        app: &NamedApplication,
        site: Span,
        scope: Option<&mut Remainders>,
    ) -> Result<Type> {
        let owner = self.slot_owner(&app.head)?;
        let params = self
            .interface_binders
            .get(&owner)
            .filter(|ps| ps.first().is_some_and(|p| p.slot.is_some()))
            .ok_or_else(|| Error::at(site, format!("{} has no named type parameters", owner.1)))?;
        let mut values = BTreeMap::new();
        for (field, value) in &app.fields {
            if !params.iter().any(|p| p.name.text == field.text) {
                return Err(Error::at(
                    field.span,
                    format!("unknown type argument {} for {}", field.text, owner.1),
                ));
            }
            values.insert(field.text.clone(), value.clone());
        }
        let omitted: Vec<_> = params
            .iter()
            .filter(|p| !values.contains_key(&p.name.text))
            .collect();
        if let Some(rest) = &app.rest {
            let scope = scope.ok_or_else(|| {
                Error::at(rest.span, "type remainder requires a function signature")
            })?;
            values.extend(scope.bind(rest, &omitted)?);
        } else {
            let missing: Vec<_> = omitted
                .iter()
                .filter(|p| p.slot.as_ref().unwrap().default.is_none())
                .map(|p| p.name.text.as_str())
                .collect();
            if !missing.is_empty() {
                let hint = if scope.is_some() {
                    " (use .. to quantify the remaining slots)"
                } else {
                    ""
                };
                return Err(Error::at(
                    site,
                    format!(
                        "missing required type arguments for {}: {}{}",
                        owner.1,
                        missing.join(", "),
                        hint
                    ),
                ));
            }
        }
        let mut result = Type::Con(app.head.clone(), site);
        for p in params {
            if !values.contains_key(&p.name.text) {
                let mut default = p.slot.as_ref().unwrap().default.clone().unwrap();
                // Postorder traversal substitutes simultaneously. A caller's
                // variable is never reinterpreted in the declaration scope.
                default.visit_mut(&mut |node| {
                    if let Type::Var(n, _) = node {
                        if let Some(actual) = values.get(&n.text) {
                            *node = actual.clone();
                        }
                    }
                });
                values.insert(p.name.text.clone(), default);
            }
            result = Type::App(
                Box::new(result),
                Box::new(values[&p.name.text].clone()),
                site,
            );
        }
        Ok(result)
    }

    fn lower_slot_signature(&self, ty: &mut Type, inherited: &[String]) -> Result<bool> {
        let mut changed = false;
        let mut scope = Remainders::default();
        scope.names.extend(inherited.iter().cloned());
        ty.visit_mut(&mut |node| match node {
            Type::Named(..) => changed = true,
            Type::Var(n, _) => {
                scope.names.insert(n.text.clone());
            }
            Type::Forall(ps, _, _) => {
                changed |= ps.iter().any(|p| p.name.text == "..");
                scope.names.extend(ps.iter().map(|p| p.name.text.clone()));
            }
            _ => {}
        });
        if !changed {
            return Ok(false);
        }
        let mut status = Ok(());
        ty.visit_mut(&mut |node| {
            if let Type::Named(app, site) = node {
                if status.is_ok() {
                    match self.expand_slots(app, *site, Some(&mut scope)) {
                        Ok(expanded) => *node = expanded,
                        Err(err) => status = Err(err),
                    }
                }
            }
        });
        status?;
        let mut status = Ok(());
        // Resolve projections only after collecting every group. A projection
        // may precede the argument that introduces its remainder.
        if !scope.groups.is_empty() {
            ty.visit_mut(&mut |node| {
                let Type::Proj(base, label, site) = node else { return };
                let Type::Var(key, _) = base.as_ref() else { return };
                let Some(group) = scope.groups.get(&key.text) else { return };
                if let Some((_, name)) = group.get(&label.text) {
                    *node = Type::Var(name.clone(), *site);
                } else {
                    status = Err(Error::at(label.span, format!("unknown slot {}.{}", key.text, label.text)));
                }
            });
            status?;
        }
        if let Type::Forall(binders, body, _) = ty {
            if binders.last().is_some_and(|p| p.name.text == "..") {
                binders.pop();
                let mut bound = inherited.to_vec();
                bound.extend(binders.iter().chain(&scope.hidden).map(|p| p.name.text.clone()));
                let mut inferred = self.collect_free_auto_binders(body, &bound);
                for p in &mut inferred { p.specificity = Specificity::Inferred; }
                binders.extend(inferred);
            }
            binders.extend(scope.hidden);
        } else if !scope.hidden.is_empty() {
            let mut vars = self.collect_free_auto_binders(ty, inherited);
            vars.retain(|b| !scope.hidden.iter().any(|h| h.name.text == b.name.text));
            vars.extend(scope.hidden);
            let site = ty.span();
            let body = std::mem::replace(ty, Type::Unit(site));
            *ty = Type::Forall(vars, Box::new(body), site);
        }
        Ok(true)
    }

    fn lower_slot_decl(&self, decl: &mut Decl) -> Result<bool> {
        let mut changed = false;
        match decl {
            Decl::Attributed { inner, .. } => return self.lower_slot_decl(inner),
            Decl::ValueSig { ty, .. } => return self.lower_slot_signature(ty, &[]),
            Decl::Signature(sig) => {
                let locals: Vec<_> = sig.params.iter().map(|b| b.name.text.clone()).collect();
                for (_, ty) in &mut sig.methods {
                    changed |= self.lower_slot_signature(ty, &locals)?;
                }
            }
            _ => {}
        }
        let mut status = Ok(());
        decl.visit_types_mut(&mut |node| {
            if let Type::Named(app, site) = node {
                changed = true;
                if status.is_ok() {
                    match self.expand_slots(app, *site, None) {
                        Ok(expanded) => *node = expanded,
                        Err(err) => status = Err(err),
                    }
                }
            }
        });
        status.map(|_| changed)
    }

    // Package headers and native bodies are written from the original module,
    // independently of the checker's flattened declaration list.
    pub(super) fn positional_source<'a>(
        &self,
        source: &'a Module,
    ) -> Result<std::borrow::Cow<'a, Module>> {
        if !self.slot_sources.contains(&source.name.text) {
            return Ok(std::borrow::Cow::Borrowed(source));
        }
        let mut expanded = source.clone();
        for decl in &mut expanded.decls {
            self.lower_slot_decl(decl)?;
        }
        Ok(std::borrow::Cow::Owned(expanded))
    }

    pub(super) fn import_slot_contracts(&mut self, iface: &Iface) -> Result<()> {
        let Some(J::Arr(entries)) = iface.exports.extra.get("type_slots") else {
            return Ok(());
        };
        let invalid = || Error::plain(format!("invalid type slot contract in {}", iface.module));
        for row in entries {
            let J::Obj(fields) = row else {
                return Err(invalid());
            };
            let Some(J::Str(owner)) = fields.get("identity") else {
                return Err(invalid());
            };
            let (home, name) = owner.rsplit_once('.').ok_or_else(invalid)?;
            let key = (home.to_owned(), name.to_owned());
            let Some(J::Arr(slots)) = fields.get("slots") else {
                return Err(invalid());
            };
            let Some(params) = self.interface_binders.get_mut(&key) else {
                continue;
            };
            if slots.len() != params.len() {
                return Err(invalid());
            }
            for (p, slot) in params.iter_mut().zip(slots) {
                let J::Obj(values) = slot else {
                    return Err(invalid());
                };
                let read = |s: &str| {
                    crate::type_expr::read(
                        s,
                        &crate::parser::FixityTable::new(),
                        p.name.span,
                        &Default::default(),
                    )
                };
                let Some(J::Str(label)) = values.get("name") else {
                    return Err(invalid());
                };
                if label != &p.name.text {
                    return Err(invalid());
                }
                let Some(J::Str(kind)) = values.get("kind") else {
                    return Err(invalid());
                };
                p.ann = Some(read(kind)?);
                let default = match values.get("default") {
                    Some(J::Null) => None,
                    Some(J::Str(s)) => Some(read(s)?),
                    _ => return Err(invalid()),
                };
                p.slot = Some(Box::new(TypeSlot { default }));
            }
            self.slot_contracts.insert(key, row.clone());
        }
        Ok(())
    }

    pub(super) fn lower_slot_uses(&mut self, state: &mut CollectedModuleState<'_>) -> Result<()> {
        let module = &state.module.name.text;
        self.build_scope(module, false);
        for (_, decl) in &mut state.flat {
            if !self.lower_slot_decl(decl)? {
                continue;
            }
            self.slot_sources.insert(module.clone());
            if let Decl::Equation { modifier: None, eq } = decl {
                if let Some(eqs) = state.module_eqs_by_name.get_mut(&eq.name.text) {
                    if let Some(saved) =
                        eqs.iter_mut().find(|saved| saved.name.span == eq.name.span)
                    {
                        *saved = (**eq).clone();
                    }
                }
            }
            if let Decl::TypeAlias(alias) = decl {
                let key = (module.clone(), alias.name.text.clone());
                if let Some(saved) = self.qualified_type_aliases.get_mut(&key) {
                    saved.rhs_ast = alias.rhs.clone();
                }
                if let Some(aliases) = self.type_aliases.get_mut(&alias.name.text) {
                    for saved in aliases.iter_mut().filter(|a| &a.module == module) {
                        saved.rhs_ast = alias.rhs.clone();
                    }
                }
            }
        }
        Ok(())
    }

    // A later declaration's default may itself still be written with
    // named arguments. Resolve it in the producer's scope before publishing
    // the contract, including any constructors introduced by expansion.
    #[crate::grows_stack]
    fn resolve_slot_default(
        &self,
        ty: &mut Type,
        label: &Name,
        earlier: &[String],
        visiting: &mut Vec<Owner>,
    ) -> Result<()> {
        let mut status = Ok(());
        ty.visit_mut(&mut |node| {
            if status.is_err() {
                return;
            }
            status = (|| {
                match node {
                    Type::Named(app, site) => {
                        let owner = self.slot_owner(&app.head)?;
                        if visiting.contains(&owner) {
                            return Err(Error::at(*site, "cyclic named type default"));
                        }
                        visiting.push(owner);
                        *node = self.expand_slots(app, *site, None)?;
                        self.resolve_slot_default(node, label, earlier, visiting)?;
                        visiting.pop();
                    }
                    Type::Var(n, site) if !earlier.contains(&n.text) => {
                        return Err(Error::at(
                            *site,
                            format!(
                                "default for {} may only refer to earlier slots: {}",
                                label.text, n.text
                            ),
                        ));
                    }
                    Type::Con(path, _) => {
                        if let Ok((home, symbol)) = self.slot_owner(path) {
                            if home != "<builtin>" {
                                path.segments.last().unwrap().record_binding(
                                    RefKind::Type,
                                    &home,
                                    &symbol,
                                );
                            }
                        }
                    }
                    _ => {}
                }
                Ok(())
            })();
        });
        status
    }

    pub(super) fn check_slot_defaults(&mut self, state: &CollectedModuleState<'_>) -> Result<()> {
        let module = &state.module.name.text;
        self.build_scope(module, false);
        for (_, decl) in &state.flat {
            let (name, binders) = match decl {
                Decl::Data(d) => (&d.name, &d.params),
                Decl::TypeAlias(d) => (&d.name, &d.params),
                _ => continue,
            };
            if !binders.first().is_some_and(|p| p.slot.is_some()) {
                continue;
            }
            let mut params = binders.clone();
            let mut earlier = Vec::new();
            for i in 0..params.len() {
                let (prefix, tail) = params.split_at_mut(i);
                let slot = &mut tail[0];
                if let Some(default) = slot.slot.as_mut().and_then(|s| s.default.as_mut()) {
                    if !matches!(&slot.ann, Some(Type::Con(p, _)) if p.parts() == ["Type"]) {
                        return Err(Error::at(
                            slot.name.span,
                            "only Type slots can have defaults",
                        ));
                    }
                    self.resolve_slot_default(default, &slot.name, &earlier, &mut Vec::new())?;
                    self.with_declared_parameter_kinds(prefix, |ck| {
                        ck.conv_type(default, &earlier)
                    })
                    .map_err(|e| {
                        Error::at(
                            default.span(),
                            format!("invalid default for {}: {}", slot.name.text, e.message),
                        )
                    })?;
                }
                earlier.push(slot.name.text.clone());
            }
            let slots = params
                .iter()
                .map(|p| {
                    let kind = display(p.ann.as_ref().expect("explicit slot kind"))?;
                    let default = p
                        .slot
                        .as_ref()
                        .and_then(|s| s.default.as_ref())
                        .map(display)
                        .transpose()?;
                    Ok(J::obj([
                        ("name", J::Str(p.name.text.clone())),
                        ("kind", J::Str(kind)),
                        ("default", default.map(J::Str).unwrap_or(J::Null)),
                    ]))
                })
                .collect::<Result<Vec<_>>>()?;
            let key = (module.clone(), name.text.clone());
            self.slot_contracts.insert(
                key.clone(),
                J::obj([
                    ("identity", J::Str(format!("{module}.{}", name.text))),
                    ("slots", J::Arr(slots)),
                ]),
            );
            self.interface_binders.insert(key, params);
        }
        Ok(())
    }
}
