//! Query-local answer sets for class goals with ordinary type slots. A substitution
//! merely refines the request. The regular resolver still selects and checks
//! every dictionary, records transfers and enforces coherence.
use super::*;
use std::rc::Rc;

#[derive(Clone)]
struct Consumer {
    // None completes the conjunction. A rule publishes to its generator.
    destination: Option<usize>,
    outputs: Vec<ClassApp>,
    pending: Vec<ClassApp>,
    depth: usize,
    height: usize,
}

struct Generator {
    variant: ClassApp,
    answers: HashMap<GoalKey128, Rc<Answer>>,
    order: Vec<Rc<Answer>>,
    consumers: Vec<Rc<Consumer>>,
}

struct Answer {
    variant: ClassApp,
    slots: usize,
    height: usize,
}

enum Job {
    Run(Consumer),
    Deliver(Rc<Consumer>, Rc<Answer>),
}

#[derive(Default)]
struct Search {
    ids: HashMap<GoalKey128, usize>,
    generators: Vec<Generator>,
    jobs: Vec<Job>,
    winner: Option<Vec<ClassApp>>,
    searched: Vec<String>,
}

// Exclude families, primitive evidence, refinement conditions, rows and
// regions. Such goals have additional dependencies beyond type slots.
fn supported_type(u: &Unifier, ty: &Ty, remaining: &mut usize) -> bool {
    if *remaining == 0 {
        return false;
    }
    *remaining -= 1;
    match ty {
        Ty::Adt(name, args) => {
            !u.is_type_family(name.as_str())
                && !name
                    .as_str()
                    .starts_with(crate::promote::PROMOTED_FN_PREFIX)
                && args.iter().all(|arg| supported_type(u, arg, remaining))
        }
        Ty::Tuple(args) => args.iter().all(|arg| supported_type(u, arg, remaining)),
        Ty::Fun(a, Mult::Many, row, b) if row.is_pure() => {
            supported_type(u, a, remaining) && supported_type(u, b, remaining)
        }
        Ty::Prim(_)
        | Ty::Int
        | Ty::Nat
        | Ty::Unit
        | Ty::Bool
        | Ty::Bytes
        | Ty::Sym
        | Ty::Meta(_) => true,
        _ => false,
    }
}

fn rename(goal: &ClassApp, fresh: &mut impl FnMut(MetaId) -> Ty) -> ClassApp {
    fn go(ty: &Ty, fresh: &mut impl FnMut(MetaId) -> Ty) -> Ty {
        match ty {
            Ty::Meta(m) => fresh(*m),
            Ty::Adt(name, args) => Ty::Adt(*name, args.iter().map(|t| go(t, fresh)).collect()),
            Ty::Tuple(items) => Ty::Tuple(items.iter().map(|t| go(t, fresh)).collect()),
            Ty::Fun(a, m, row, b) => Ty::Fun(
                Box::new(go(a, fresh)),
                *m,
                row.clone(),
                Box::new(go(b, fresh)),
            ),
            t => t.clone(),
        }
    }
    ClassApp {
        class: goal.class.clone(),
        args: goal.args.iter().map(|t| go(t, fresh)).collect(),
    }
}

fn variant(uni: &ResolverUni<'_>, goal: &ClassApp) -> Option<(GoalKey128, ClassApp, usize)> {
    if !uni.with_ref(|u| goal.args.iter().all(|ty| supported_type(u, ty, &mut 512))) {
        return None;
    }
    let mut state = CanonState::new(uni);
    let mut hash = GoalHasher128::new();
    state.write_class_app(goal, &mut hash);
    let mut ids = HashMap::new();
    let canonical = rename(goal, &mut |id| {
        let n = ids.len();
        Ty::Meta(*ids.entry(id).or_insert(MetaId(n)))
    });
    Some((hash.finish(), canonical, ids.len()))
}

fn unify(uni: &mut ResolverUni<'_>, a: &ClassApp, b: &ClassApp) -> bool {
    a.class == b.class
        && a.args.len() == b.args.len()
        && a.args
            .iter()
            .zip(&b.args)
            .all(|(x, y)| uni.unify(x, y).is_ok())
}

impl Consumer {
    // Freeze substitutions before rolling a trial back. All fresh variables
    // are allocated outside the trial and live until the whole search ends.
    fn freeze(&mut self, uni: &ResolverUni<'_>) {
        for goal in self.pending.iter_mut().chain(&mut self.outputs) {
            *goal = uni.zonk_class(goal);
        }
    }
}

