use super::Style;
use crate::{
    common::{Font, Glyph},
    layout::Node,
};

/// Keep the original pair for lines that break between its two endpoints.
pub(super) struct Pair<G: Glyph> {
    pub left: usize,
    pub right: usize,
    pub open: Node<G>,
    pub close: Node<G>,
}

pub(super) fn size_pairs<G: Glyph>(
    nodes: &mut [(f32, Node<G>)],
    fences: Vec<(usize, char)>,
    font: &dyn Font<G>,
    size: f32,
    style: Style,
) -> Vec<Pair<G>> {
    let axis = font
        .calculate_general_params(size, style.into(), style.is_cramped())
        .axis_height;
    let mut stack: Vec<(usize, char, char)> = Vec::new();
    let mut pairs = Vec::new();
    for (right, close) in fences {
        const MATCHES: [(char, char); 6] = [
            ('(', ')'),
            ('[', ']'),
            ('{', '}'),
            ('⟨', '⟩'),
            ('⌊', '⌋'),
            ('⌈', '⌉'),
        ];
        if let Some(&(_, expected)) = MATCHES.iter().find(|&&(ch, _)| ch == close) {
            stack.push((right, close, expected));
            continue;
        }
        if !MATCHES.iter().any(|&(_, ch)| ch == close) {
            continue;
        }
        let Some((left, open, expected)) = stack.pop() else {
            continue;
        };
        if close != expected {
            continue;
        }
        // Inner pairs have already been sized. Measure only the
        // enclosed boxes, symmetrically about the math axis.
        let radius = nodes[left + 1..right].iter().fold(0.0_f32, |r, (_, n)| {
            r.max(n.height(false) - axis).max(n.depth() + axis)
        });
        let natural = nodes[left].1.height(false) + nodes[left].1.depth();
        // Ignore small optical differences between normal glyphs.
        let target = 2.0 * radius;
        if target <= natural * 1.05 {
            continue;
        }
        let stretch = |i: usize, ch| {
            let Node::Glyph { color, .. } = &nodes[i].1 else {
                return None;
            };
            Node::new_extended_glyph_vert(font, ch, target, size, style.into(), *color)
        };
        if let (Some(l), Some(r)) = (stretch(left, open), stretch(right, close)) {
            pairs.push(Pair {
                left,
                right,
                open: std::mem::replace(&mut nodes[left].1, l),
                close: std::mem::replace(&mut nodes[right].1, r),
            });
        }
    }
    pairs
}
