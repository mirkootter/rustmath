use super::Node;
use crate::common::{Color, Font, FontStyle, Glyph, InkBounds};
use crate::mathlist::AccentKind;

impl<G: Glyph> Node<G> {
    fn top_attachment(&self, font: &dyn Font<G>, size: f32, style: FontStyle) -> Option<f32> {
        match self {
            Self::Glyph { glyph, .. } => font.top_accent_attachment(glyph, size, style),
            Self::Positioned {
                accent_attachment, ..
            } => Some(*accent_attachment),
            Self::HBox { children, .. } => match children.as_slice() {
                [(_, child)] => child.top_attachment(font, size, style),
                _ => None,
            },
            _ => None,
        }
    }

    // Combining glyphs can have zero advance, negative x bearings, or ink
    // entirely above or below the baseline. Their layout box loses that detail.
    fn mark_ink(&self, font: &dyn Font<G>, size: f32, style: FontStyle) -> InkBounds {
        if let Self::Glyph { glyph, .. } = self {
            return font.glyph_ink_bounds(glyph, size, style);
        }

        let mut bounds = InkBounds {
            left: 0.0,
            right: self.advance(false),
            bottom: 0.0,
            top: 0.0,
        };
        if let Self::HBox { children, .. } = self {
            bounds.bottom = f32::INFINITY;
            bounds.top = f32::NEG_INFINITY;
            // A horizontal MATH assembly has glyphs separated by overlap glue.
            let mut x = 0.0;
            for (y, child) in children {
                if let Self::Glyph { glyph, .. } = child {
                    let ink = font.glyph_ink_bounds(glyph, size, style);
                    bounds.left = bounds.left.min(x + ink.left);
                    bounds.right = bounds.right.max(x + ink.right);
                    bounds.bottom = bounds.bottom.min(y + ink.bottom);
                    bounds.top = bounds.top.max(y + ink.top);
                }
                x += child.advance(false);
            }
            if bounds.bottom.is_finite() {
                return bounds;
            }
        }
        bounds.bottom = -self.depth();
        bounds.top = self.height(false);
        bounds
    }

    pub(crate) fn with_accent(
        self,
        font: &dyn Font<G>,
        size: f32,
        style: FontStyle,
        accent: (char, AccentKind),
        annotation: Option<Self>,
    ) -> Self {
        use AccentKind::*;

        let (ch, kind) = accent;
        let base_width = self.advance(false);
        let base_top = self.height(false);
        let base_bottom = -self.depth();
        let center = base_width / 2.0;
        let base_attachment = self.top_attachment(font, size, style).unwrap_or(center);
        let mark = if matches!(
            kind,
            WideAbove | WideBelow | OverDecoration | UnderDecoration
        ) {
            Self::new_extended_glyph_hor(font, ch, base_width, size, style, Color::Normal)
        } else {
            None
        };
        let mark = mark.unwrap_or_else(|| match font.get_glyph(ch, size, style) {
            Some(glyph) => Self::Glyph {
                glyph,
                color: Color::Normal,
            },
            None => Self::Glyph {
                glyph: font.get_fallback_glyph(size, style),
                color: Color::Error,
            },
        });

        let ink = mark.mark_ink(font, size, style);
        let mark_center = (ink.left + ink.right) / 2.0;
        let mark_x = match kind {
            Above => {
                base_attachment
                    - mark
                        .top_attachment(font, size, style)
                        .unwrap_or(mark_center)
            }
            _ => center - mark_center,
        };

        let gap = size / 18.0;
        let mark_y = match kind {
            Above | WideAbove => {
                let raise = font
                    .accent_base_height(size, style)
                    .map_or(0.0, |height| (base_top - height).max(0.0));
                raise.max(base_top + gap - ink.bottom)
            }
            Below | WideBelow => (base_bottom - gap - ink.top).min(0.0),
            Overlay => {
                let axis = font
                    .calculate_general_params(size, style, false)
                    .axis_height;
                axis - (ink.top + ink.bottom) / 2.0
            }
            OverDecoration => base_top + gap - ink.bottom,
            UnderDecoration => base_bottom - gap - ink.top,
        };

        let mut left = 0.0_f32.min(mark_x + ink.left);
        let mut right = base_width.max(mark_x + ink.right);
        let mut top = base_top.max(mark_y + ink.top);
        let mut bottom = base_bottom.min(mark_y + ink.bottom);
        let mut children = vec![(0.0, 0.0, self), (mark_x, mark_y, mark)];

        if let Some(label) = annotation {
            let label_width = label.advance(false);
            let label_x = center - label_width / 2.0;
            let label_y = match kind {
                UnderDecoration => mark_y + ink.bottom - gap - label.height(false),
                _ => mark_y + ink.top + gap + label.depth(),
            };
            left = left.min(label_x);
            right = right.max(label_x + label_width);
            top = top.max(label_y + label.height(false));
            bottom = bottom.min(label_y - label.depth());
            children.push((label_x, label_y, label));
        }

        for (x, _, _) in &mut children {
            *x -= left;
        }
        Self::Positioned {
            children,
            height: top,
            depth: -bottom,
            advance: right - left,
            accent_attachment: base_attachment - left,
        }
    }
}
