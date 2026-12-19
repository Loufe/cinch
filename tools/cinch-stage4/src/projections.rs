//! Keep the exact field mapping for each constructor pattern and the
//! intersection of those mappings for projections of unknown variants.
use crate::{ast_slab::*, check::{GlobalDefInfo, GlobalId, ModuleScope}, cpu_lex::CpuTokenSlab};
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum TypeName {
    Declared(GlobalId),
    Primitive(u64),
    // Resolve composite fields with the signature pass in their defining scope.
    Composite(u32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Field {
    Parameter(usize),
    Named(TypeName),
    Recursive,
    Unknown,
}

pub(crate) fn named_type(scope: &ModuleScope, ast: &AstSlab, tokens: &CpuTokenSlab, i: usize) -> Option<GlobalId> {
    match *ast.tag.get(i)? {
        AST_TY_CON => scope.resolve(tokens.hash[ast.tok[i] as usize]),
        AST_TY_QUAL => scope.qualified(tokens.hash[ast.data_a[i] as usize], tokens.hash[ast.data_b[i] as usize]),
        _ => None,
    }
}

fn application(ast: &AstSlab, tokens: &CpuTokenSlab, mut node: usize) -> Option<(u64, Vec<u64>)> {
    let mut args = Vec::new();
    while ast.tag.get(node) == Some(&AST_TY_APP) {
        let arg = ast.data_b[node] as usize;
        if ast.tag.get(arg) != Some(&AST_TY_VAR) { return None; }
        let name = tokens.hash[ast.tok[arg] as usize];
        if args.contains(&name) { return None; }
        args.push(name);
        node = ast.data_a[node] as usize;
    }
    if ast.tag.get(node) != Some(&AST_TY_CON) { return None; }
    args.reverse();
    Some((tokens.hash[ast.tok[node] as usize], args))
}

pub(crate) fn collect(ast: &AstSlab, tokens: &CpuTokenSlab, defs: &[GlobalDefInfo], scopes: &[ModuleScope]) -> (HashMap<u32, Vec<Field>>, HashMap<u32, Vec<Field>>) {
    let mut variants = HashMap::new();
    let mut fields = HashMap::<u32, Vec<Field>>::new();
    for def in defs {
        if def.decl_tag != AST_DATA_CTOR || def.arity == 0 { continue; }
        let parent = &ast.decl_metas[def.decl_idx as usize];
        let scope = &scopes[def.mod_id as usize];
        let slots = fields.entry(def.decl_idx).or_default();
        let ctor = def.root_node as usize;
        let mut inputs = Vec::new();
        let mut result = None;
        if ast.data_b[ctor] == 1 {
            let mut ty = ast.extra[ast.data_a[ctor] as usize] as usize;
            while ast.tag.get(ty) == Some(&AST_TY_ARROW) {
                inputs.push(ast.data_a[ty] as usize);
                ty = ast.data_b[ty] as usize;
            }
            result = application(ast, tokens, ty).filter(|(head, _)| *head == parent.name_hash);
        }
        let mut variant = Vec::with_capacity(def.arity as usize);
        for i in 0..def.arity as usize {
            let mut field = Field::Unknown;
            if let (Some((_, params)), Some(&arg)) = (&result, inputs.get(i)) {
                if ast.tag.get(arg) == Some(&AST_TY_VAR) {
                    let var = tokens.hash[ast.tok[arg] as usize];
                    if let Some(position) = params.iter().position(|&v| v == var) {
                        field = Field::Parameter(position);
                    }
                } else if application(ast, tokens, arg) == result {
                    field = Field::Recursive;
                } else if matches!(ast.tag.get(arg), Some(&AST_TY_APP) | Some(&AST_TY_TUPLE)) {
                    field = Field::Named(TypeName::Composite(arg as u32));
                } else if let Some(id) = named_type(scope, ast, tokens, arg) {
                    field = Field::Named(TypeName::Declared(id));
                } else if ast.tag.get(arg) == Some(&AST_TY_CON) {
                    // Builtins have no defining module. Preserve their spelling
                    // for class selection even when their machine reps coincide.
                    let name = tokens.hash[ast.tok[arg] as usize];
                    if crate::check::prim_type_from_hash(name).is_some() {
                        field = Field::Named(TypeName::Primitive(name));
                    }
                }
            }
            variant.push(field);
            if i == slots.len() { slots.push(field); }
            else if slots[i] != field { slots[i] = Field::Unknown; }
        }
        variants.insert(def.def_id, variant);
    }
    (fields, variants)
}
