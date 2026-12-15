use super::Node;
use crate::common::{font_params::LimitParams, Glyph};

impl<G: Glyph> Node<G> {
    pub(crate) fn with_limits(
        self,
        lower: Option<Self>,
        upper: Option<Self>,
        italic_correction: f32,
        params: &LimitParams,
    ) -> Self {
        let center = self.advance(false) / 2.0;
        let mut height = self.height(false);
        let mut depth = self.depth();
        let mut children = vec![(0.0, 0.0, self)];

        if let Some(lower) = lower {
            let x = center - (lower.advance(false) + italic_correction) / 2.0;
            let drop = depth
                + params
                    .lower_baseline_drop_min
                    .max(params.lower_gap_min + lower.height(false));
            depth = depth.max(drop + lower.depth());
            children.push((x, -drop, lower));
        }
        if let Some(upper) = upper {
            let x = center - (upper.advance(false) - italic_correction) / 2.0;
            let rise = height
                + params
                    .upper_baseline_rise_min
                    .max(params.upper_gap_min + upper.depth());
            height = height.max(rise + upper.height(false));
            children.push((x, rise, upper));
        }

        let mut left = 0.0_f32;
        let mut right = 0.0_f32;
        for (x, _, child) in &children {
            left = left.min(*x);
            right = right.max(x + child.advance(false));
        }
        for (x, _, _) in &mut children {
            *x -= left;
        }

        Self::Positioned {
            children,
            height,
            depth,
            advance: right - left,
            accent_attachment: center - left,
        }
    }
}
