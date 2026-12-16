use std::{
    alloc::{Allocator, Global},
    borrow::Cow,
    slice::Iter,
};

#[derive(Clone, Debug)]
/// The data structure that describes about pretty printing.
pub struct Doc<'a, A = Global>
where
    A: Allocator,
{
    pub(crate) kind: DocKind<'a, A>,
    pub(crate) allocator: A,
}

#[derive(Clone, Debug)]
pub(crate) enum DocKind<'a, A>
where
    A: Allocator,
{
    Nil,
    /// The first component is for "flat" mode;
    /// the second component is for "break" mode.
    Alt(Box<Doc<'a, A>, A>, Box<Doc<'a, A>, A>),
    /// Try printing the first doc.
    /// If it exceeds the width limitation, print the second doc.
    Union(Box<Doc<'a, A>, A>, Box<Doc<'a, A>, A>),
    Nest(usize, Nest<'a, A>),
    Text(Cow<'a, str>),
    Char(char),
    NewLine,
    SoftLine,
    EmptyLine,
    /// The first component is whether a space or nothing will be printed when it can be put on a single line;
    /// the second component is the number of offset if it will be broken into different lines.
    Break(bool, usize),
    Group(Seq<'a, A>),
    List(Vec<Doc<'a, A>, A>),
    Slice(&'a [Doc<'a, A>]),
}

impl<'a> Doc<'a, Global> {
    #[inline]
    /// Insert a piece of text. It **must not** contain line breaks.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::text("code");
    /// assert_eq!("code", &print(&doc, &Default::default()));
    ///
    /// let doc = Doc::text(String::from("code"));
    /// assert_eq!("code", &print(&doc, &Default::default()));
    /// ```
    pub fn text(s: impl Into<Cow<'a, str>>) -> Doc<'a> {
        GLOBAL_PRODUCER.text(s)
    }

    #[inline]
    /// Insert a single character.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::char('c');
    /// assert_eq!("c", &print(&doc, &Default::default()));
    /// ```
    pub fn char(c: char) -> Doc<'a> {
        GLOBAL_PRODUCER.char(c)
    }

    #[inline]
    /// Empty doc, which does nothing.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::nil();
    /// assert!(print(&doc, &Default::default()).is_empty());
    /// ```
    pub fn nil() -> Doc<'a> {
        GLOBAL_PRODUCER.nil()
    }

    #[inline]
    /// Just a space. This is just short for calling [`char`](Doc::char) with a space.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::space();
    /// assert_eq!(" ", &print(&doc, &Default::default()));
    /// ```
    pub fn space() -> Doc<'a> {
        GLOBAL_PRODUCER.space()
    }

    #[inline]
    /// Force to print a line break.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, LineBreak, PrintOptions};
    ///
    /// let doc = Doc::hard_line();
    /// let options = Default::default();
    /// assert_eq!("\n", &print(&doc, &options));
    /// let options = PrintOptions {
    ///     line_break: LineBreak::Crlf,
    ///     ..Default::default()
    /// };
    /// assert_eq!("\r\n", &print(&doc, &options));
    ///
    /// // There's a `hard_line` call inside a group,
    /// // so the group always breaks even it doesn't exceed the width limitation.
    /// let doc = Doc::text("fn(")
    ///     .append(Doc::line_or_space())
    ///     .append(Doc::hard_line())
    ///     .group();
    /// assert_eq!("fn(\n\n", &print(&doc, &Default::default()));
    /// ```
    pub fn hard_line() -> Doc<'a> {
        GLOBAL_PRODUCER.hard_line()
    }

    #[inline]
    /// "Soft line" allows you to put docs on a single line as many as possible.
    /// Once it's going to exceed the width limitation, it will insert a line break,
    /// but before that it will insert spaces instead of line break.
    ///
    /// This is equivalent to `Doc::line_or_space().group()`,
    /// but different from [`line_or_space`](Doc::line_or_space). See the examples below.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// let options = PrintOptions { width: 10, ..Default::default() };
    /// assert_eq!(
    ///     "aaaa bbbb\ncccc",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("aaaa"),
    ///             Doc::soft_line(),
    ///             Doc::text("bbbb"),
    ///             Doc::soft_line(),
    ///             Doc::text("cccc"),
    ///         ]),
    ///         &options,
    ///     ),
    /// );
    /// assert_eq!(
    ///     "aaaa\nbbbb\ncccc",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("aaaa"),
    ///             Doc::line_or_space(),
    ///             Doc::text("bbbb"),
    ///             Doc::line_or_space(),
    ///             Doc::text("cccc"),
    ///         ]).group(),
    ///         &options,
    ///     ),
    /// );
    ///
    /// assert_eq!(
    ///     "aaaa bbbb\n  cccc",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("aaaa"),
    ///             Doc::soft_line(),
    ///             Doc::text("bbbb"),
    ///             Doc::soft_line(),
    ///             Doc::text("cccc"),
    ///         ]).nest(2),
    ///         &options,
    ///     ),
    /// );
    ///
    /// assert_eq!(
    ///     "aaaaabbbbb\n",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("aaaaabbbbb"),
    ///             Doc::soft_line(),
    ///         ]),
    ///         &options,
    ///     ),
    /// );
    /// ```
    pub fn soft_line() -> Doc<'a> {
        GLOBAL_PRODUCER.soft_line()
    }

    #[inline]
    /// "Empty line" is similar to [`hard_line`](Doc::hard_line) but it won't be
    /// affected by indentation. That is, it always prints an empty line without
    /// spaces or tabs indented.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// assert_eq!(
    ///     "\n",
    ///     &print(
    ///         &Doc::empty_line().nest(1),
    ///         &Default::default(),
    ///     ),
    /// );
    /// assert_eq!(
    ///     "\n ",
    ///     &print(
    ///         &Doc::hard_line().nest(1),
    ///         &Default::default(),
    ///     ),
    /// );
    /// assert_eq!(
    ///     "long line that may exceed the width limitation\nab",
    ///     &print(
    ///         &Doc::text("long line that may exceed the width limitation")
    ///             .append(Doc::empty_line())
    ///             .append(
    ///                 Doc::text("a")
    ///                     .append(Doc::line_or_nil())
    ///                     .append(Doc::text("b"))
    ///                     .group(),
    ///             ),
    ///         &PrintOptions { width: 40, ..Default::default() },
    ///     ),
    /// );
    /// ```
    pub fn empty_line() -> Doc<'a> {
        GLOBAL_PRODUCER.empty_line()
    }

    #[inline]
    /// Create a list of docs.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::list(vec![Doc::text("a"), Doc::text("b"), Doc::text("c")]);
    /// assert_eq!("abc", &print(&doc, &Default::default()));
    /// ```
    pub fn list(docs: Vec<Doc<'a>>) -> Doc<'a> {
        GLOBAL_PRODUCER.list(docs)
    }

    #[inline]
    /// Create a slice of docs, similar to [`list`](Doc::list).
    ///
    /// This won't create a [`Vec`] with allocation, but calling [`append`](Doc::append) or [`concat`](Doc::concat) on it will create a [`Vec`].
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let docs = [Doc::text("a"), Doc::text("b"), Doc::text("c")];
    /// assert_eq!("abc", &print(&Doc::slice(&docs), &Default::default()));
    /// ```
    pub fn slice(docs: &'a [Doc<'a>]) -> Doc<'a> {
        GLOBAL_PRODUCER.slice(docs)
    }

    #[inline]
    /// Print a space if doc can be put on a single line, otherwise print a line break.
    ///
    /// *This won't take any effects if used outside a group: it will just print a line break.*
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// let options = PrintOptions { width: 10, ..Default::default() };
    /// assert_eq!(
    ///     "aaaa\nbbbb\ncccc",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("aaaa"),
    ///             Doc::line_or_space(),
    ///             Doc::text("bbbb"),
    ///             Doc::line_or_space(),
    ///             Doc::text("cccc"),
    ///         ]).group(),
    ///         &options,
    ///     ),
    /// );
    /// assert_eq!(
    ///     "a b",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("a"),
    ///             Doc::line_or_space(),
    ///             Doc::text("b"),
    ///         ]).group(),
    ///         &options,
    ///     ),
    /// );
    ///
    /// assert_eq!(
    ///     "a\nb",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("a"),
    ///             Doc::line_or_space(),
    ///             Doc::text("b"),
    ///         ]), // <-- no grouping here
    ///         &options,
    ///     ),
    /// );
    /// ```
    pub fn line_or_space() -> Doc<'a> {
        GLOBAL_PRODUCER.line_or_space()
    }

    #[inline]
    /// Print nothing if doc can be put on a single line, otherwise print a line break.
    ///
    /// *This won't take any effects if used outside a group: it will just print a line break.*
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// let options = PrintOptions { width: 5, ..Default::default() };
    /// assert_eq!(
    ///     "func(\narg",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("func("),
    ///             Doc::line_or_nil(),
    ///             Doc::text("arg"),
    ///         ]).group(),
    ///         &options,
    ///     ),
    /// );
    /// assert_eq!(
    ///     "f(arg",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("f("),
    ///             Doc::line_or_nil(),
    ///             Doc::text("arg"),
    ///         ]).group(),
    ///         &options,
    ///     ),
    /// );
    ///
    /// assert_eq!(
    ///     "f(\narg",
    ///     &print(
    ///         &Doc::list(vec![
    ///             Doc::text("f("),
    ///             Doc::line_or_nil(),
    ///             Doc::text("arg"),
    ///         ]), // <-- no grouping here
    ///         &options,
    ///     ),
    /// );
    /// ```
    pub fn line_or_nil() -> Doc<'a> {
        GLOBAL_PRODUCER.line_or_nil()
    }
}

