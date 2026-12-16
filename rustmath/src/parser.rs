use crate::{
    common::{Color, Family},
    mathlist::{AccentKind, Atom, AtomType, Delimiter, Field, LimitPlacement, MathList},
};
use nom::{
    character::complete,
    sequence::{delimited, preceded},
    Parser,
};
use std::marker::PhantomData;
use unicode_normalization::{char::canonical_combining_class, UnicodeNormalization};

use self::error::{make_recoverable_error, ErrorKind};

mod error;
mod grid;
mod tables;

type ParseResult<'a, T> = nom::IResult<&'a str, T, error::Error<&'a str>>;

enum Command<'a> {
    Named(&'a str),
    SingleChar(char),
}

struct ParserImp<Glyph: crate::common::Glyph> {
    family: Family,
    m: PhantomData<Glyph>,
}

impl<Glyph: crate::common::Glyph> ParserImp<Glyph> {
    fn whitespace(src: &str) -> ParseResult<'_, ()> {
        use nom::Input;
        let (src, _) = src.split_at_position_complete(|ch| !ch.is_whitespace())?;
        Ok((src, ()))
    }

    fn handle_char(&self, ch: char) -> (AtomType, Field<Glyph>) {
        if !ch.is_ascii() && ch.is_alphabetic() {
            // Decompose letters with supported marks, not mathematical operators
            // such as ≠, which already have their own glyph and spacing class.
            let mut decomposed = std::iter::once(ch).nfd();
            let base = decomposed.next().unwrap();
            let marks: Option<Vec<_>> = decomposed
                .map(|mark| Self::combining_accent(mark).map(|kind| (mark, kind)))
                .collect();
            if let Some(marks) = marks.filter(|marks| !marks.is_empty() && base.is_alphabetic()) {
                let (atom_type, base) = self.handle_symbol(base);
                let field = marks
                    .into_iter()
                    .fold(base, |base, (mark, kind)| base.with_accent(mark, kind));
                return (atom_type, field);
            }
        }
        self.handle_symbol(ch)
    }

    fn combining_accent(mark: char) -> Option<AccentKind> {
        Some(match canonical_combining_class(mark) {
            1 => AccentKind::Overlay,
            202 | 218 | 220 | 222 | 233 | 240 => AccentKind::Below,
            214 | 216 | 228 | 230 | 232 | 234 => AccentKind::Above,
            _ => return None,
        })
    }

    fn handle_symbol(&self, ch: char) -> (AtomType, Field<Glyph>) {
        // HACK: Map chars to their math equivalent
        let ch = match (self.family, ch) {
            (_, '-') => '−',
            (_, '*') => '∗',
            (Family::Italic, 'h') => 'ℎ',
            (Family::Italic, 'A'..='Z') => {
                char::from_u32(ch as u32 + '𝐴' as u32 - 'A' as u32).unwrap()
            }
            (Family::Italic, 'a'..='z') => {
                char::from_u32(ch as u32 + '𝑎' as u32 - 'a' as u32).unwrap()
            }
            _ => ch,
        };

        let (symbol, atom_type) = match tables::CharClassification::classify(ch).to_atom_type() {
            Some(atom_type) => (Field::Symbol(Color::Normal, ch), atom_type),
            None => (Field::Fallback(Color::Error), AtomType::Ord),
        };

        (atom_type, symbol)
    }

    fn make_error_field(text: &[&str]) -> Field<Glyph> {
        let len = text.into_iter().map(|x| x.len()).sum();
        match len {
            0 => Field::Empty,
            1 => Field::Symbol(Color::Error, text[0].chars().next().unwrap()),
            _ => {
                let mut builder = crate::mathlist::Builder::default();
                for text in text {
                    for ch in text.chars() {
                        builder.add_symbol(ch, Color::Error);
                    }
                }
                Field::MathList(None, builder.finish(), None)
            }
        }
    }

    fn delimiter<'a>(&self, src: &'a str) -> ParseResult<'a, Option<Delimiter>> {
        let (src, _) = Self::whitespace(src)?;
        if src.starts_with(".") {
            return Ok((&src[1..], None));
        }

        let (remaining, (_, field)) = self.field(src, false)?;
        let delim = match field {
            Field::Empty => None,
            Field::Symbol(color, ch) => Some(Delimiter { ch, color }),
            _ => return make_recoverable_error(src, ErrorKind::InvalidDelimiter),
        };

        Ok((remaining, delim))
    }

    fn handle_command<'a>(
        &self,
        cmd: &'_ str,
        remaining: &'a str,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        if let Some(operator) = Self::named_operator(cmd) {
            return Ok((remaining, operator));
        }
        if let Some(space) = Self::spacing_command(cmd) {
            return Ok((remaining, (AtomType::Ord, Field::Space(space))));
        }
        if let Some(ch) = tables::command_to_char(cmd) {
            return Ok((remaining, self.handle_char(ch)));
        }

        Ok(match cmd {
            "\\" | "%" | "$" | "_" | "^" | "{" | "}" | "&" => {
                let ch = cmd.chars().next().unwrap();
                (remaining, self.handle_char(ch))
            }
            "to" => (remaining, self.handle_char('→')),
            "left" => {
                let (remaining, left) = self.delimiter(remaining)?;
                let (remaining, content) = self.parse(remaining, &["\\right"])?;
                let (remaining, _) = Self::whitespace(remaining)?;
                let (remaining, _) = nom::bytes::complete::tag("\\right").parse(remaining)?;
                let (remaining, right) = self.delimiter(remaining)?;

                let field = Field::MathList(left, content, right);
                (remaining, (AtomType::Inner, field))
            }
            "frac" => {
                let (remaining, (_, numerator)) = self.field(remaining, false)?;
                let (remaining, (_, denominator)) = self.field(remaining, false)?;

                let field = Field::Fraction(numerator.into(), denominator.into());
                (remaining, (AtomType::Inner, field))
            }
            "mathop" => {
                let (remaining, (_, mut field)) = self.field(remaining, false)?;
                field.set_limits(LimitPlacement::Display);
                (remaining, (AtomType::Op, field))
            }
            _ => return make_recoverable_error(remaining, ErrorKind::UnsupportedCommand),
        })
    }

    fn named_operator(cmd: &str) -> Option<(AtomType, Field<Glyph>)> {
        let (name, limits) = match cmd {
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
            | "sinh" | "cosh" | "tanh" | "coth" | "exp" | "log" | "ln" | "lg" | "arg" | "deg"
            | "dim" | "hom" | "ker" => (cmd, LimitPlacement::Side),
            "lim" | "max" | "min" | "sup" | "inf" | "det" | "gcd" | "Pr" => {
                (cmd, LimitPlacement::Display)
            }
            "liminf" => ("lim\u{2009}inf", LimitPlacement::Display),
            "limsup" => ("lim\u{2009}sup", LimitPlacement::Display),
            _ => return None,
        };
        let mut name = Field::Text {
            text: name.to_owned(),
            scale_with_style: true,
        };
        name.set_limits(limits);
        Some((AtomType::Op, name))
    }

    fn spacing_command(cmd: &str) -> Option<f32> {
        Some(match cmd {
            "," | "thinspace" => 3.0 / 18.0,
            ":" | "medspace" => 4.0 / 18.0,
            ";" | "thickspace" => 5.0 / 18.0,
            "!" | "negthinspace" => -3.0 / 18.0,
            " " => 1.0 / 3.0,
            "quad" => 1.0,
            "qquad" => 2.0,
            _ => return None,
        })
    }

    fn parse_command<'a>(
        &self,
        src: &'a str,
        with_args: bool,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        let (src, cmd) = preceded(
            complete::char('\\'),
            nom::branch::alt((
                complete::alpha1.map(Command::Named),
                complete::anychar.map(Command::SingleChar),
            )),
        )
        .parse(src)?;

        let mut buf = [0; 4];
        let cmd = match cmd {
            Command::Named(cmd) => cmd,
            Command::SingleChar(ch) => ch.encode_utf8(&mut buf),
        };

        let result = match cmd {
            "sqrt" => self.parse_radical(src),
            "mathrm" => Self::parse_roman(src),
            "text" | "mbox" => Self::parse_text(src, cmd == "text"),
            "operatorname" => Self::parse_operator_name(src),
            "begin" => self.parse_grid(src),
            _ => {
                if let Some((mark, kind)) = tables::accent_command(cmd) {
                    self.parse_accent(src, mark, kind)
                } else if with_args {
                    self.handle_command(cmd, src)
                } else {
                    self.handle_command(cmd, "")
                        .map(|(_, result)| (src, result))
                }
            }
        };

        result.or_else(|_| {
            let field = Self::make_error_field(&["\\", cmd]);
            Ok((src, (AtomType::Ord, field)))
        })
    }

    fn parse_operator_name(src: &str) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (src, ()) = Self::whitespace(src)?;
        let (src, placement) = match src.strip_prefix('*') {
            Some(body) => (body, LimitPlacement::Display),
            None => (src, LimitPlacement::Side),
        };
        let (remaining, (_, mut name)) = Self::parse_text(src, true)?;
        name.set_limits(placement);
        Ok((remaining, (AtomType::Op, name)))
    }

    fn parse_roman(src: &str) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (src, ()) = Self::whitespace(src)?;
        if Self::missing_operand(src) {
            return make_recoverable_error(src, ErrorKind::MissingMathArgument);
        }

        let upright = Self {
            family: Family::Roman,
            m: PhantomData,
        };
        if src.starts_with('{') {
            upright.primary_field(src, false)
        } else {
            upright.field(src, false)
        }
    }

    fn parse_text(src: &str, scale_with_style: bool) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (src, ()) = Self::whitespace(src)?;
        let (src, _) = complete::char('{')(src)?;
        let mut chars = src.char_indices().peekable();
        let mut text = String::new();
        let mut groups = 1;

        while let Some((offset, ch)) = chars.next() {
            match ch {
                '{' => groups += 1,
                '}' => {
                    groups -= 1;
                    if groups == 0 {
                        let field = Field::Text {
                            text,
                            scale_with_style,
                        };
                        return Ok((&src[offset + 1..], (AtomType::Ord, field)));
                    }
                }
                '\\' => match chars.next() {
                    Some((_, ',')) => text.push('\u{2009}'),
                    Some((_, ':')) => text.push('\u{205f}'),
                    Some((_, ';')) => text.push('\u{2004}'),
                    Some((
                        _,
                        escaped
                        @ ('\\' | '{' | '}' | '%' | '$' | '_' | '#' | '&' | '^' | '~' | ' '),
                    )) => {
                        text.push(escaped);
                    }
                    _ => {
                        return make_recoverable_error(
                            &src[offset..],
                            ErrorKind::UnsupportedCommand,
                        )
                    }
                },
                '\r' | '\n' | '\t' => {
                    // The renderer is single-line; treat a line break or tab as word space.
                    if ch == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n') {
                        chars.next();
                    }
                    text.push(' ');
                }
                _ => text.push(ch),
            }
        }
        make_recoverable_error(src, ErrorKind::UnclosedText)
    }

    fn parse_radical<'a>(&self, src: &'a str) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        let (mut src, ()) = Self::whitespace(src)?;
        let mut degree = None;
        if let Some(index_src) = src.strip_prefix('[') {
            let (remaining, index) = self.parse(index_src, &["]"])?;
            let (remaining, ()) = Self::whitespace(remaining)?;
            let (remaining, _) = complete::char(']')(remaining)?;
            let (remaining, ()) = Self::whitespace(remaining)?;
            src = remaining;
            if !index.is_empty() {
                degree = Some(index);
            }
        }

        if Self::missing_operand(src) {
            return make_recoverable_error(src, ErrorKind::MissingRadicand);
        }

        let (remaining, (_, radicand)) = if src.starts_with('{') {
            self.primary_field(src, false)?
        } else {
            self.field(src, false)?
        };
        Ok((
            remaining,
            (
                AtomType::Ord,
                Field::Radical {
                    radicand: Box::new(radicand),
                    degree,
                },
            ),
        ))
    }

    fn parse_accent<'a>(
        &self,
        src: &'a str,
        mark: char,
        kind: AccentKind,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        let (src, ()) = Self::whitespace(src)?;
        if Self::missing_operand(src) {
            return make_recoverable_error(src, ErrorKind::MissingAccentBase);
        }

        let (remaining, (atom_type, base)) = self.primary_field(src, false)?;
        let atom_type = if kind == AccentKind::Overlay {
            base.grouped_atom_type().unwrap_or(atom_type)
        } else {
            AtomType::Ord
        };
        Ok((remaining, (atom_type, base.with_accent(mark, kind))))
    }

    fn missing_operand(src: &str) -> bool {
        src.is_empty()
            || src.starts_with(['}', '_', '^', '&'])
            || ["\\right", "\\end", "\\\\"]
                .iter()
                .any(|stop| Self::starts_with_token(src, stop))
    }

    fn postfix_accent(src: &str) -> Option<(&str, char, AccentKind)> {
        let mark = src.chars().next()?;
        if let Some(kind) = Self::combining_accent(mark) {
            return Some((&src[mark.len_utf8()..], mark, kind));
        }

        // Older formulas used commands such as q\dot as combining glyphs.
        // Keep them usable when there is no following operand for the command.
        let name = src.strip_prefix('\\')?;
        let (remaining, name) = complete::alpha1::<_, error::Error<_>>(name).ok()?;
        let (mark, kind) = tables::accent_command(name)?;
        let next = remaining.trim_start_matches(char::is_whitespace);
        if matches!(
            kind,
            AccentKind::OverDecoration | AccentKind::UnderDecoration
        ) || !Self::missing_operand(next)
        {
            return None;
        }
        Some((remaining, mark, kind))
    }

    fn field<'a>(
        &self,
        src: &'a str,
        with_args: bool,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        let (mut remaining, (atom_type, mut base)) = self.primary_field(src, with_args)?;
        while let Some((rest, mark, kind)) = Self::postfix_accent(remaining) {
            base = base.with_accent(mark, kind);
            remaining = rest;
        }
        Ok((remaining, (atom_type, base)))
    }

    fn primary_field<'a>(
        &self,
        src: &'a str,
        with_args: bool,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        let (src, _) = Self::whitespace(src)?;

        let parse_command = |src| self.parse_command(src, with_args);
        let parse_char = complete::anychar.map(|ch| self.handle_char(ch));
        let parse_broken_char = complete::one_of("{}").map(|ch| {
            let mut buf = [0; 4];
            (
                AtomType::Ord,
                Self::make_error_field(&[ch.encode_utf8(&mut buf)]),
            )
        });
        let parse_group = delimited(
            complete::char('{'),
            |src| self.parse(src, &["}"]),
            complete::char('}'),
        )
        .map(|ml| {
            let field = Field::MathList(None, ml, None);
            (AtomType::Ord, field)
        });

        let mut parser =
            nom::branch::alt((parse_group, parse_command, parse_broken_char, parse_char));

        parser.parse(src)
    }

    fn limit_modifier(src: &str) -> Option<(&str, LimitPlacement)> {
        let (remaining, name) =
            complete::alpha1::<_, error::Error<_>>(src.strip_prefix('\\')?).ok()?;
        let placement = match name {
            "limits" => LimitPlacement::AboveBelow,
            "nolimits" => LimitPlacement::Side,
            _ => return None,
        };
        Some((remaining, placement))
    }

    fn atom<'a>(&self, src: &'a str) -> ParseResult<'a, Atom<Glyph>> {
        let (mut src, (atom_type, mut nucleus)) = self.field(src, true)?;
        let mut subscript = Field::Empty;
        let mut superscript = Field::Empty;

        let mut parse_subscript =
            preceded(nom::bytes::complete::tag("_"), |src| self.field(src, false));

        let mut parse_superscript =
            preceded(nom::bytes::complete::tag("^"), |src| self.field(src, false));

        loop {
            (src, ()) = Self::whitespace(src)?;
            if matches!(atom_type, AtomType::Op) {
                if let Some((remaining, placement)) = Self::limit_modifier(src) {
                    nucleus.set_limits(placement);
                    src = remaining;
                    continue;
                }
            }
            if let Ok((remaining, script)) = parse_subscript.parse(src) {
                // TODO: Error in case of double subscript
                subscript = script.1;
                src = remaining;
                continue;
            }
            if let Ok((remaining, script)) = parse_superscript.parse(src) {
                // TODO: Error in case of double superscript
                superscript = script.1;
                src = remaining;
                continue;
            }
            break;
        }

        if let Field::Accent {
            kind, annotation, ..
        } = &mut nucleus
        {
            let label = match kind {
                AccentKind::OverDecoration => Some(&mut superscript),
                AccentKind::UnderDecoration => Some(&mut subscript),
                _ => None,
            };
            if let Some(label) = label.filter(|label| !label.is_empty()) {
                *annotation = Some(Box::new(std::mem::replace(label, Field::Empty)));
            }
        }

        let atom = Atom {
            atom_type,
            nucleus,
            subscript,
            superscript,
        };

        Ok((src, atom))
    }

    fn starts_with_token(src: &str, token: &str) -> bool {
        src.strip_prefix(token).is_some_and(|rest| {
            !token.ends_with(|ch: char| ch.is_ascii_alphabetic())
                || !rest.starts_with(|ch: char| ch.is_ascii_alphabetic())
        })
    }

    fn parse<'a>(&self, src: &'a str, stops: &[&str]) -> ParseResult<'a, MathList<Glyph>> {
        let mut builder = crate::mathlist::Builder::default();
        let mut src = src;

        loop {
            let (remaining, _) = Self::whitespace(src)?;
            if remaining.is_empty()
                || stops
                    .iter()
                    .any(|stop| Self::starts_with_token(remaining, stop))
            {
                break;
            }

            let (remaining, atom) = self.atom(remaining)?;
            builder.add_atom(atom);

            src = remaining;
        }

        let ml = builder.finish();
        Ok((src, ml))
    }
}

fn math_parser<G: crate::common::Glyph>() -> ParserImp<G> {
    ParserImp {
        family: Family::Italic,
        m: PhantomData,
    }
}

// Share Unicode classification, italic mapping and accent handling without
// interpreting the character as TeX syntax.
pub(crate) fn math_char<G: crate::common::Glyph>(ch: char) -> (AtomType, Field<G>) {
    math_parser().handle_char(ch)
}

pub fn parse<G: crate::common::Glyph>(src: &str) -> Option<MathList<G>> {
    math_parser().parse(src, &[]).ok().map(|r| r.1)
}
