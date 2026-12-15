use super::{
    complete, delimited, make_recoverable_error, ErrorKind, ParseResult, Parser, ParserImp,
};
use crate::mathlist::{Atom, AtomType, Builder, Field, GridKind};

impl<G: crate::common::Glyph> ParserImp<G> {
    fn environment_name(src: &str) -> ParseResult<'_, &str> {
        let (src, ()) = Self::whitespace(src)?;
        delimited(complete::char('{'), complete::alpha1, complete::char('}')).parse(src)
    }

    pub(super) fn parse_grid<'a>(&self, src: &'a str) -> ParseResult<'a, (AtomType, Field<G>)> {
        use GridKind::*;

        let (mut src, name) = Self::environment_name(src)?;
        let kind = match name {
            "matrix" => Matrix(None),
            "pmatrix" => Matrix(Some(('(', ')'))),
            "bmatrix" => Matrix(Some(('[', ']'))),
            "Bmatrix" => Matrix(Some(('{', '}'))),
            "vmatrix" => Matrix(Some(('|', '|'))),
            "Vmatrix" => Matrix(Some(('‖', '‖'))),
            "aligned" => Aligned,
            _ => return make_recoverable_error(src, ErrorKind::InvalidEnvironment),
        };

        let mut rows = Vec::new();
        let mut row = Vec::new();
        loop {
            let (remaining, cell) = self.parse(src, &["&", "\\\\", "\\end", "}", "\\right"])?;
            let (remaining, ()) = Self::whitespace(remaining)?;
            if let Some(next) = remaining.strip_prefix('&') {
                row.push(cell);
                src = next;
            } else if let Some(next) = remaining.strip_prefix("\\\\") {
                row.push(cell);
                rows.push(std::mem::take(&mut row));
                src = next;
            } else {
                // A final row separator does not create an extra empty row.
                if !row.is_empty() || !cell.is_empty() {
                    row.push(cell);
                    rows.push(row);
                }
                let grid = Field::Grid { kind, rows };
                if Self::starts_with_token(remaining, "\\end") {
                    if let Ok((next, closing)) = Self::environment_name(&remaining["\\end".len()..])
                    {
                        if closing == name {
                            return Ok((next, (AtomType::Inner, grid)));
                        }
                    }
                }

                // Show a partial grid while editing. Leave a mismatched closer
                // for the outer parser rather than reparsing the whole grid.
                let mut partial = Builder::default();
                for nucleus in [Self::make_error_field(&["\\begin{", name, "}"]), grid] {
                    partial.add_atom(Atom {
                        atom_type: AtomType::Ord,
                        nucleus,
                        subscript: Field::Empty,
                        superscript: Field::Empty,
                    });
                }
                return Ok((
                    remaining,
                    (
                        AtomType::Inner,
                        Field::MathList(None, partial.finish(), None),
                    ),
                ));
            }
        }
    }
}
