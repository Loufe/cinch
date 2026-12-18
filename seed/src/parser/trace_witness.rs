//! Lower witness lists to ordinary constrained dictionary applications.
//! Each visitor eliminates an existential only by matching its own nominal
//! constructor. A wire key never participates in evidence selection.
use super::*;

fn var(qualifier: Option<&str>, name: &str, span: Span) -> Term {
    Term::Var(VarPath {
        quals: qualifier.into_iter().map(|q| Name::new(q, span)).collect(),
        name: Name::new(name, span),
    })
}

// Keep short names stable. Lengths delimit path segments even when
// aliases contain digits or underscores. The lower-case prefix cannot
// collide with an unqualified signature (which starts with a capital).
fn witness_suffix(sig: &str) -> String {
    if !sig.contains('/') { return sig.to_owned(); }
    let mut suffix = String::from("q");
    for segment in sig.split('/') {
        suffix.push_str(&segment.len().to_string());
        suffix.push_str(segment);
    }
    suffix
}

impl Parser<'_> {
    fn witness_signature(&mut self) -> Result<String> {
        Ok(self.parse_con_path()?.parts().join("/"))
    }

    pub(super) fn witness_pack(&mut self, span: Span) -> Result<Term> {
        self.expect(&Tok::LBrace, "`{` opening witness list")?;
        let mut seen = std::collections::BTreeSet::new();
        let mut items = Vec::new();
        loop {
            let sig = self.witness_signature()?;
            self.witness_signatures.insert(sig.clone());
            if !seen.insert(sig.clone()) {
                return Err(Error::at(span, format!("duplicate witness `{sig}`")));
            }
            items.push(Term::App(
                Box::new(var(None, &format!("packTrace{}", witness_suffix(&sig)), span)),
                vec![var(None, "$witness-value", span)],
                span,
            ));
            if !self.at(&Tok::Comma) {
                break;
            }
            self.bump();
        }
        self.expect(&Tok::RBrace, "`}` closing witness list")?;
        Ok(Term::Lam(
            vec![Pat::Var(Name::new("$witness-value", span), span)],
            Box::new(Term::List(items, span)),
            span,
        ))
    }

    pub(super) fn witnessed(pack: Term, value: Term, span: Span) -> Term {
        Term::App(
            Box::new(var(Some("cinchTraceSupport"), "witnessed", span)),
            vec![pack, value],
            span,
        )
    }

    pub(super) fn witnessed_throw(&mut self, throw: Term, span: Span) -> Result<Term> {
        let pack = self.witness_pack(span)?;
        let value = self.parse_postfix()?;
        // Bind once, retaining the original throw operation for its
        // linearity and handler checks. Only the cold pad constructs evidence.
        let error = var(None, "$witness-error", span);
        let meta = Self::meta_statement(Self::witnessed(pack, error.clone(), span), span);
        let raise = DoStmt::Expr {
            term: Term::App(Box::new(throw), vec![error], span),
            span,
        };
        Ok(Term::Case(
            Box::new(value),
            vec![Alt::Arm(AltArm {
                pat: Pat::Var(Name::new("$witness-error", span), span),
                body: Term::Do {
                    provider: None,
                    stmts: vec![meta, raise],
                    span,
                },
                attrs: Vec::new(),
                guard: None,
                guard_attrs: Vec::new(),
                span,
            })],
            span,
        ))
    }

    pub(super) fn witness_query(&mut self, span: Span) -> Result<Term> {
        let sig = self.witness_signature()?;
        Ok(var(None, &format!("visitTrace{}", witness_suffix(&sig)), span))
    }

    pub(super) fn add_witness_decls(&mut self, decls: &mut Vec<Decl>) -> Result<()> {
        if self.witness_signatures.is_empty() {
            return Ok(());
        }
        let mut source = String::from(
            "import effect/throw as cinchTraceSupport\nimport data/trace as cinchTraceQuery\n\
             import data/option as cinchTraceOption\nimport data/list as cinchTraceList\n",
        );
        // The capturing module owns the constructor. An importing catch
        // uses the same visitor, without extending Witness a second time.
        let explicit = decls.iter().any(|d| matches!(d, Decl::Export(_)));
        // Use the full parsed path in constraints and a single identifier in generated names.
        for sig in std::mem::take(&mut self.witness_signatures) {
            let suffix = witness_suffix(&sig);
            if explicit {
                source.push_str(&format!("export visitTrace{suffix}\n"));
            }
            source.push_str(&format!(
                r#"
extend cinchTraceSupport/Witness | TraceWitness{suffix} (forall r. (forall a. {sig} a => a -> r) -> r)
packTrace{suffix}: forall e. {sig} e => e -> cinchTraceSupport/Witness
packTrace{suffix} e = TraceWitness{suffix} (\visit -> visit e)
visitTrace{suffix}: forall r. cinchTraceSupport/Trace -> (forall a. {sig} a => a -> r) -> cinchTraceList/List r
visitTrace{suffix} tr visit = cinchTraceQuery/visit-witnesses tr (\w -> case w of
  TraceWitness{suffix} run -> cinchTraceOption/Some (run visit)
  _ -> cinchTraceOption/None)
"#
            ));
        }
        let tokens = crate::layout::layout(crate::lexer::lex(&source)?)?;
        let generated = Parser::new(&tokens).parse_file_module(false)?;
        decls.extend(generated.decls);
        Ok(())
    }
}
