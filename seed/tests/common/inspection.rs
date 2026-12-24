//! Structural checks on the textual LLVM subset emitted by the Cinch compilers.
//! See design/generated-code-inspection.md for the inspection boundary.
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Debug, PartialEq, Eq)]
pub enum Kind {
    Allocation,
    Partial,
    Indirect,
    External,
}

#[derive(Debug)]
pub struct Finding {
    pub path: Vec<String>,
    pub block: String,
    pub line: String,
    pub target: String,
    pub kind: Kind,
}

#[derive(Debug, Default, PartialEq)]
struct Block {
    label: String,
    lines: Vec<String>,
    successors: Vec<String>,
}

#[derive(Default)]
pub struct Graph {
    functions: BTreeMap<String, Function>,
    modules: usize,
}

struct Function {
    module: usize,
    blocks: Vec<Block>,
}

// Cinch emits both bare names and quoted byte escapes.
fn symbol(input: &str) -> Result<(String, &str), String> {
    if let Some(quoted) = input.strip_prefix('"') {
        let (mut name, rest) = quoted.split_once('"').ok_or("unfinished quoted name")?;
        let mut bytes = Vec::new();
        while let Some((prefix, suffix)) = name.split_once('\\') {
            bytes.extend_from_slice(prefix.as_bytes());
            let code = suffix.get(..2).ok_or("short name escape")?;
            bytes.push(u8::from_str_radix(code, 16).map_err(|e| e.to_string())?);
            name = &suffix[2..];
        }
        bytes.extend_from_slice(name.as_bytes());
        Ok((String::from_utf8(bytes).map_err(|e| e.to_string())?, rest))
    } else {
        let end = input
            .find(|c: char| !c.is_ascii_alphanumeric() && !"-.$_".contains(c))
            .unwrap_or(input.len());
        if end == 0 {
            return Err(format!("expected LLVM name in {input}"));
        }
        Ok((input[..end].to_owned(), &input[end..]))
    }
}

fn uncomment(line: &str) -> &str {
    let mut quoted = false;
    for (index, c) in line.char_indices() {
        match c {
            '"' => quoted = !quoted,
            ';' if !quoted => return line[..index].trim(),
            _ => {}
        }
    }
    line.trim()
}

fn instruction(line: &str) -> &str {
    let rhs = line.split_once(" = ").map_or(line, |(_, rhs)| rhs);
    ["tail ", "musttail ", "notail "]
        .iter()
        .find_map(|prefix| rhs.strip_prefix(prefix))
        .unwrap_or(rhs)
}

fn call(line: &str) -> Result<Option<(String, Option<Kind>)>, String> {
    let Some(args) = instruction(line).strip_prefix("call ") else {
        return Ok(None);
    };
    let index = args
        .find(['@', '%'])
        .ok_or_else(|| format!("unsupported call {line}"))?;
    let (name, rest) = symbol(&args[index + 1..])?;
    if !rest.trim_start().starts_with('(') {
        return Err(format!("unsupported callee in {line}"));
    }
    let kind = if args.as_bytes()[index] == b'%' {
        Some(Kind::Indirect)
    } else if name.starts_with("cinch_alloc")
        || name.starts_with("cinch.typed.alloc.")
        || matches!(name.as_str(), "malloc" | "calloc" | "realloc")
    {
        Some(Kind::Allocation)
    } else if name == "__apply"
        || name.starts_with("__apply.")
        || name.starts_with("cinch.apply")
        || name.starts_with("cinch.typed.#apply.")
    {
        Some(Kind::Partial)
    } else {
        None
    };
    Ok(Some((name, kind)))
}

impl Graph {
    pub fn parse(ir: &str) -> Result<Self, String> {
        let mut graph = Self::default();
        graph.extend(ir)?;
        Ok(graph)
    }

    pub fn extend(&mut self, ir: &str) -> Result<(), String> {
        let module = self.modules;
        self.modules += 1;
        let mut lines = ir.lines().map(uncomment);
        while let Some(line) = lines.next() {
            if !line.starts_with("define ") {
                continue;
            }
            let (header, signature) = line.split_once('@').ok_or("missing function name")?;
            let (mut name, _) = symbol(signature)?;
            // Identically named internal helpers can have different bodies.
            if name.starts_with('[') {
                return Err(format!("reserved name {name}"));
            }
            if header
                .split_whitespace()
                .any(|w| matches!(w, "internal" | "private"))
            {
                name = format!("[{module}]{name}");
            }
            let mut blocks = Vec::new();
            let mut block = Block {
                label: "entry".into(),
                ..Default::default()
            };
            loop {
                let line = lines
                    .next()
                    .ok_or_else(|| format!("unfinished definition {name}"))?;
                if line.is_empty() {
                    continue;
                }
                if line == "}" {
                    blocks.push(block);
                    break;
                }
                if let Some(label) = line.strip_suffix(':') {
                    if !block.lines.is_empty() {
                        blocks.push(block)
                    }
                    block = Block {
                        label: symbol(label)?.0,
                        ..Default::default()
                    };
                    continue;
                }
                let op = instruction(line);
                if matches!(op.split_whitespace().next(), Some("br" | "switch")) {
                    let mut branch = line.to_owned();
                    if op.starts_with("switch ") && !line.contains(']') {
                        loop {
                            let case = lines.next().ok_or("unfinished switch")?;
                            branch.push(' ');
                            branch.push_str(case);
                            if case.contains(']') {
                                break;
                            }
                        }
                    }
                    for label in branch.split("label %").skip(1) {
                        block.successors.push(symbol(label)?.0)
                    }
                    if block.successors.is_empty() {
                        return Err(format!("no successors in {branch}"));
                    }
                    block.lines.push(branch);
                } else {
                    block.lines.push(line.to_owned());
                }
            }
            let labels: HashSet<_> = blocks.iter().map(|b| &b.label).collect();
            if labels.len() != blocks.len() {
                return Err(format!("duplicate label in {name}"));
            }
            for b in &blocks {
                if !matches!(
                    b.lines.last().and_then(|l| l.split_whitespace().next()),
                    Some("ret" | "unreachable" | "br" | "switch")
                ) {
                    return Err(format!(
                        "unsupported terminator in {name}/{}: {:?}",
                        b.label,
                        b.lines.last()
                    ));
                }
                if let Some(missing) = b.successors.iter().find(|l| !labels.contains(l)) {
                    return Err(format!("missing {missing} in {name}"));
                }
            }
            if self
                .functions
                .insert(name.clone(), Function { module, blocks })
                .is_some()
            {
                return Err(format!("duplicate definition for {name}"));
            }
        }
        Ok(())
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.functions.keys().map(String::as_str)
    }

