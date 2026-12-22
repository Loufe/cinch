//! Wadler-Lindig layout algebra (`Doc`) for `cinch fmt` (`design/formatter.md`).
//!
//! Mirrors `packages/stdlib/text/pretty.cinch` and `compiler/cinch/fmt/doc.cinch`
//! with identical 100-column bounded lookahead semantics.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doc {
    Empty,
    Text(String),
    Line,
    SoftLine,
    HardLine,
    Nest(isize, Box<Doc>),
    Concat(Box<Doc>, Box<Doc>),
    Group(Box<Doc>),
    IfFlat(Box<Doc>, Box<Doc>),
    Align(Box<Doc>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Flat,
    Break,
}

impl Doc {
    pub fn empty() -> Self {
        Doc::Empty
    }

    pub fn text(s: impl Into<String>) -> Self {
        let s = s.into();
        if s.is_empty() {
            Doc::Empty
        } else {
            Doc::Text(s)
        }
    }

    pub fn space() -> Self {
        Doc::Text(" ".to_string())
    }

    pub fn line() -> Self {
        Doc::Line
    }

    pub fn softline() -> Self {
        Doc::SoftLine
    }

    pub fn hardline() -> Self {
        Doc::HardLine
    }

    pub fn nest(indent: isize, doc: Doc) -> Self {
        match doc {
            Doc::Empty => Doc::Empty,
            other => Doc::Nest(indent, Box::new(other)),
        }
    }

    pub fn group(doc: Doc) -> Self {
        match doc {
            Doc::Empty => Doc::Empty,
            Doc::Group(_) => doc,
            other => Doc::Group(Box::new(other)),
        }
    }

    pub fn align(doc: Doc) -> Self {
        match doc {
            Doc::Empty => Doc::Empty,
            other => Doc::Align(Box::new(other)),
        }
    }

    pub fn if_flat(flat_doc: Doc, break_doc: Doc) -> Self {
        Doc::IfFlat(Box::new(flat_doc), Box::new(break_doc))
    }

    pub fn append(self, rhs: Doc) -> Self {
        match (self, rhs) {
            (Doc::Empty, b) => b,
            (a, Doc::Empty) => a,
            (a, b) => Doc::Concat(Box::new(a), Box::new(b)),
        }
    }

    pub fn join_with(sep: Doc, items: Vec<Doc>) -> Self {
        let mut iter = items.into_iter();
        let Some(first) = iter.next() else {
            return Doc::Empty;
        };
        iter.fold(first, |acc, item| acc.append(sep.clone()).append(item))
    }

    pub fn render(&self) -> String {
        self.render_width(100)
    }

    pub fn render_width(&self, width: isize) -> String {
        let mut out = String::with_capacity(256);
        let mut stack: Vec<(isize, Mode, &Doc)> = vec![(0, Mode::Break, self)];
        let mut col: isize = 0;

        while let Some((ind, mode, doc)) = stack.pop() {
            match doc {
                Doc::Empty => {}
                Doc::Text(s) => {
                    out.push_str(s);
                    col += s.chars().count() as isize;
                }
                Doc::Line => match mode {
                    Mode::Flat => {
                        out.push(' ');
                        col += 1;
                    }
                    Mode::Break => {
                        out.push('\n');
                        let pad = ind.max(0) as usize;
                        for _ in 0..pad {
                            out.push(' ');
                        }
                        col = pad as isize;
                    }
                },
                Doc::SoftLine => match mode {
                    Mode::Flat => {}
                    Mode::Break => {
                        out.push('\n');
                        let pad = ind.max(0) as usize;
                        for _ in 0..pad {
                            out.push(' ');
                        }
                        col = pad as isize;
                    }
                },
                Doc::HardLine => {
                    out.push('\n');
                    let pad = ind.max(0) as usize;
                    for _ in 0..pad {
                        out.push(' ');
                    }
                    col = pad as isize;
                }
                Doc::Nest(k, inner) => {
                    stack.push((ind + *k, mode, inner));
                }
                Doc::Align(inner) => {
                    stack.push((col, mode, inner));
                }
                Doc::Concat(a, b) => {
                    stack.push((ind, mode, b));
                    stack.push((ind, mode, a));
                }
                Doc::Group(inner) => {
                    let chosen = if fits(width - col, col, inner, ind, &stack) {
                        Mode::Flat
                    } else {
                        Mode::Break
                    };
                    stack.push((ind, chosen, inner));
                }
                Doc::IfFlat(flat_d, break_d) => match mode {
                    Mode::Flat => stack.push((ind, Mode::Flat, flat_d)),
                    Mode::Break => stack.push((ind, Mode::Break, break_d)),
                },
            }
        }
        out
    }
}

fn fits<'a>(
    mut rem: isize,
    mut col: isize,
    first_doc: &'a Doc,
    first_ind: isize,
    outer_stack: &[(isize, Mode, &'a Doc)],
) -> bool {
    let mut work: Vec<(isize, Mode, &'a Doc)> = Vec::with_capacity(16);
    for entry in outer_stack {
        work.push(*entry);
    }
    work.push((first_ind, Mode::Flat, first_doc));

    while let Some((ind, mode, doc)) = work.pop() {
        if rem < 0 {
            return false;
        }
        match doc {
            Doc::Empty => {}
            Doc::Text(s) => {
                let w = s.chars().count() as isize;
                rem -= w;
                col += w;
            }
            Doc::Line => match mode {
                Mode::Flat => {
                    rem -= 1;
                    col += 1;
                }
                Mode::Break => return true,
            },
            Doc::SoftLine => match mode {
                Mode::Flat => {}
                Mode::Break => return true,
            },
            Doc::HardLine => match mode {
                Mode::Flat => return false,
                Mode::Break => return true,
            },
            Doc::Nest(k, inner) => work.push((ind + *k, mode, inner)),
            Doc::Align(inner) => work.push((col, mode, inner)),
            Doc::Concat(a, b) => {
                work.push((ind, mode, b));
                work.push((ind, mode, a));
            }
            Doc::Group(inner) => work.push((ind, Mode::Flat, inner)),
            Doc::IfFlat(flat_d, break_d) => match mode {
                Mode::Flat => work.push((ind, Mode::Flat, flat_d)),
                Mode::Break => work.push((ind, Mode::Break, break_d)),
            },
        }
    }
    rem >= 0
}
