use super::AtomType;
use crate::{common::Glyph, layout::Node};

/// Width and spacing in em. An indivisible run wider than `max_width` is
/// allowed to overflow rather than being clipped or scaled down.
#[derive(Clone, Copy, Debug)]
pub struct LineBreakOptions {
    pub max_width: f32,
    pub continuation_indent: f32,
    pub line_gap: f32,
}

impl LineBreakOptions {
    pub fn new(max_width: f32) -> Self {
        Self {
            max_width,
            continuation_indent: 1.5,
            line_gap: 0.4,
        }
    }
}

// A break skips only the automatically inserted inter-atom glue. Explicit
// spaces and the original (already normalized) binary spacing are retained.
#[derive(Clone, Copy, Default)]
struct Break {
    end: usize,
    resume: usize,
    penalty: f32,
}

#[derive(Default)]
pub(super) struct Breaks {
    points: Vec<Break>,
    depth: usize,
    after_separator: Option<f32>,
}

impl Breaks {
    pub(super) fn visit(
        &mut self,
        end: usize,
        resume: usize,
        previous: Option<&AtomType>,
        class: &AtomType,
        symbol: Option<char>,
        hint: Option<u16>,
    ) {
        use AtomType::*;
        let penalty = match (previous, class, symbol) {
            (None | Some(Open | Bin | Rel), _, _) | (_, Close | Punct, _) => None,
            (_, Rel, Some('→' | '⇒' | '⟹')) => Some(0.0),
            (_, Rel, Some('↔' | '⇔' | '⟺')) => Some(10.0),
            (_, Bin, Some('∧' | '∨')) => Some(30.0),
            (_, Rel, Some('=' | '≡')) => Some(50.0),
            (_, Rel, _) => Some(80.0),
            (_, Bin, Some('+' | '−')) => Some(150.0),
            (_, Bin, _) => Some(300.0),
            _ => self.after_separator,
        };
        if let Some(penalty) = hint
            .map(f32::from)
            .or_else(|| penalty.map(|p| p + 90.0 * self.depth as f32))
        {
            self.points.push(Break {
                end,
                resume,
                penalty,
            });
        }
        self.after_separator = match symbol {
            Some(',' | ';') => Some(220.0),
            Some('.') => Some(110.0),
            _ => None,
        };
        match class {
            Open => self.depth += 1,
            Close => self.depth = self.depth.saturating_sub(1),
            _ => {}
        }
    }
}

/// A measured outer math list. Reflow only recomposes boxes; it never
/// reshapes text, looks up glyphs or recomputes scripts and limits.
pub struct MeasuredMath<G: Glyph> {
    nodes: Vec<(f32, Node<G>)>,
    breaks: Vec<Break>,
    em: f32,
    pairs: Vec<super::fences::Pair<G>>,
}

impl<G: Glyph> MeasuredMath<G> {
    pub(super) fn new(
        nodes: Vec<(f32, Node<G>)>,
        breaks: Breaks,
        em: f32,
        pairs: Vec<super::fences::Pair<G>>,
    ) -> Self {
        Self {
            nodes,
            breaks: breaks.points,
            em,
            pairs,
        }
    }

    pub(super) fn single_line(self) -> Node<G> {
        Node::new_hbox(self.nodes)
    }

    /// Compose lines with the first baseline at zero and continuation lines
    /// below it. A nonpositive or nonfinite width disables wrapping.
    pub fn layout(&self, options: LineBreakOptions) -> Node<G> {
        let width = options.max_width * self.em;
        if self.breaks.is_empty() || !width.is_finite() || width <= 0.0 {
            return Node::new_hbox(self.nodes.clone());
        }
        let mut advances = Vec::with_capacity(self.nodes.len() + 1);
        advances.push(0.0);
        let mut total = 0.0;
        let mut monotone = true;
        for (_, node) in &self.nodes {
            let advance = node.advance(false);
            monotone &= advance >= 0.0;
            total += advance;
            advances.push(total);
        }
        if total <= width {
            return Node::new_hbox(self.nodes.clone());
        }

        let mut points = Vec::with_capacity(self.breaks.len() + 2);
        points.push(Break::default());
        points.extend_from_slice(&self.breaks);
        points.push(Break {
            end: self.nodes.len(),
            resume: self.nodes.len(),
            penalty: 0.0,
        });
        let last = points.len() - 1;
        let indent = (options.continuation_indent.max(0.0) * self.em).min(width / 4.0);
        let offset = |i: usize| {
            if i == 0 {
                return 0.0;
            }
            // Reduce indentation before allowing a single long run to overflow.
            let run = advances[points[i + 1].end] - advances[points[i].resume];
            indent.min((width - run).max(0.0))
        };
        // Minimum total demerits to reach each break. A line costs 100,
        // plus its break penalty and squared relative slack. The final line
        // may be short. Only an indivisible run may exceed the measure.
        let mut costs = vec![f32::INFINITY; points.len()];
        let mut prev = vec![0; points.len()];
        costs[0] = 0.0;
        for j in 1..=last {
            for i in (0..j).rev() {
                let natural = advances[points[j].end] - advances[points[i].resume];
                if monotone && natural > width && i + 1 != j {
                    break;
                }
                let used = natural + offset(i);
                if used > width && i + 1 != j {
                    continue;
                }
                let slack = if j == last {
                    0.0
                } else {
                    (1.0 - used / width).max(0.0)
                };
                let cost = costs[i] + 100.0 + points[j].penalty + 400.0 * slack * slack;
                if cost < costs[j] {
                    costs[j] = cost;
                    prev[j] = i;
                }
            }
        }

        let mut lines = Vec::new();
        let mut j = last;
        while j > 0 {
            let i = prev[j];
            // Widths were reserved for the full-size pair. If a break
            // separates the endpoints, restore their ordinary glyphs.
            let range = points[i].resume..points[j].end;
            let mut nodes = self.nodes[range.clone()].to_vec();
            for pair in &self.pairs {
                if range.contains(&pair.left) && pair.right >= range.end {
                    nodes[pair.left - range.start].1 = pair.open.clone();
                }
                if range.contains(&pair.right) && pair.left < range.start {
                    nodes[pair.right - range.start].1 = pair.close.clone();
                }
            }
            let line = Node::new_hbox(nodes);
            lines.push((offset(i), 0.0, line));
            j = i;
        }
        lines.reverse();
        let mut bottom = 0.0;
        for (i, (_, baseline, line)) in lines.iter_mut().enumerate() {
            if i > 0 {
                *baseline = bottom - options.line_gap.max(0.0) * self.em - line.height(false);
            }
            bottom = *baseline - line.depth();
        }
        Node::new_positioned(lines, None)
    }
}
