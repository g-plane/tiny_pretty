use crate::{
    IndentKind,
    doc::{Doc, DocKind, Nest},
    options::{LineBreak, PrintOptions},
};
use std::{alloc::Allocator, iter};

#[derive(Clone, Copy)]
enum Mode {
    Flat,
    Break,
}

type Action<'a, 'b, A> = (usize, Mode, &'a Doc<'b, A>);

/// Pretty print a doc.
///
/// ## Panics
///
/// Panics if `options.tab_size` is `0`.
pub fn print<'a, 'b, A>(doc: &'a Doc<'b, A>, options: &PrintOptions) -> String
where
    A: Allocator,
{
    assert!(options.tab_size > 0);

    let mut printer = Printer::new(options);
    let mut out = String::with_capacity(1024);
    printer.print_to((0, Mode::Break, doc), &mut out);
    out
}

#[derive(Clone)]
struct Printer<'o> {
    options: &'o PrintOptions,
    cols: usize,
}

impl<'o> Printer<'o> {
    fn new(options: &'o PrintOptions) -> Self {
        Self { options, cols: 0 }
    }

    fn print_to<'a, 'b, A>(&mut self, init_action: Action<'a, 'b, A>, out: &mut String) -> bool
    where
        A: Allocator,
    {
        let line_break = match self.options.line_break {
            LineBreak::Lf => "\n",
            LineBreak::Crlf => "\r\n",
            LineBreak::Cr => "\r",
        };
        let allocator = &init_action.2.allocator;

        let mut actions = Vec::with_capacity_in(128, allocator);
        actions.push(init_action);

        let mut fitting_actions = Vec::with_capacity_in(64, allocator);
        let mut fits = true;

        while let Some((indent, mode, doc)) = actions.pop() {
            match &doc.kind {
                DocKind::Nil => {}
                DocKind::Alt(doc_flat, doc_break) => match mode {
                    Mode::Flat => actions.push((indent, mode, doc_flat)),
                    Mode::Break => actions.push((indent, mode, doc_break)),
                },
                DocKind::Union(attempt, alternate) => {
                    let mut buf = String::new();
                    let mut printer = self.clone();
                    if printer.print_to((indent, mode, attempt), &mut buf) {
                        self.cols = printer.cols;
                        out.push_str(&buf);
                    } else {
                        actions.push((indent, mode, alternate));
                    }
                }
                DocKind::Nest(offset, nest) => match nest {
                    Nest::Vec(docs) => {
                        actions.extend(docs.iter().map(|doc| (indent + offset, mode, doc)).rev());
                    }
                    Nest::Slice(docs) => {
                        actions.extend(docs.iter().map(|doc| (indent + offset, mode, doc)).rev());
                    }
                    Nest::Box(doc) => actions.push((indent + offset, mode, &**doc)),
                },
                DocKind::Text(text) => {
                    self.cols += measure_text_width(text);
                    out.push_str(text);
                    fits &= self.cols <= self.options.width;
                }
                DocKind::Char(c) => {
                    self.cols += c.len_utf8();
                    out.push(*c);
                    fits &= self.cols <= self.options.width;
                }
                DocKind::NewLine => {
                    self.apply_new_line(indent, line_break, out);
                    fits &= self.cols <= self.options.width;
                }
                DocKind::SoftLine => match mode {
                    Mode::Flat => {
                        self.cols += 1;
                        out.push(' ');
                    }
                    Mode::Break => {
                        if fitting(
                            &mut fitting_actions,
                            iter::empty(),
                            actions.iter().copied().rev(),
                            self.cols + 1,
                            self.options.width,
                        ) {
                            self.cols += 1;
                            out.push(' ');
                        } else {
                            self.apply_new_line(indent, line_break, out);
                        }
                        fits &= self.cols <= self.options.width;
                    }
                },
                DocKind::EmptyLine => {
                    out.push_str(line_break);
                    self.cols = 0;
                }
                DocKind::Break(space, offset) => {
                    match mode {
                        Mode::Flat => {
                            if *space {
                                self.cols += 1;
                                out.push(' ');
                            }
                        }
                        Mode::Break => {
                            self.apply_new_line(indent + offset, line_break, out);
                        }
                    };
                    fits &= self.cols <= self.options.width;
                }
                DocKind::Group(docs) => match mode {
                    Mode::Flat => {
                        actions.extend(docs.iter().map(|doc| (indent, Mode::Flat, doc)).rev());
                    }
                    Mode::Break => {
                        let mode = if fitting(
                            &mut fitting_actions,
                            docs.iter().map(|doc| (indent, Mode::Flat, doc)).rev(),
                            actions.iter().copied().rev(),
                            self.cols,
                            self.options.width,
                        ) {
                            Mode::Flat
                        } else {
                            Mode::Break
                        };
                        actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
                    }
                },
                DocKind::List(docs) => {
                    actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
                }
                DocKind::Slice(docs) => {
                    actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
                }
            }
        }

        fits
    }