impl Search {
    // Both algorithms enumerate identical admissible heads. The callback
    // sees each substitution before rollback, never an escaping trial.
    fn trials(
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        goal: &ClassApp,
        mut emit: impl FnMut(&ResolverUni<'_>, Vec<ClassApp>) -> Option<()>,
    ) -> Option<()> {
        let class = &goal.class;
        if checker.is_capability(class)
            || matches!(
                class.as_str(),
                "HasField"
                    | "Is"
                    | "Compose"
                    | "Copy"
                    | "Kernel"
                    | "Share"
                    | "Boxed"
                    | "Nonempty"
                    | "Runtime"
                    | "Concurrent"
                    | "Direct"
                    | "ParSafe"
                    | crate::known::FROM_MAP
                    | crate::known::FROM_LIST
            )
        {
            return None;
        }
        let indices = checker.resolution_class_indices(class).unwrap_or_default();
        for &idx in indices {
            let inst = &checker.resolution_instances()[idx];
            if !inst.implicit && checker.self_instance != Some(idx) {
                continue;
            }
            if inst.base
                || !inst.prop_params.is_empty()
                || !inst.val_params.is_empty()
                || !inst.region_params.is_empty()
                || !inst.row_params.is_empty()
                || !inst.method_obligs.is_empty()
            {
                return None;
            }
            let params: HashMap<_, _> = inst
                .params
                .iter()
                .map(|p| (p.clone(), uni.fresh()))
                .collect();
            let head = Checker::subst_class(&inst.target, &params);
            if !uni.with_ref(|u| head.args.iter().all(|t| supported_type(u, t, &mut 512))) {
                return None;
            }
            let trial = uni.snapshot();
            let matched = unify(uni, goal, &head);
            if matched {
                let mut pending = Vec::new();
                for item in inst.ctx.iter().rev() {
                    let InstCtx::Dict(_, c) = item else {
                        uni.rollback_to(trial);
                        return None;
                    };
                    pending.push(Checker::subst_class(c, &params));
                }
                let result = emit(uni, pending);
                uni.rollback_to(trial);
                result?;
            } else {
                uni.rollback_to(trial);
            }
        }
        Some(())
    }

    // Only nesting, never the number of earlier siblings, determines
    // discovery depth. Height separately bounds growing recursive answers.
    fn expand(
        &mut self,
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        goal: &ClassApp,
        id: usize,
        depth: usize,
    ) -> Option<()> {
        if depth >= 64 {
            return None;
        }
        self.searched.push(goal.class.clone());
        Self::trials(checker, uni, goal, |u, pending| {
            let mut job = Consumer {
                destination: Some(id),
                outputs: vec![goal.clone()],
                pending,
                depth: depth + 1,
                height: 1,
            };
            job.freeze(u);
            self.jobs.push(Job::Run(job));
            Some(())
        })
    }

    // A covering goal binds every variable in the conjunction. Probe the
    // other domains with each row of that goal instead of generating their
    // Cartesian product. None means use the general worklist. Some(None)
    // means the finite join completed with zero or multiple assignments.
    fn join_facts(
        &mut self,
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        roots: &[ClassApp],
    ) -> Option<Option<Vec<ClassApp>>> {
        if roots.len() < 2 {
            return None;
        }
        let slots: Vec<HashSet<_>> = roots
            .iter()
            .map(|goal| goal.args.iter().flat_map(|ty| uni.free_metas(ty)).collect())
            .collect();
        let all: HashSet<_> = slots.iter().flatten().copied().collect();
        if all.is_empty() || !slots.contains(&all) {
            return None;
        }
        // Avoid opening recursive generators speculatively.
        if roots.iter().any(|g| {
            checker
                .resolution_class_indices(&g.class)
                .unwrap_or_default()
                .iter()
                .any(|&i| !checker.resolution_instances()[i].ctx.is_empty())
        }) {
            return None;
        }

        // Index a variant once, retaining the actual ground type to check
        // every hash hit. A collision always falls back to ordinary search.
        let mut domains = HashMap::new();
        let mut keys = Vec::with_capacity(roots.len());
        let mut anchor = None;
        for (i, goal) in roots.iter().enumerate() {
            let (key, shape, _) = variant(uni, goal)?;
            keys.push(key);
            let (existing, rows) = match domains.entry(key) {
                std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::hash_map::Entry::Vacant(e) => {
                    self.searched.push(goal.class.clone());
                    let mut rows = HashMap::new();
                    Self::trials(checker, uni, goal, |u, pending| {
                        if !pending.is_empty() {
                            return None;
                        }
                        let head = u.zonk_class(goal);
                        let (key, _, count) = variant(u, &head)?;
                        if count != 0 {
                            return None;
                        }
                        if let Some(old) = rows.get(&key) {
                            if old != &head {
                                return None;
                            }
                        } else {
                            rows.insert(key, head);
                        }
                        Some(())
                    })?;
                    e.insert((shape.clone(), rows))
                }
            };
            if *existing != shape {
                return None;
            }
            if slots[i] == all && anchor.is_none_or(|(_, size)| rows.len() < size) {
                anchor = Some((i, rows.len()));
            }
        }

        let (source, _) = anchor?;
        let mut winner = None;
        for row in domains[&keys[source]].1.values() {
            let trial = uni.snapshot();
            let matched = unify(uni, &roots[source], row);
            let projected: Vec<_> = roots.iter().map(|g| uni.zonk_class(g)).collect();
            uni.rollback_to(trial);
            if !matched {
                return None;
            }
            let mut accept = true;
            for (goal, domain) in projected.iter().zip(&keys) {
                let (key, _, count) = variant(uni, goal)?;
                if count != 0 {
                    return None;
                }
                match domains[domain].1.get(&key) {
                    None => {
                        accept = false;
                        break;
                    }
                    Some(old) if old != goal => return None,
                    _ => {}
                }
            }
            if accept && winner.replace(projected).is_some() {
                return Some(None);
            }
        }
        Some(winner)
    }

    fn subscribe(
        &mut self,
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        waiter: Consumer,
    ) -> Option<()> {
        let goal = waiter.pending.last()?;
        let (key, shape, _) = variant(uni, goal)?;
        if let Some(&id) = self.ids.get(&key) {
            let generator = &mut self.generators[id];
            if generator.variant != shape {
                return None;
            }
            let waiter = Rc::new(waiter);
            for answer in &generator.order {
                self.jobs.push(Job::Deliver(waiter.clone(), answer.clone()));
            }
            generator.consumers.push(waiter);
        } else {
            let id = self.generators.len();
            self.ids.insert(key, id);
            self.generators.push(Generator {
                variant: shape,
                answers: HashMap::new(),
                order: Vec::new(),
                consumers: Vec::new(),
            });
            self.expand(checker, uni, goal, id, waiter.depth)?;
            self.generators[id].consumers.push(Rc::new(waiter));
        }
        Some(())
    }

    fn publish(&mut self, uni: &ResolverUni<'_>, job: Consumer) -> Option<()> {
        let Some(id) = job.destination else {
            for goal in &job.outputs {
                if variant(uni, goal)?.2 != 0 {
                    return None;
                }
            }
            if self
                .winner
                .as_ref()
                .is_some_and(|prior| prior != &job.outputs)
            {
                return None;
            }
            self.winner = Some(job.outputs);
            return Some(());
        };
        let (key, shape, slots) = variant(uni, &job.outputs[0])?;
        let generator = &mut self.generators[id];
        if let Some(existing) = generator.answers.get(&key) {
            return (existing.variant == shape).then_some(());
        }
        let answer = Rc::new(Answer {
            variant: shape,
            slots,
            height: job.height,
        });
        generator.answers.insert(key, answer.clone());
        generator.order.push(answer.clone());
        for waiter in &generator.consumers {
            self.jobs.push(Job::Deliver(waiter.clone(), answer.clone()));
        }
        Some(())
    }

    fn run(
        &mut self,
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        roots: Vec<ClassApp>,
    ) -> Option<Vec<ClassApp>> {
        if let Some(result) = self.join_facts(checker, uni, &roots) {
            return result;
        }
        self.jobs.push(Job::Run(Consumer {
            destination: None,
            pending: roots.iter().rev().cloned().collect(),
            outputs: roots,
            depth: 0,
            height: 0,
        }));
        // A truncated search cannot prove uniqueness. Keep the existing
        // ambiguity or cycle diagnostic if a search grows without bound.
        for _ in 0..4096 {
            match self.jobs.pop() {
                None => return self.winner.take(),
                Some(Job::Run(job)) if job.pending.is_empty() => self.publish(uni, job)?,
                Some(Job::Run(job)) => self.subscribe(checker, uni, job)?,
                Some(Job::Deliver(waiter, answer)) => {
                    let mut next = (*waiter).clone();
                    let goal = next.pending.pop()?;
                    let fresh: Vec<_> = (0..answer.slots).map(|_| uni.fresh()).collect();
                    let head = rename(&answer.variant, &mut |id| fresh[id.0].clone());
                    let trial = uni.snapshot();
                    let matched = unify(uni, &goal, &head);
                    if matched {
                        next.freeze(uni);
                    }
                    uni.rollback_to(trial);
                    if matched {
                        next.height = next.height.max(answer.height + 1);
                        if next.height > 64 {
                            return None;
                        }
                        self.jobs.push(Job::Run(next));
                    }
                }
            }
        }
        None
    }
}

pub(super) fn eligible(checker: &Checker, uni: &ResolverUni<'_>) -> bool {
    !checker.provisional_declarations
        && checker.literal_pends.is_empty()
        && checker.pending_optics.is_empty()
        && uni.with_ref(|u| u.active_reprs.is_empty())
}

pub(super) fn improve(
    checker: &Checker,
    uni: &mut ResolverUni<'_>,
    goals: &[ClassApp],
    searches: &mut Vec<(String, String)>,
) -> bool {
    if !eligible(checker, uni) || !goals.iter().any(|g| WaitingGoals::key(uni, g).is_some()) {
        return false;
    }
    let roots = goals.iter().map(|g| uni.zonk_class(g)).collect();
    let mut search = Search::default();
    let outer = uni.snapshot();
    let result = search.run(checker, uni, roots);
    uni.rollback_to(outer);
    for class in search.searched {
        checker.record_instance_search(&class, "*");
        searches.push((class, "*".into()));
    }
    let Some(answer) = result else { return false };
    let trial = uni.snapshot();
    if goals.iter().zip(&answer).all(|(g, h)| unify(uni, g, h)) {
        uni.commit(trial);
        true
    } else {
        uni.rollback_to(trial);
        false
    }
}
