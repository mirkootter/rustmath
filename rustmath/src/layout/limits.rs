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
        let height = self.height(false);
        let depth = self.depth();
        let mut children = vec![(0.0, 0.0, self)];

        if let Some(lower) = lower {
            let x = center - (lower.advance(false) + italic_correction) / 2.0;
            let drop = depth
                + params
                    .lower_baseline_drop_min
                    .max(params.lower_gap_min + lower.height(false));
            children.push((x, -drop, lower));
        }
        if let Some(upper) = upper {
            let x = center - (upper.advance(false) - italic_correction) / 2.0;
            let rise = height
                + params
                    .upper_baseline_rise_min
                    .max(params.upper_gap_min + upper.depth());
            children.push((x, rise, upper));
        }

        Self::new_positioned(children, Some(center))
    }
}
