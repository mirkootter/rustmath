use crate::{
    common::{Color, FontBackend, Glyph},
    layout,
    mathlist::{Atom, AtomType, Builder, Delimiter, Field, LimitPlacement, MathList, Style},
    parser,
};

/// A font-independent mathematical expression. No strings are parsed as TeX.
///
/// ```
/// use rustmath::Math;
///
/// let bound = Math::row(['i', '<', 'n']);
/// let sum = Math::from('∑').subscript(bound);
/// let expression = Math::row([sum, Math::from('x').superscript('2')]);
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Math {
    /// A sequence with automatic math spacing. Nested rows flow together.
    Row(Vec<Math>),
    /// A presentation unit. Nested groups prefer to break after their parents.
    Group(Box<Math>),
    /// An operand of a group, distinguished from its literal material.
    Slot(Box<Math>),
    /// An optional line break before the enclosed expression.
    BreakBefore(u16, Box<Math>),
    /// A Unicode math symbol, including variables, digits and large operators.
    Symbol(char),
    /// An upright, unparsed name or text run, scaled to the current style.
    Text(String),
    /// An upright, indivisible relation with normal relation spacing and breaks.
    Relation(String),
    /// An explicit operator with a chosen limit placement.
    Operator {
        base: Box<Math>,
        limits: LimitPlacement,
    },
    /// Scripts on a single base. For operators these are the lower and upper limits.
    Scripts {
        base: Box<Math>,
        sub: Option<Box<Math>>,
        sup: Option<Box<Math>>,
    },
    Fraction(Box<Math>, Box<Math>),
    Radical {
        radicand: Box<Math>,
        degree: Option<Box<Math>>,
    },
    /// Automatically sized fences around the enclosed expression.
    Delimited(char, Box<Math>, char),
}

impl From<char> for Math {
    fn from(ch: char) -> Self {
        Self::Symbol(ch)
    }
}

impl Math {
    /// Substitute complete expressions, in input order, into a validated template.
    /// Slots are moved, never reparsed as text. Returns `None` for wrong arity.
    pub fn instantiate(template: &crate::Template, arguments: Vec<Self>) -> Option<Self> {
        use rustmath_template::Item;
        fn lower(item: &Item, args: &mut [Option<Math>]) -> Math {
            match item {
                Item::Argument(i) => args[*i].take().expect("validated argument").slot(),
                Item::Symbol(ch) => Math::Symbol(*ch),
                Item::Text(s) => Math::Text(s.clone()),
                Item::Relation(s) => Math::Relation(s.clone()),
                Item::Row(items) => Math::row(items.iter().map(|item| lower(item, args))),
                Item::Scripts { base, sub, sup } => lower(base, args).scripts(
                    sub.as_ref().map(|s| lower(s, args)),
                    sup.as_ref().map(|s| lower(s, args)),
                ),
                Item::Operator(item) => lower(item, args).operator(LimitPlacement::Display),
                Item::Fraction(a, b) => Math::fraction(lower(a, args), lower(b, args)),
                Item::Radical(item) => lower(item, args).sqrt(),
                Item::BreakBefore(p, item) => lower(item, args).break_before(*p),
            }
        }
        if arguments.len() != template.arity() {
            return None;
        }
        let mut args = arguments.into_iter().map(Some).collect::<Vec<_>>();
        Some(lower(template.root(), &mut args).group())
    }

    pub fn group(self) -> Self {
        Self::Group(Box::new(self))
    }

    pub fn slot(self) -> Self {
        Self::Slot(Box::new(self))
    }

    pub fn row(items: impl IntoIterator<Item = impl Into<Self>>) -> Self {
        Self::Row(items.into_iter().map(Into::into).collect())
    }

    pub fn text(text: impl Into<String>) -> Self {
        Self::Text(text.into())
    }

    /// Override the automatic break penalty before this expression.
    /// A zero penalty invites a break but never forces one.
    pub fn break_before(self, penalty: u16) -> Self {
        Self::BreakBefore(penalty, Box::new(self))
    }

    /// Use operator spacing, e.g. `Math::text("rank").operator(LimitPlacement::Side)`.
    /// Symbols such as `∑` and `∏` already have operator spacing and default limits.
    pub fn operator(self, limits: LimitPlacement) -> Self {
        Self::Operator {
            base: Box::new(self),
            limits,
        }
    }

    pub fn subscript(self, sub: impl Into<Self>) -> Self {
        self.scripts(Some(sub.into()), None)
    }

