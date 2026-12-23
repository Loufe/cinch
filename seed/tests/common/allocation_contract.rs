//! A caller explicitly identifies the permitted exceptional returns.
//! Only the tested entry's CFG can receive exemptions. Every reachable
//! callee must satisfy the ordinary check on all of its paths.
use crate::inspection::Graph;
use std::collections::{HashMap, HashSet};

/// Return an error if there is an allocation or an unverified call on a
/// potentially ordinary path. This includes shared prefixes and cycles.
pub fn no_alloc_on_success(
    graph: &Graph,
    root: &str,
    exceptional_returns: &[&str],
) -> Result<(), String> {
    let blocks = graph.blocks(root)?;
    let entry = blocks
        .first()
        .ok_or_else(|| format!("{root}: empty body"))?
        .0;
    let index: HashMap<_, _> = blocks
        .into_iter()
        .map(|(name, lines, successors)| (name, (lines, successors)))
        .collect();
    let mut predecessors = HashMap::<_, Vec<_>>::new();
    let mut remaining = HashMap::new();
    let mut returns = HashSet::new();
    let mut todo = vec![entry];
    while let Some(block) = todo.pop() {
        if remaining.contains_key(block) {
            continue;
        }
        let &(lines, edges) = index
            .get(block)
            .ok_or_else(|| format!("{root}: missing successor {block}"))?;
        remaining.insert(block, edges.len());
        if edges.is_empty()
            && lines
                .iter()
                .any(|line| line.trim_start().starts_with("ret "))
        {
            returns.insert(block);
        }
        for next in edges {
            predecessors.entry(next.as_str()).or_default().push(block);
            todo.push(next.as_str());
        }
    }

    // Least fixed point, starting solely with the named returns. Counting
    // successor edges once keeps the reverse traversal linear, including
    // joins and repeated destinations of a switch. A loop with an optional
    // exceptional exit remains checked even when it cannot reach success.
    let mut exempt = HashSet::new();
    for &exit in exceptional_returns {
        if !returns.contains(exit) {
            return Err(format!("{root}: {exit} is not a reachable return"));
        }
        if exempt.insert(exit) {
            todo.push(exit);
        }
    }
    if returns.is_subset(&exempt) {
        return Err(format!("{root}: no reachable ordinary return"));
    }
    while let Some(exit) = todo.pop() {
        if let Some(incoming) = predecessors.get(exit) {
            for &block in incoming {
                let left = remaining.get_mut(block).unwrap();
                *left -= 1;
                if *left == 0 && exempt.insert(block) {
                    todo.push(block);
                }
            }
        }
    }
    if !exempt.is_empty() && graph.reenters(root)? {
        return Err(format!(
            "{root}: exceptional returns require a non-reentrant root"
        ));
    }

    // An unresolved call cannot establish a no-allocation contract.
    let findings = graph.inspect_where(root, |function, block| {
        function != root || !exempt.contains(block)
    })?;
    if findings.is_empty() {
        return Ok(());
    }
    let reasons = findings
        .iter()
        .map(|f| {
            format!(
                "{:?} via {} -> {} in {} at {}",
                f.kind,
                f.path.join(" -> "),
                f.target,
                f.block,
                f.line
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    Err(format!("{root}: no-allocation contract failed\n{reasons}"))
}