    fn apply_new_line(&mut self, indent: usize, line_break: &'static str, out: &mut String) {
        self.cols = indent;
        out.reserve(indent + 2);
        out.push_str(line_break);
        match self.options.indent_kind {
            IndentKind::Space => {
                for _ in 0..indent {
                    out.push(' ');
                }
            }
            IndentKind::Tab => {
                for _ in 0..indent / self.options.tab_size {
                    out.push('\t');
                }
                for _ in 0..indent % self.options.tab_size {
                    out.push(' ');
                }
            }
        }
    }
}

/// Check if a group can be placed on single line.
///
/// There's no magic here:
/// it just simply attempts to put the whole group and the rest actions into current line.
/// After that, if current column is still less than width limitation,
/// we can feel sure that this group can be put on current line without line breaks.
fn fitting<'a, 'b, A>(
    fitting_actions: &mut Vec<Action<'a, 'b, A>, &A>,
    mut group_actions: impl Iterator<Item = Action<'a, 'b, A>>,
    mut best_actions: impl Iterator<Item = Action<'a, 'b, A>>,
    mut cols: usize,
    width: usize,
) -> bool
where
    A: Allocator,
{
    fitting_actions.clear();
    if cols > width {
        return false;
    }
    while let Some((indent, mode, doc)) = fitting_actions
        .pop()
        .or_else(|| group_actions.next())
        .or_else(|| best_actions.next())
    {
        match &doc.kind {
            DocKind::Nil => {}
            DocKind::Alt(doc_flat, doc_break) => match mode {
                Mode::Flat => fitting_actions.push((indent, mode, doc_flat)),
                Mode::Break => fitting_actions.push((indent, mode, doc_break)),
            },
            DocKind::Union(attempt, alternate) => match mode {
                Mode::Flat => fitting_actions.push((indent, mode, attempt)),
                Mode::Break => fitting_actions.push((indent, mode, alternate)),
            },
            DocKind::Nest(offset, nest) => match nest {
                Nest::Vec(docs) => {
                    fitting_actions
                        .extend(docs.iter().map(|doc| (indent + offset, mode, doc)).rev());
                }
                Nest::Slice(docs) => {
                    fitting_actions
                        .extend(docs.iter().map(|doc| (indent + offset, mode, doc)).rev());
                }
                Nest::Box(doc) => fitting_actions.push((indent + offset, mode, doc)),
            },
            DocKind::Text(text) => {
                cols += measure_text_width(text);
            }
            DocKind::Char(c) => {
                cols += c.len_utf8();
            }
            DocKind::Break(space, _) => match mode {
                Mode::Flat => {
                    if *space {
                        cols += 1;
                    }
                }
                Mode::Break => return true,
            },
            DocKind::NewLine | DocKind::EmptyLine => {
                // https://github.com/Marwes/pretty.rs/blob/83021205d557d77731d404cd40b37b105ab762c7/src/render.rs#L381
                return matches!(mode, Mode::Break);
            }
            DocKind::SoftLine => match mode {
                Mode::Flat => cols += 1,
                Mode::Break => return true,
            },
            DocKind::Group(docs) => {
                fitting_actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
            }
            DocKind::List(docs) => {
                fitting_actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
            }
            DocKind::Slice(docs) => {
                fitting_actions.extend(docs.iter().map(|doc| (indent, mode, doc)).rev());
            }
        }
        if cols > width {
            return false;
        }
    }
    true
}

#[cfg(not(feature = "unicode-width"))]
fn measure_text_width(text: &str) -> usize {
    text.len()
}

#[cfg(feature = "unicode-width")]
fn measure_text_width(text: &str) -> usize {
    use unicode_width::UnicodeWidthStr;
    if text.is_ascii() {
        text.len()
    } else {
        text.width()
    }
}