impl<'a, A> Doc<'a, A>
where
    A: Allocator + Clone,
{
    #[inline]
    /// Apply `doc_flat` when it can be put on a single line,
    /// otherwise apply `doc_break`.
    ///
    /// *This won't take any effects if used outside a group: it will just apply `doc_break`.*
    ///
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// let doc = Doc::list(vec![
    ///     Doc::text("function("),
    ///     Doc::line_or_nil(),
    ///     Doc::text("arg"),
    ///     Doc::flat_or_break(Doc::nil(), Doc::text(",")),
    ///     Doc::line_or_nil(),
    ///     Doc::text(")"),
    /// ]).group();
    ///
    /// let options = PrintOptions {
    ///     width: 10,
    ///     ..Default::default()
    /// };
    /// assert_eq!("function(\narg,\n)", &print(&doc, &options));
    ///
    /// let options = PrintOptions {
    ///     width: 20,
    ///     ..Default::default()
    /// };
    /// assert_eq!("function(arg)", &print(&doc, &options));
    ///
    ///
    ///
    /// let doc = Doc::list(vec![
    ///     Doc::text("function("),
    ///     Doc::line_or_nil(),
    ///     Doc::text("arg"),
    ///     Doc::flat_or_break(Doc::nil(), Doc::text(",")),
    ///     Doc::line_or_nil(),
    ///     Doc::text(")"),
    /// ]); // <-- no grouping here
    ///
    /// let options = PrintOptions {
    ///     width: 20,
    ///     ..Default::default()
    /// };
    /// assert_eq!("function(\narg,\n)", &print(&doc, &options));
    /// ```
    pub fn flat_or_break(doc_flat: Doc<'a, A>, doc_break: Doc<'a, A>) -> Doc<'a, A> {
        let allocator = doc_flat.allocator.clone();
        Doc {
            kind: DocKind::Alt(
                Box::new_in(doc_flat, allocator.clone()),
                Box::new_in(doc_break, allocator.clone()),
            ),
            allocator,
        }
    }

    #[inline]
    /// Try applying the current doc. If it exceeds the width limitation, apply the `alternate` doc.
    ///
    /// This looks similar to [`flat_or_break`](Doc::flat_or_break),
    /// but you should use [`flat_or_break`](Doc::flat_or_break) with [`group`](Doc::group) as possible.
    ///
    /// Only consider using this if there're some [`hard_line`](Doc::hard_line) calls in your doc,
    /// since [`hard_line`](Doc::hard_line) will always break in a group.
    /// ```
    /// use tiny_pretty::{print, Doc, PrintOptions};
    ///
    /// let closure = Doc::list(vec![
    ///     Doc::text("|| {"),
    ///     Doc::hard_line()
    ///         .append(
    ///             Doc::text("call2(|| {")
    ///                 .append(Doc::hard_line().append(Doc::text("value")).nest(4))
    ///                 .append(Doc::hard_line())
    ///                 .append(Doc::text("})"))
    ///         )
    ///         .nest(4),
    ///     Doc::hard_line(),
    ///     Doc::text("}"),
    /// ]);
    ///
    /// let doc = Doc::text("fn main() {")
    ///     .append(
    ///         Doc::hard_line()
    ///             .append(
    ///                 Doc::list(vec![
    ///                     Doc::text("call1("),
    ///                     Doc::nil()
    ///                         .append(Doc::text("very_long_arg"))
    ///                         .append(Doc::text(","))
    ///                         .append(Doc::space())
    ///                         .append(closure.clone())
    ///                         .nest(0),
    ///                     Doc::text(")"),
    ///                 ]).union(Doc::list(vec![
    ///                     Doc::text("call1("),
    ///                         Doc::hard_line()
    ///                             .append(Doc::text("very_long_arg"))
    ///                             .append(Doc::text(","))
    ///                             .append(Doc::hard_line())
    ///                             .append(closure)
    ///                             .nest(4),
    ///                         Doc::hard_line(),
    ///                         Doc::text(")"),
    ///                 ])),
    ///             )
    ///             .nest(4)
    ///     )
    ///     .append(Doc::hard_line())
    ///     .append(Doc::text("}"));
    ///
    /// let options = PrintOptions {
    ///     width: 10,
    ///     ..Default::default()
    /// };
    /// assert_eq!("fn main() {
    ///     call1(
    ///         very_long_arg,
    ///         || {
    ///             call2(|| {
    ///                 value
    ///             })
    ///         }
    ///     )
    /// }", &print(&doc, &options));
    ///
    /// let options = PrintOptions {
    ///     width: 30,
    ///     ..Default::default()
    /// };
    /// assert_eq!("fn main() {
    ///     call1(very_long_arg, || {
    ///         call2(|| {
    ///             value
    ///         })
    ///     })
    /// }", &print(&doc, &options));
    /// ```
    pub fn union(self, alternate: Doc<'a, A>) -> Doc<'a, A> {
        let allocator = self.allocator.clone();
        Doc {
            kind: DocKind::Union(
                Box::new_in(self, allocator.clone()),
                Box::new_in(alternate, allocator.clone()),
            ),
            allocator,
        }
    }

    #[inline]
    /// Mark the docs as a group.
    ///
    /// For a group of docs, when printing,
    /// they will be checked if those docs can be put on a single line.
    /// If they can't, it may insert line breaks according to the
    /// [`line_or_space`](Doc::line_or_space), [`line_or_nil`](Doc::line_or_nil)
    /// or [`soft_line`](Doc::soft_line) calls in the group.
    /// (Also, please read examples of those functions for usage of `group`.)
    ///
    /// Calling this on text won’t take any effects.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::text("code").group();
    /// assert_eq!("code", &print(&doc, &Default::default()));
    /// ```
    pub fn group(self) -> Doc<'a, A> {
        let allocator = self.allocator.clone();
        let kind = match self.kind {
            DocKind::List(list) => DocKind::Group(Seq::Vec(list)),
            DocKind::Slice(slice) => DocKind::Group(Seq::Slice(slice)),
            DocKind::Group(..) => self.kind,
            kind => {
                let mut docs = Vec::with_capacity_in(1, allocator.clone());
                docs.push(Doc {
                    kind,
                    allocator: allocator.clone(),
                });
                DocKind::Group(Seq::Vec(docs))
            }
        };
        Doc { kind, allocator }
    }

    #[inline]
    /// Join two docs.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::text("a").append(Doc::text("b")).append(Doc::text("c"));
    /// assert_eq!("abc", &print(&doc, &Default::default()));
    /// ```
    pub fn append(self, other: Doc<'a, A>) -> Doc<'a, A> {
        let allocator = self.allocator.clone();
        let kind = match (self.kind, other.kind) {
            (DocKind::Nil, other) => other,
            (this, DocKind::Nil) => this,
            (DocKind::List(mut docs), DocKind::List(mut other)) => {
                docs.append(&mut other);
                DocKind::List(docs)
            }
            (DocKind::List(mut docs), other) => {
                docs.push(Doc {
                    kind: other,
                    allocator: allocator.clone(),
                });
                DocKind::List(docs)
            }
            (this, DocKind::List(mut docs)) => {
                docs.insert(
                    0,
                    Doc {
                        kind: this,
                        allocator: allocator.clone(),
                    },
                );
                DocKind::List(docs)
            }
            (this, other) => {
                let mut docs = Vec::with_capacity_in(4, allocator.clone());
                docs.push(Doc {
                    kind: this,
                    allocator: allocator.clone(),
                });
                docs.push(Doc {
                    kind: other,
                    allocator: allocator.clone(),
                });
                DocKind::List(docs)
            }
        };
        Doc { kind, allocator }
    }

    #[inline]
    /// Concatenate an iterator whose items are docs.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::text("a").concat(vec![Doc::text("b"), Doc::text("c")].into_iter());
    /// assert_eq!("abc", &print(&doc, &Default::default()));
    /// ```
    pub fn concat(self, iter: impl Iterator<Item = Doc<'a, A>>) -> Doc<'a, A> {
        let allocator = self.allocator.clone();
        let mut current = if let DocKind::List(docs) = self.kind {
            docs
        } else {
            let mut docs = Vec::with_capacity_in(1, allocator.clone());
            docs.push(self);
            docs
        };
        current.extend(iter);
        Doc {
            kind: DocKind::List(current),
            allocator,
        }
    }

    #[inline]
    /// Increase indentation level. Usually this method should be called on group
    /// or line break. Calling this on text won't take any effects.
    ///
    /// ```
    /// use tiny_pretty::{print, Doc};
    ///
    /// let doc = Doc::hard_line().nest(2);
    /// assert_eq!("\n  ", &print(&doc, &Default::default()));
    ///
    /// let doc = Doc::text("code").nest(2);
    /// assert_eq!("code", &print(&doc, &Default::default()));
    /// ```
    pub fn nest(self, size: usize) -> Doc<'a, A> {
        let allocator = self.allocator.clone();
        let kind = match self.kind {
            DocKind::Break(a, b) => DocKind::Break(a, b + size),
            DocKind::List(list) => DocKind::Nest(size, Nest::Vec(list)),
            DocKind::Slice(slice) => DocKind::Nest(size, Nest::Slice(slice)),
            kind => DocKind::Nest(
                size,
                Nest::Box(Box::new_in(
                    Doc {
                        kind,
                        allocator: allocator.clone(),
                    },
                    allocator.clone(),
                )),
            ),
        };
        Doc { kind, allocator }
    }
}