    pub fn superscript(self, sup: impl Into<Self>) -> Self {
        self.scripts(None, Some(sup.into()))
    }

    /// Attach both scripts to the same base. Chaining individual script
    /// constructors instead nests them, as in `{x_i}^2`.
    pub fn scripts(self, sub: Option<Self>, sup: Option<Self>) -> Self {
        Self::Scripts {
            base: Box::new(self),
            sub: sub.map(Box::new),
            sup: sup.map(Box::new),
        }
    }

    pub fn fraction(numerator: impl Into<Self>, denominator: impl Into<Self>) -> Self {
        Self::Fraction(Box::new(numerator.into()), Box::new(denominator.into()))
    }

    pub fn sqrt(self) -> Self {
        Self::Radical {
            radicand: Box::new(self),
            degree: None,
        }
    }

    pub fn root(self, degree: impl Into<Self>) -> Self {
        Self::Radical {
            radicand: Box::new(self),
            degree: Some(Box::new(degree.into())),
        }
    }

    pub fn delimited(self, left: char, right: char) -> Self {
        Self::Delimited(left, Box::new(self), right)
    }

    /// Lay out this expression using the same engine as the TeX frontend.
    pub fn layout<B: FontBackend>(
        &self,
        backend: &B,
        size: f32,
        style: Style,
    ) -> layout::Node<B::Glyph> {
        self.to_math_list().translate(backend, size, style)
    }

    pub fn to_math_list<G: Glyph>(&self) -> MathList<G> {
        let mut builder = Builder::default();
        self.append(&mut builder);
        builder
            .finish()
            .with_delimiter_sizing(crate::mathlist::DelimiterSizing::Automatic)
    }

    fn append<G: Glyph>(&self, builder: &mut Builder<G>) {
        match self {
            Self::Group(body) => {
                builder.enter_group();
                body.append(builder);
                builder.leave_group();
            }
            Self::Slot(body) => {
                builder.slot_boundary(true);
                body.append(builder);
                builder.slot_boundary(false);
            }
            Self::BreakBefore(penalty, item) => {
                builder.break_before_next(*penalty);
                item.append(builder);
            }
            Self::Row(items) => {
                for item in items {
                    item.append(builder);
                }
            }
            Self::Scripts { base, sub, sup } => {
                let (atom_type, nucleus) = base.field();
                builder.add_atom(Atom {
                    atom_type,
                    nucleus,
                    subscript: sub.as_ref().map_or(Field::Empty, |s| s.field().1),
                    superscript: sup.as_ref().map_or(Field::Empty, |s| s.field().1),
                });
            }
            _ => {
                let (atom_type, nucleus) = self.field();
                builder.add_atom(Atom {
                    atom_type,
                    nucleus,
                    subscript: Field::Empty,
                    superscript: Field::Empty,
                });
            }
        }
    }

    // A row in a script, numerator or base is one grouped operand. Already
    // scripted expressions also need a group so their scripts are preserved.
    fn field<G: Glyph>(&self) -> (AtomType, Field<G>) {
        use AtomType::*;
        match self {
            Self::BreakBefore(_, item) | Self::Slot(item) | Self::Group(item) => item.field(),
            Self::Symbol(ch) => parser::math_char(*ch),
            Self::Text(text) | Self::Relation(text) => (
                if matches!(self, Self::Relation(_)) {
                    Rel
                } else {
                    Ord
                },
                Field::Text {
                    text: text.clone(),
                    scale_with_style: true,
                },
            ),
            Self::Row(_) | Self::Scripts { .. } => {
                (Ord, Field::MathList(None, self.to_math_list(), None))
            }
            Self::Operator { base, limits } => {
                let mut field = base.field().1;
                field.set_limits(*limits);
                (Op, field)
            }
            Self::Fraction(num, den) => (
                Inner,
                Field::Fraction(Box::new(num.field().1), Box::new(den.field().1)),
            ),
            Self::Radical { radicand, degree } => (
                Ord,
                Field::Radical {
                    radicand: Box::new(radicand.field().1),
                    degree: degree.as_ref().map(|d| d.to_math_list()),
                },
            ),
            Self::Delimited(left, content, right) => {
                let fence = |ch| {
                    Some(Delimiter {
                        ch,
                        color: Color::Normal,
                    })
                };
                (
                    Inner,
                    Field::MathList(fence(*left), content.to_math_list(), fence(*right)),
                )
            }
        }
    }
}
