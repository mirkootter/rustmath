use crate::common::{self, Color};
use common::Family;

mod fences;
mod layout_helper;
mod wrapping;
pub use wrapping::{LineBreakOptions, MeasuredMath};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccentKind {
    Above,
    WideAbove,
    Below,
    WideBelow,
    Overlay,
    OverDecoration,
    UnderDecoration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LimitPlacement {
    Display,
    AboveBelow,
    Side,
}

#[derive(Clone, Copy)]
pub enum GridKind {
    Matrix(Option<(char, char)>),
    Aligned,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Style {
    SuperScriptCramped,
    SuperScript,
    ScriptCramped,
    Script,
    TextCramped,
    Text,
    DisplayCramped,
    Display,
}

impl Style {
    pub fn to_cramped(self) -> Self {
        match self {
            Self::SuperScript => Self::SuperScriptCramped,
            Self::Script => Self::ScriptCramped,
            Self::Text => Self::TextCramped,
            Self::Display => Self::DisplayCramped,
            _ => self,
        }
    }

    pub fn to_subscript(self) -> Self {
        if self < Self::TextCramped {
            // SS', SS, S', S -> SS'
            Self::SuperScriptCramped
        } else {
            // T', T, D', D
            Self::ScriptCramped
        }
    }

    pub fn to_superscript(self) -> Self {
        match self {
            Self::Display | Self::Text => Self::Script,
            Self::DisplayCramped | Self::TextCramped => Self::ScriptCramped,
            Self::Script | Self::SuperScript => Self::SuperScript,
            Self::ScriptCramped | Self::SuperScriptCramped => Self::SuperScriptCramped,
        }
    }

    pub fn is_cramped(self) -> bool {
        match self {
            Self::DisplayCramped
            | Self::TextCramped
            | Self::ScriptCramped
            | Self::SuperScriptCramped => true,
            _ => false,
        }
    }

    pub fn to_numerator(self) -> Self {
        match self {
            Self::Display => Self::Text,
            Self::DisplayCramped => Self::TextCramped,
            _ => self.to_superscript(),
        }
    }

    pub fn to_denominator(self) -> Self {
        match self {
            Self::Display | Self::DisplayCramped => Self::TextCramped,
            _ => self.to_subscript(),
        }
    }
}

impl Into<common::FontStyle> for Style {
    fn into(self) -> common::FontStyle {
        if self <= Self::SuperScript {
            common::FontStyle::SuperScript
        } else if self <= Self::Script {
            common::FontStyle::Script
        } else if self <= Self::Text {
            common::FontStyle::Text
        } else {
            common::FontStyle::Display
        }
    }
}

pub enum Node<Glyph: common::Glyph> {
    Atom(Atom<Glyph>),
}

fn spacing(
    left: &AtomType,
    right: &AtomType,
    is_script: bool,
    thin: f32,
    med: f32,
    thick: f32,
) -> f32 {
    use AtomType::*;

    let nonscript = |w| {
        if is_script {
            0.0f32
        } else {
            w
        }
    };

    match (left, right) {
        (Ord, Op) | (Op, Ord) | (Op, Op) | (Close, Op) | (Inner, Op) => thin,
        (Punct, _)
        | (Inner, Ord)
        | (Inner, Open)
        | (Inner, Punct)
        | (Inner, Inner)
        | (Ord, Inner)
        | (Op, Inner)
        | (Close, Inner) => nonscript(thin),
        (Ord | Close | Inner, Bin) | (Bin, Ord | Op | Open | Inner) => nonscript(med),
        (Ord | Op | Close | Inner, Rel) | (Rel, Ord | Op | Open | Inner) => nonscript(thick),
        _ => 0.0,
    }
}

impl<Glyph: common::Glyph> Node<Glyph> {
    pub fn atom_type(&self) -> Option<&AtomType> {
        let Node::Atom(atom) = self;
        Some(&atom.atom_type)
    }
}

/// Policy for ordinary paired glyphs. Explicit `Math::delimited` groups
/// always stretch and remain indivisible.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DelimiterSizing {
    Fixed,
    Automatic,
}

pub struct MathList<Glyph: common::Glyph> {
    structure: Vec<wrapping::Boundary>,
    nodes: Vec<Node<Glyph>>,
    hints: Vec<(usize, u16)>,
    sizing: DelimiterSizing,
}

pub struct Atom<Glyph: common::Glyph> {
    pub atom_type: AtomType,
    pub nucleus: Field<Glyph>,
    pub subscript: Field<Glyph>,
    pub superscript: Field<Glyph>,
}

impl<Glyph: common::Glyph> Atom<Glyph> {
    fn explicit_space(&self) -> Option<f32> {
        match &self.nucleus {
            Field::Layout {
                translation: crate::layout::Node::Glue(width),
                ..
            } if self.subscript.is_empty() && self.superscript.is_empty() => Some(*width),
            _ => None,
        }
    }
}

pub struct Delimiter {
    pub ch: char,
    pub color: Color,
}

impl Delimiter {
    fn surround<G: common::Glyph>(
        content: crate::layout::Node<G>,
        left: Option<&Self>,
        right: Option<&Self>,
        font: &dyn common::Font<G>,
        size: f32,
        style: Style,
    ) -> crate::layout::Node<G> {
        if left.is_none() && right.is_none() {
            return content;
        }
        let left = left.map(|fence| fence.translate(font, &content, size, style));
        let right = right.map(|fence| fence.translate(font, &content, size, style));
        let children = [left, Some(content), right]
            .into_iter()
            .flatten()
            .map(|node| (0.0, node))
            .collect();
        crate::layout::Node::new_hbox(children)
    }

    pub fn translate<G: common::Glyph>(
        &self,
        font: &dyn crate::common::Font<G>,
        content: &crate::layout::Node<G>,
        size: f32,
        style: Style,
    ) -> crate::layout::Node<G> {
        let params = font.calculate_general_params(size, style.into(), style.is_cramped());
        let half_height = content.height(false) - params.axis_height;
        let half_height = half_height.max(content.depth() + params.axis_height);

        let min_height = 2.0 * half_height.max(0.0);
        let result = crate::layout::Node::new_extended_glyph_vert(
            font,
            self.ch,
            min_height,
            size,
            style.into(),
            self.color,
        );
        result.unwrap_or_else(|| {
            let glyph = font.get_fallback_glyph(size, style.into());
            crate::layout::Node::Glyph {
                glyph,
                color: Color::Error,
            }
        })
    }
}

pub enum Field<Glyph: common::Glyph> {
    Empty,
    Space(f32),
    Symbol(Color, char),
    Text {
        text: String,
        scale_with_style: bool,
    },
    Fallback(Color),
    MathList(Option<Delimiter>, MathList<Glyph>, Option<Delimiter>),
    Operator {
        base: Box<Self>,
        limits: LimitPlacement,
    },
    Grid {
        kind: GridKind,
        rows: Vec<Vec<MathList<Glyph>>>,
    },
    Fraction(Box<Self>, Box<Self>),
    Radical {
        radicand: Box<Self>,
        degree: Option<MathList<Glyph>>,
    },
    Accent {
        kind: AccentKind,
        mark: char,
        base: Box<Self>,
        annotation: Option<Box<Self>>,
    },
    Layout {
        translation: crate::layout::Node<Glyph>,
        italic_correction: f32,
    }, // already translated
}

impl<G: common::Glyph> Field<G> {
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Empty)
    }

    pub(crate) fn with_accent(self, mark: char, kind: AccentKind) -> Self {
        Self::Accent {
            kind,
            mark,
            base: Box::new(self),
            annotation: None,
        }
    }

    pub(crate) fn set_limits(&mut self, placement: LimitPlacement) {
        if let Self::Operator { limits, .. } = self {
            *limits = placement;
        } else {
            let base = Box::new(std::mem::replace(self, Self::Empty));
            *self = Self::Operator {
                base,
                limits: placement,
            };
        }
    }

    fn operator_limits(&self) -> LimitPlacement {
        match self {
            Self::Operator { limits, .. } => *limits,
            Self::Accent { base, .. } => base.operator_limits(),
            // unicode-math defaults the integral family to side-set limits.
            Self::Symbol(_, '∫'..='∳' | '\u{2a0b}'..='\u{2a1c}') => LimitPlacement::Side,
            _ => LimitPlacement::Display,
        }
    }

    pub(crate) fn grouped_atom_type(&self) -> Option<AtomType> {
        if let Self::MathList(None, MathList { nodes, .. }, None) = self {
            if let [Node::Atom(atom)] = nodes.as_slice() {
                return Some(atom.atom_type.clone());
            }
        }
        None
    }

    fn remove_letter_dot(&mut self) {
        match self {
            Self::Symbol(_, ch @ '𝑖') => *ch = '𝚤',
            Self::Symbol(_, ch @ '𝑗') => *ch = '𝚥',
            Self::Symbol(_, ch @ 'i') => *ch = 'ı',
            Self::Symbol(_, ch @ 'j') => *ch = 'ȷ',
            Self::MathList(None, MathList { nodes, .. }, None) => {
                if let [Node::Atom(atom)] = nodes.as_mut_slice() {
                    if atom.subscript.is_empty() && atom.superscript.is_empty() {
                        atom.nucleus.remove_letter_dot();
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Clone)]
pub enum AtomType {
    Acc,
    Bin,
    Close,
    Inner,
    Op,
    Open,
    Ord,
    Punct,
    Rel,
}

impl AtomType {
    /// Some atoms might precede a binary operator, some don't
    pub fn might_precede_bin(&self) -> bool {
        !matches!(
            self,
            Self::Bin | Self::Op | Self::Rel | Self::Open | Self::Punct
        )
    }
}

pub struct Builder<Glyph: common::Glyph> {
    structure: Vec<wrapping::Boundary>,
    // End of the last operand in each open group. Only offer a break
    // before literal material once we know it connects two operands.
    groups: Vec<Option<usize>>,
    list: Vec<Node<Glyph>>,
    hints: Vec<(usize, u16)>,
}

impl<Glyph: common::Glyph> Default for Builder<Glyph> {
    fn default() -> Self {
        Self {
            list: Vec::new(),
            structure: Vec::new(),
            groups: Vec::new(),
            hints: Vec::new(),
        }
    }
}

impl<Glyph: common::Glyph> Builder<Glyph> {
    pub(crate) fn enter_group(&mut self) {
        self.groups.push(None);
    }

    pub(crate) fn leave_group(&mut self) {
        self.groups.pop();
    }

    pub(crate) fn slot_boundary(&mut self, start: bool) {
        let index = self.list.len();
        let level = self.groups.len();
        let Some(previous) = self.groups.last_mut() else {
            return;
        };
        if start {
            self.structure.resize(index + 1, Default::default());
            if let Some(end) = previous.take() {
                self.structure[end].mark(level, false);
            }
            self.structure[index].mark(level, true);
        } else {
            *previous = Some(index);
        }
    }

    pub fn finish(self) -> MathList<Glyph> {
        MathList {
            nodes: self.list,
            structure: self.structure,
            hints: self.hints,
            sizing: DelimiterSizing::Fixed,
        }
    }

    /// Allow a break before the next atom, overriding its default penalty.
    /// Zero is preferred, not mandatory. Larger penalties discourage breaks.
    pub fn break_before_next(&mut self, penalty: u16) {
        let index = self.list.len();
        if index > 0 {
            self.hints.push((index, penalty));
        }
    }

    pub fn add_atom(&mut self, atom: Atom<Glyph>) {
        self.list.push(Node::Atom(atom));
    }

    pub fn add_symbol(&mut self, ch: char, color: Color) {
        let nucleus = Field::Symbol(color, ch);
        let atom = Atom {
            atom_type: AtomType::Ord,
            nucleus,
            subscript: Field::Empty,
            superscript: Field::Empty,
        };
        self.add_atom(atom);
    }
}

impl<Glyph: common::Glyph> MathList<Glyph> {
    pub fn with_delimiter_sizing(mut self, sizing: DelimiterSizing) -> Self {
        self.sizing = sizing;
        self
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn normalize_binary_operators(list: &mut [Node<Glyph>]) {
        use AtomType::*;

        let mut previous = None::<&mut AtomType>;
        for Node::Atom(atom) in list {
            // Explicit glue adds width without changing the neighboring atom classes.
            if atom.explicit_space().is_some() {
                continue;
            }

            let current = &mut atom.atom_type;
            if matches!(current, Bin)
                && !previous.as_deref().is_some_and(AtomType::might_precede_bin)
            {
                *current = Ord;
            }
            if matches!(current, Rel | Close | Punct) {
                if let Some(previous @ Bin) = previous {
                    *previous = Ord;
                }
            }
            previous = Some(current);
        }
        if let Some(last @ Bin) = previous {
            *last = Ord;
        }
    }

    /// Translate into boxes
    pub fn translate<B: common::FontBackend<Glyph = Glyph>>(
        self,
        backend: &B,
        size: f32,
        style: Style,
    ) -> crate::layout::Node<Glyph> {
        self.typeset(backend, size, style, false).single_line()
    }

    /// Measure once for repeated layout at different widths. Only the outer
    /// list can break; scripts, fractions and delimited groups remain intact.
    pub fn measure<B: common::FontBackend<Glyph = Glyph>>(
        self,
        backend: &B,
        size: f32,
        style: Style,
    ) -> MeasuredMath<Glyph> {
        self.typeset(backend, size, style, true)
    }

    fn typeset<B: common::FontBackend<Glyph = Glyph>>(
        self,
        backend: &B,
        size: f32,
        style: Style,
        wrap: bool,
    ) -> MeasuredMath<Glyph> {
        let mut list = self.nodes;
        let auto = self.sizing == DelimiterSizing::Automatic;
        let mut hints = self.hints.into_iter().peekable();
        // Translation replaces the original symbols with positioned glyphs.
        let mut symbols = Vec::new();

        let quad_size = backend.get_font(Family::Italic).em_size(size, style.into());
        let mu = quad_size / 18.0;
        let thin_space = 3.0 * mu;
        let med_space = 4.0 * mu;
        let thick_space = 5.0 * mu;

        // Translate the nucleus for all atoms which have not been translated yet
        for node in &mut list {
            let Node::Atom(atom) = node;
            if wrap || auto {
                symbols.push(match &atom.nucleus {
                    Field::Symbol(_, ch) => Some(*ch),
                    _ => None,
                });
            }
            let is_operator = matches!(atom.atom_type, AtomType::Op);
            let big = is_operator && style > Style::Text;
            let has_subscript = !atom.subscript.is_empty();
            let stack_limits = is_operator
                && (has_subscript || !atom.superscript.is_empty())
                && match atom.nucleus.operator_limits() {
                    LimitPlacement::Display => big,
                    LimitPlacement::AboveBelow => true,
                    LimitPlacement::Side => false,
                };

            // TODO: Implement Rule 14 from the TeX-book
            // This means dealing with kerning, ligatures

            atom.nucleus.translate(backend, size, style, big);

            atom.subscript
                .translate(backend, size, style.to_subscript(), false);
            atom.superscript
                .translate(backend, size, style.to_superscript(), false);

            if stack_limits {
                if let Some((base, italic_correction)) = atom.nucleus.take_translation() {
                    let font = backend.get_font(Family::Italic);
                    let params = font.calculate_limit_params(size, style.into());
                    let lower = atom.subscript.take_translation().map(|(node, _)| node);
                    let upper = atom.superscript.take_translation().map(|(node, _)| node);
                    atom.nucleus = Field::Layout {
                        translation: base.with_limits(lower, upper, italic_correction, &params),
                        italic_correction: 0.0,
                    };
                }
            }
        }

        Self::normalize_binary_operators(&mut list);

        let mut breaks = wrapping::Breaks::default();
        let mut fences = Vec::new();
        let mut nodes = Vec::new();
        nodes.reserve_exact(list.len() * 2);
        {
            let mut previous_atom_type = None::<AtomType>;
            for (index, node) in list.iter_mut().enumerate() {
                let Node::Atom(atom) = node;
                if let Some(width) = atom.explicit_space() {
                    nodes.push((0.0, crate::layout::Node::Glue(width)));
                    continue;
                }

                let atom_type = &atom.atom_type;
                let before_spacing = nodes.len();

                let nucleus = atom.nucleus.take_translation();
                let subscript = atom.subscript.take_translation().map(|(node, _)| node);
                let superscript = atom.superscript.take_translation().map(|(node, _)| node);
                if let Some(previous_atom_type) = &previous_atom_type {
                    let is_script = style <= Style::Script;
                    let spacing = spacing(
                        previous_atom_type,
                        atom_type,
                        is_script,
                        thin_space,
                        med_space,
                        thick_space,
                    );

                    if spacing > 0.0 {
                        nodes.push((0.0, crate::layout::Node::Glue(spacing)));
                    }
                }

                if wrap {
                    let mut hint = None;
                    while let Some((_, penalty)) = hints.next_if(|(at, _)| *at <= index) {
                        hint = Some(penalty);
                    }
                    breaks.visit(
                        before_spacing,
                        nodes.len(),
                        previous_atom_type.as_ref(),
                        atom_type,
                        self.structure
                            .get(index)
                            .copied()
                            .unwrap_or_default()
                            .with_symbol(symbols[index]),
                        hint,
                    );
                }
                previous_atom_type = Some(atom_type.clone());

                let atom = if subscript.is_some() || superscript.is_some() {
                    let font = backend.get_font(Family::Italic);
                    let params =
                        font.calculate_script_params(size, style.into(), style.is_cramped());
                    Some(layout_helper::attach_scripts(
                        &params,
                        nucleus,
                        subscript,
                        superscript,
                        matches!(atom_type, AtomType::Op),
                        font.space_after_script(size, style.into()),
                    ))
                } else {
                    nucleus.map(|(node, _)| node)
                };
                if let Some(atom) = atom {
                    if auto && matches!(atom, crate::layout::Node::Glyph { .. }) {
                        if let Some(ch) = symbols[index] {
                            if matches!(atom_type, AtomType::Open | AtomType::Close) {
                                fences.push((nodes.len(), ch));
                            }
                        }
                    }
                    nodes.push((0.0, atom));
                }
            }
        }

        let pairs = if fences.is_empty() {
            Vec::new()
        } else {
            fences::size_pairs(
                &mut nodes,
                fences,
                backend.get_font(Family::Italic),
                size,
                style,
            )
        };
        MeasuredMath::new(nodes, breaks, size, pairs)
    }
}

impl<Glyph: common::Glyph> Field<Glyph> {
    fn translate<B: common::FontBackend<Glyph = Glyph>>(
        &mut self,
        backend: &B,
        size: f32,
        style: Style,
        big: bool,
    ) {
        match self {
            Field::Space(em) => {
                let font = backend.get_font(Family::Italic);
                *self = Field::Layout {
                    translation: crate::layout::Node::Glue(*em * font.em_size(size, style.into())),
                    italic_correction: 0.0,
                };
            }
            Field::Symbol(color, ch) => {
                let font = backend.get_font(Family::Italic);

                let display_glyph = if big {
                    font.get_display_operator(*ch, size, style.into())
                } else {
                    None
                };
                let glyph = display_glyph.or_else(|| font.get_glyph(*ch, size, style.into()));

                let (color, glyph) = if let Some(glyph) = glyph {
                    (*color, glyph)
                } else {
                    let glyph = font.get_fallback_glyph(size, style.into());
                    (Color::Error, glyph)
                };

                let italic_correction = glyph.italic_correction();
                let translation = crate::layout::Node::Glyph { glyph, color };
                *self = Field::Layout {
                    translation,
                    italic_correction,
                };
            }
            Field::Fallback(color) => {
                let font = backend.get_font(Family::Italic);
                let glyph = font.get_fallback_glyph(size, style.into());
                let italic_correction = glyph.italic_correction();
                let translation = crate::layout::Node::Glyph {
                    glyph,
                    color: *color,
                };
                *self = Field::Layout {
                    translation,
                    italic_correction,
                };
            }
            Field::Text {
                text,
                scale_with_style,
            } => {
                let font = backend.get_font(Family::Roman);
                let text_style = if *scale_with_style {
                    style.into()
                } else {
                    common::FontStyle::Text
                };
                let run = font.shape_text(text, size, text_style);
                *self = Field::Layout {
                    translation: crate::layout::Node::new_text(run),
                    italic_correction: 0.0,
                };
            }
            Field::MathList(left, list, right) => {
                if let (None, [Node::Atom(atom)], None) =
                    (left.as_ref(), list.nodes.as_mut_slice(), right.as_ref())
                {
                    if matches!(atom.atom_type, AtomType::Ord)
                        && atom.subscript.is_empty()
                        && atom.superscript.is_empty()
                    {
                        // A lone ordinary nucleus retains its metrics through braces.
                        atom.nucleus.translate(backend, size, style, false);
                        *self = std::mem::replace(&mut atom.nucleus, Field::Empty);
                        return;
                    }
                }

                let taken_list = std::mem::replace(list, Builder::default().finish());
                let content = taken_list.translate(backend, size, style);
                let font = backend.get_font(Family::Italic);
                let translation =
                    Delimiter::surround(content, left.as_ref(), right.as_ref(), font, size, style);

                *self = Field::Layout {
                    translation,
                    italic_correction: 0.0,
                };
            }
            Field::Grid { kind, rows } => {
                let cell_style = match kind {
                    GridKind::Matrix(_) => Style::Text,
                    GridKind::Aligned => Style::Display,
                };
                let rows = std::mem::take(rows)
                    .into_iter()
                    .map(|row| {
                        row.into_iter()
                            .enumerate()
                            .map(|(column, mut cell)| {
                                if matches!(kind, GridKind::Aligned) && column % 2 == 1 {
                                    // TeX inserts an empty ordinary atom before a right-hand cell
                                    // so a leading relation keeps its normal left-hand spacing.
                                    cell.nodes.insert(
                                        0,
                                        Node::Atom(Atom {
                                            atom_type: AtomType::Ord,
                                            nucleus: Field::Empty,
                                            subscript: Field::Empty,
                                            superscript: Field::Empty,
                                        }),
                                    );
                                }
                                cell.translate(backend, size, cell_style)
                            })
                            .collect()
                    })
                    .collect();
                let font = backend.get_font(Family::Italic);
                let em = font.em_size(size, cell_style.into());
                let params = font.calculate_general_params(size, style.into(), style.is_cramped());
                let content = crate::layout::Node::new_grid(rows, *kind, em, params.axis_height);
                let translation = if let GridKind::Matrix(Some((left, right))) = *kind {
                    let left = Delimiter {
                        ch: left,
                        color: Color::Normal,
                    };
                    let right = Delimiter {
                        ch: right,
                        color: Color::Normal,
                    };
                    Delimiter::surround(content, Some(&left), Some(&right), font, size, style)
                } else {
                    content
                };
                *self = Field::Layout {
                    translation,
                    italic_correction: 0.0,
                };
            }
            Field::Operator { base, .. } => {
                base.translate(backend, size, style, big);
                *self = std::mem::replace(base.as_mut(), Field::Empty);
            }
            Field::Accent {
                kind,
                mark,
                base,
                annotation,
            } => {
                if matches!(kind, AccentKind::Above | AccentKind::WideAbove) {
                    base.remove_letter_dot();
                }

                base.translate(backend, size, style.to_cramped(), big);
                let (base, italic_correction) = base
                    .take_translation()
                    .unwrap_or_else(|| (crate::layout::Node::Glue(0.0), 0.0));
                let annotation = annotation.as_mut().and_then(|label| {
                    let label_style = match kind {
                        AccentKind::UnderDecoration => style.to_subscript(),
                        _ => style.to_superscript(),
                    };
                    label.translate(backend, size, label_style, false);
                    label.take_translation().map(|(node, _)| node)
                });
                let font = backend.get_font(Family::Italic);
                let translation =
                    base.with_accent(font, size, style.into(), (*mark, *kind), annotation);
                *self = Field::Layout {
                    translation,
                    italic_correction,
                };
            }
            Field::Radical { radicand, degree } => {
                radicand.translate(backend, size, style.to_cramped(), false);
                let radicand = radicand.take_translation().map_or_else(
                    || crate::layout::Node::new_hbox(Vec::new()),
                    |(node, _)| node,
                );
                let degree = degree
                    .take()
                    .map(|list| list.translate(backend, size, Style::SuperScript));
                let font = backend.get_font(Family::Italic);
                *self = Field::Layout {
                    translation: radicand.with_radical(font, size, style.into(), degree),
                    italic_correction: 0.0,
                };
            }
            Field::Fraction(num, denom) => {
                let mut children = Vec::new();
                children.reserve_exact(3);

                num.translate(backend, size, style.to_numerator(), false);
                denom.translate(backend, size, style.to_denominator(), false);

                let num = num.take_translation();
                let denom = denom.take_translation();

                let font = backend.get_font(Family::Italic);
                let general_params =
                    font.calculate_general_params(size, style.into(), style.is_cramped());
                let frac_params =
                    font.calculate_fraction_params(size, style.into(), style.is_cramped());

                let width = {
                    let mut width = 0.0f32;
                    if let Some((num, italic_correction)) = &num {
                        width = width.max(num.advance(true) + italic_correction);
                    };
                    if let Some((denom, italic_correction)) = &denom {
                        width = width.max(denom.advance(false) + italic_correction);
                    }

                    width
                };

                let mut vshift = general_params.axis_height;
                if let Some((denom, italic_correction)) = denom {
                    let gap = layout_helper::calculate_denominator_gap(
                        general_params.axis_height,
                        &frac_params,
                        &denom,
                    );
                    vshift -= denom.height(false) + gap + frac_params.rule_thickness / 2.0;

                    let hshift = (width - denom.advance(true) - italic_correction).max(0.0) / 2.0;
                    children.push((hshift, denom));
                    children.push((0.0, crate::layout::Node::Glue(gap)));
                }

                children.push((
                    0.0,
                    crate::layout::Node::new_rule(width, frac_params.rule_thickness),
                ));

                if let Some((num, italic_correction)) = num {
                    let gap = layout_helper::calculate_numerator_gap(
                        general_params.axis_height,
                        &frac_params,
                        &num,
                    );
                    let hshift = (width - num.advance(true) - italic_correction).max(0.0) / 2.0;
                    children.push((0.0, crate::layout::Node::Glue(gap)));
                    children.push((hshift, num));
                }

                let vbox = crate::layout::Node::new_vbox(children);
                let translation = crate::layout::Node::new_hbox(vec![(vshift, vbox)]);
                *self = Field::Layout {
                    translation,
                    italic_correction: 0.0,
                };
            }
            Field::Empty | Field::Layout { .. } => {}
        }
    }

    fn take_translation(&mut self) -> Option<(crate::layout::Node<Glyph>, f32)> {
        let mut f = Field::Empty;
        std::mem::swap(&mut f, self);
        match f {
            Field::Layout {
                translation,
                italic_correction,
            } => Some((translation, italic_correction)),
            _ => None,
        }
    }
}