#[derive(Clone, Debug)]
/// Wrapper type to avoid creating redundant `Box` on `Vec<Doc>` or `&[Doc]`.
pub(crate) enum Nest<'a, A>
where
    A: Allocator,
{
    Vec(Vec<Doc<'a, A>, A>),
    Slice(&'a [Doc<'a, A>]),
    Box(Box<Doc<'a, A>, A>),
}

#[derive(Clone, Debug)]
/// Wrapper type for unifying `Vec<Doc>` and `&[Doc]`.
pub(crate) enum Seq<'a, A>
where
    A: Allocator,
{
    Vec(Vec<Doc<'a, A>, A>),
    Slice(&'a [Doc<'a, A>]),
}
impl<'a, A> Seq<'a, A>
where
    A: Allocator,
{
    #[inline]
    pub fn iter(&self) -> Iter<'_, Doc<'a, A>> {
        match self {
            Seq::Vec(docs) => docs.iter(),
            Seq::Slice(docs) => docs.iter(),
        }
    }
}

static GLOBAL_PRODUCER: DocProducer<Global> = DocProducer::new(Global);

/// Producer for creating docs with a custom allocator.
///
/// ```
/// # use std::{alloc::{Allocator, AllocError, Layout}, ptr::NonNull};
/// use tiny_pretty::{Doc, DocProducer, PrintOptions, print};
///
/// struct MyAllocator;
/// # unsafe impl Allocator for MyAllocator {
/// #     fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
/// #         todo!()
/// #     }
/// #     unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
/// #         todo!()
/// #     }
/// # }
///
/// fn build_doc<'a>(dp: &'a DocProducer<&'a MyAllocator>) -> Doc<'a, &'a MyAllocator> {
///     dp.char('a').append(dp.soft_line()).append(dp.char('b'))
/// }
/// fn print_doc() -> String {
///     let dp = DocProducer::new(&MyAllocator);
///     let doc = build_doc(&dp);
///     print(&doc, &PrintOptions::default())
/// }
/// ```
pub struct DocProducer<A>
where
    A: Allocator,
{
    allocator: A,
}
impl<'a, A> DocProducer<A>
where
    A: Allocator + Clone,
{
    #[inline]
    /// Create a producer with the given allocator.
    pub const fn new(allocator: A) -> Self {
        Self { allocator }
    }

    #[inline]
    /// Like [`Doc::text`] but with custom allocator.
    pub fn text(&self, s: impl Into<Cow<'a, str>>) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Text(s.into()),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::char`] but with custom allocator.
    pub fn char(&self, c: char) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Char(c),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::nil`] but with custom allocator.
    pub fn nil(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Nil,
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::space`] but with custom allocator.
    pub fn space(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Char(' '),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::hard_line`] but with custom allocator.
    pub fn hard_line(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::NewLine,
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::soft_line`] but with custom allocator.
    pub fn soft_line(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::SoftLine,
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::empty_line`] but with custom allocator.
    pub fn empty_line(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::EmptyLine,
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::list`] but with custom allocator.
    pub fn list(&self, docs: Vec<Doc<'a, A>, A>) -> Doc<'a, A> {
        Doc {
            kind: DocKind::List(docs),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::slice`] but with custom allocator.
    pub fn slice(&self, docs: &'a [Doc<'a, A>]) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Slice(docs),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::line_or_space`] but with custom allocator.
    pub fn line_or_space(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Break(true, 0),
            allocator: self.allocator.clone(),
        }
    }

    #[inline]
    /// Like [`Doc::line_or_nil`] but with custom allocator.
    pub fn line_or_nil(&self) -> Doc<'a, A> {
        Doc {
            kind: DocKind::Break(false, 0),
            allocator: self.allocator.clone(),
        }
    }
}
