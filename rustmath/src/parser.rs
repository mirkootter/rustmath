use crate::{
    common::Color,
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
mod tables;

type ParseResult<'a, T> = nom::IResult<&'a str, T, error::Error<&'a str>>;

enum Command<'a> {
    Named(&'a str),
    SingleChar(char),
}

struct ParserImp<Glyph: crate::common::Glyph> {
    m: PhantomData<Glyph>,
}

impl<Glyph: crate::common::Glyph> ParserImp<Glyph> {
    fn whitespace(src: &str) -> ParseResult<'_, ()> {
        use nom::Input;
        let (src, _) = src.split_at_position_complete(|ch| !ch.is_whitespace())?;
        Ok((src, ()))
    }

    fn handle_char(ch: char) -> (AtomType, Field<Glyph>) {
        if !ch.is_ascii() && ch.is_alphabetic() {
            // Decompose letters with supported marks, not mathematical operators
            // such as ≠, which already have their own glyph and spacing class.
            let mut decomposed = std::iter::once(ch).nfd();
            let base = decomposed.next().unwrap();
            let marks: Option<Vec<_>> = decomposed
                .map(|mark| Self::combining_accent(mark).map(|kind| (mark, kind)))
                .collect();
            if let Some(marks) = marks.filter(|marks| !marks.is_empty() && base.is_alphabetic()) {
                let (atom_type, base) = Self::handle_symbol(base);
                let field = marks
                    .into_iter()
                    .fold(base, |base, (mark, kind)| base.with_accent(mark, kind));
                return (atom_type, field);
            }
        }
        Self::handle_symbol(ch)
    }

    fn combining_accent(mark: char) -> Option<AccentKind> {
        Some(match canonical_combining_class(mark) {
            1 => AccentKind::Overlay,
            202 | 218 | 220 | 222 | 233 | 240 => AccentKind::Below,
            214 | 216 | 228 | 230 | 232 | 234 => AccentKind::Above,
            _ => return None,
        })
    }

    fn handle_symbol(ch: char) -> (AtomType, Field<Glyph>) {
        // HACK: Map chars to their math equivalent
        let ch = match ch {
            '-' => '−',
            '*' => '∗',
            'h' => 'ℎ',
            'A'..='Z' => char::from_u32(ch as u32 + '𝐴' as u32 - 'A' as u32).unwrap(),
            'a'..='z' => char::from_u32(ch as u32 + '𝑎' as u32 - 'a' as u32).unwrap(),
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

    fn delimiter(src: &str) -> ParseResult<'_, Option<Delimiter>> {
        let (src, _) = Self::whitespace(src)?;
        if src.starts_with(".") {
            return Ok((&src[1..], None));
        }

        let (remaining, (_, field)) = Self::field(src, false)?;
        let delim = match field {
            Field::Empty => None,
            Field::Symbol(color, ch) => Some(Delimiter { ch, color }),
            _ => return make_recoverable_error(src, ErrorKind::InvalidDelimiter),
        };

        Ok((remaining, delim))
    }

    fn handle_command<'a>(
        cmd: &'_ str,
        remaining: &'a str,
    ) -> ParseResult<'a, (AtomType, Field<Glyph>)> {
        if let Some(ch) = tables::command_to_char(cmd) {
            return Ok((remaining, Self::handle_char(ch)));
        }

        Ok(match cmd {
            "\\" | " " | "%" | "$" | "_" | "^" | "{" | "}" => {
                // TODO: ' ' does not work
                let ch = cmd.chars().next().unwrap();
                (remaining, Self::handle_char(ch))
            }
            "left" => {
                let (remaining, left) = Self::delimiter(remaining)?;
                let (remaining, content) = Self::parse(remaining, Some("\\right"))?;
                let (remaining, _) = Self::whitespace(remaining)?;
                let (remaining, _) = nom::bytes::complete::tag("\\right").parse(remaining)?;
                let (remaining, right) = Self::delimiter(remaining)?;

                let field = Field::MathList(left, content, right);
                (remaining, (AtomType::Inner, field))
            }
            "frac" => {
                let (remaining, (_, numerator)) = Self::field(remaining, false)?;
                let (remaining, (_, denominator)) = Self::field(remaining, false)?;

                let field = Field::Fraction(numerator.into(), denominator.into());
                (remaining, (AtomType::Inner, field))
            }
            "mathop" => {
                let (remaining, (_, mut field)) = Self::field(remaining, false)?;
                field.set_limits(LimitPlacement::Display);
                (remaining, (AtomType::Op, field))
            }
            _ => return make_recoverable_error(remaining, ErrorKind::UnsupportedCommand),
        })
    }

    fn parse_command(src: &str, with_args: bool) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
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

        let result = if cmd == "sqrt" {
            Self::parse_radical(src)
        } else if let Some((mark, kind)) = tables::accent_command(cmd) {
            Self::parse_accent(src, mark, kind)
        } else if with_args {
            Self::handle_command(cmd, src)
        } else {
            Self::handle_command(cmd, "").map(|(_, result)| (src, result))
        };

        result.or_else(|_| {
            let field = Self::make_error_field(&["\\", cmd]);
            Ok((src, (AtomType::Ord, field)))
        })
    }

    fn parse_radical(src: &str) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (mut src, ()) = Self::whitespace(src)?;
        let mut degree = None;
        if let Some(index_src) = src.strip_prefix('[') {
            let (remaining, index) = Self::parse(index_src, Some("]"))?;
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
            Self::primary_field(src, false)?
        } else {
            Self::field(src, false)?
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

    fn parse_accent(
        src: &str,
        mark: char,
        kind: AccentKind,
    ) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (src, ()) = Self::whitespace(src)?;
        if Self::missing_operand(src) {
            return make_recoverable_error(src, ErrorKind::MissingAccentBase);
        }

        let (remaining, (atom_type, base)) = Self::primary_field(src, false)?;
        let atom_type = if kind == AccentKind::Overlay {
            base.grouped_atom_type().unwrap_or(atom_type)
        } else {
            AtomType::Ord
        };
        Ok((remaining, (atom_type, base.with_accent(mark, kind))))
    }

    fn missing_operand(src: &str) -> bool {
        src.is_empty()
            || src.starts_with(['}', '_', '^'])
            || src
                .strip_prefix("\\right")
                .is_some_and(|rest| !rest.starts_with(|ch: char| ch.is_ascii_alphabetic()))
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

    fn field(src: &str, with_args: bool) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (mut remaining, (atom_type, mut base)) = Self::primary_field(src, with_args)?;
        while let Some((rest, mark, kind)) = Self::postfix_accent(remaining) {
            base = base.with_accent(mark, kind);
            remaining = rest;
        }
        Ok((remaining, (atom_type, base)))
    }

    fn primary_field(src: &str, with_args: bool) -> ParseResult<'_, (AtomType, Field<Glyph>)> {
        let (src, _) = Self::whitespace(src)?;

        let parse_command = |src| Self::parse_command(src, with_args);
        let parse_char = complete::anychar.map(Self::handle_char);
        let parse_broken_char = complete::one_of("{}").map(|ch| {
            let mut buf = [0; 4];
            (
                AtomType::Ord,
                Self::make_error_field(&[ch.encode_utf8(&mut buf)]),
            )
        });
        let parse_group = delimited(
            complete::char('{'),
            |src| Self::parse(src, Some("}")),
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

    pub fn atom(src: &str) -> ParseResult<'_, Atom<Glyph>> {
        let (mut src, (atom_type, mut nucleus)) = Self::field(src, true)?;
        let mut subscript = Field::Empty;
        let mut superscript = Field::Empty;

        let mut parse_subscript = preceded(nom::bytes::complete::tag("_"), |src| {
            Self::field(src, false)
        });

        let mut parse_superscript = preceded(nom::bytes::complete::tag("^"), |src| {
            Self::field(src, false)
        });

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

    pub fn parse<'a>(
        src: &'a str,
        expected_stop: Option<&'_ str>,
    ) -> ParseResult<'a, MathList<Glyph>> {
        let mut builder = crate::mathlist::Builder::default();
        let mut src = src;

        loop {
            let (remaining, _) = Self::whitespace(src)?;
            if remaining.is_empty() {
                break;
            }
            if let Some(expected_stop) = expected_stop {
                if remaining.starts_with(expected_stop) {
                    break;
                }
            }

            let (remaining, atom) = Self::atom(remaining)?;
            builder.add_atom(atom);

            src = remaining;
        }

        let ml = builder.finish();
        Ok((src, ml))
    }
}

pub fn parse<G: crate::common::Glyph>(src: &str) -> Option<MathList<G>> {
    ParserImp::parse(src, None).ok().map(|r| r.1)
}
