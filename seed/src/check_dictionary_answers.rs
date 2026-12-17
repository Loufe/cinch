//! Query-local answer sets for ordinary nominal class goals. A substitution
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
    depth: usize,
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
fn nominal(u: &Unifier, ty: &Ty, remaining: &mut usize) -> bool {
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
                && args.iter().all(|arg| nominal(u, arg, remaining))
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
            t => t.clone(),
        }
    }
    ClassApp {
        class: goal.class.clone(),
        args: goal.args.iter().map(|t| go(t, fresh)).collect(),
    }
}

fn variant(uni: &ResolverUni<'_>, goal: &ClassApp) -> Option<(GoalKey128, ClassApp, usize)> {
    if !uni.with_ref(|u| goal.args.iter().all(|ty| nominal(u, ty, &mut 512))) {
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
    fn expand(
        &mut self,
        checker: &Checker,
        uni: &mut ResolverUni<'_>,
        goal: &ClassApp,
        id: usize,
        depth: usize,
    ) -> Option<()> {
        let class = &goal.class;
        if depth >= 64
            || checker.is_capability(class)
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
        self.searched.push(class.clone());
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
            if !uni.with_ref(|u| head.args.iter().all(|t| nominal(u, t, &mut 512))) {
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
                let mut job = Consumer {
                    destination: Some(id),
                    outputs: vec![goal.clone()],
                    pending,
                    depth: depth + 1,
                };
                job.freeze(uni);
                self.jobs.push(Job::Run(job));
            }
            uni.rollback_to(trial);
        }
        Some(())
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
            depth: job.depth,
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
        self.jobs.push(Job::Run(Consumer {
            destination: None,
            pending: roots.iter().rev().cloned().collect(),
            outputs: roots,
            depth: 0,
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
                        next.depth = next.depth.max(answer.depth + 1);
                        if next.depth > 64 {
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