    pub fn blocks(&self, func: &str) -> Result<Vec<(&str, &[String], &[String])>, String> {
        let blocks = self
            .functions
            .get(func)
            .ok_or_else(|| format!("missing worker {func}"))?;
        Ok(blocks
            .blocks
            .iter()
            .map(|b| {
                (
                    b.label.as_str(),
                    b.lines.as_slice(),
                    b.successors.as_slice(),
                )
            })
            .collect())
    }

    pub fn inspect(&self, root: &str) -> Result<Vec<Finding>, String> {
        self.inspect_where(root, |_, _| true)
    }

    /// Excluding a block prunes both its calls and its outgoing edges.
    pub fn inspect_where(
        &self,
        root: &str,
        include: impl Fn(&str, &str) -> bool,
    ) -> Result<Vec<Finding>, String> {
        self.walk(root, include).map(|(findings, _)| findings)
    }

    /// Only direct calls count. Check indirect and external findings separately.
    pub fn reenters(&self, root: &str) -> Result<bool, String> {
        self.walk(root, |_, _| true).map(|(_, recursive)| recursive)
    }

    fn walk(
        &self,
        root: &str,
        include: impl Fn(&str, &str) -> bool,
    ) -> Result<(Vec<Finding>, bool), String> {
        let mut recursive = false;
        let mut found = Vec::new();
        let mut functions = VecDeque::from([vec![root.to_string()]]);
        let mut seen = HashSet::from([root.to_string()]);
        while let Some(path) = functions.pop_front() {
            let name = path.last().unwrap();
            let blocks = self.blocks(name)?;
            let module = self.functions[name].module;
            let mut todo = VecDeque::from([blocks[0].0]);
            let mut visited = HashSet::new();
            while let Some(label) = todo.pop_front() {
                if !visited.insert(label) || !include(name, label) {
                    continue;
                }
                let &(_, lines, next) = blocks.iter().find(|b| b.0 == label).unwrap();
                todo.extend(next.iter().map(String::as_str));
                for line in lines {
                    let Some((target, kind)) = call(line)? else {
                        continue;
                    };
                    let local = format!("[{module}]{target}");
                    let target = if self.functions.contains_key(&local) {
                        local
                    } else {
                        target
                    };
                    let defined =
                        kind != Some(Kind::Indirect) && self.functions.contains_key(&target);
                    if let Some(kind) = kind.or_else(|| (!defined).then_some(Kind::External)) {
                        found.push(Finding {
                            path: path.clone(),
                            block: label.into(),
                            line: line.clone(),
                            target: target.clone(),
                            kind,
                        });
                    }
                    recursive |= defined && target == root;
                    if defined && seen.insert(target.clone()) {
                        let mut child = path.clone();
                        child.push(target);
                        functions.push_back(child);
                    }
                }
            }
        }
        Ok((found, recursive))
    }
}

/// Inspect the same build that runs, including the staged object providers.
/// Each fixture runs in a fresh project with exactly one compiler invocation.
pub fn run(files: &[(&str, &str)]) -> Result<(i32, String, Graph), String> {
    use crate::common::{external_frontend, source_frontend};
    use std::{fs, path::Path};
    fn read(path: &Path) -> Result<String, String> {
        fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))
    }
    source_frontend::run_project_build(files, b"", &[], false, |exe| {
        let mut graph = Graph::parse(&read(&exe.with_extension("ll"))?)?;
        if files.len() > 1 && external_frontend::configured()?.is_some() {
            let builds = exe.parent().unwrap().join(".cinch-self-tests");
            let entries = fs::read_dir(&builds)
                .map_err(|e| e.to_string())?
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            let [invocation] = entries.as_slice() else {
                return Err(format!("expected one build in {}", builds.display()));
            };
            let modules = invocation.path().join("modules");
            for (file, _) in files {
                if *file == "Main.cinch" {
                    continue;
                }
                let name = file.trim_end_matches(".cinch").replace('/', "__");
                graph.extend(&read(&modules.join(name).join("unit.ll"))?)?;
            }
        }
        Ok(graph)
    })
}
