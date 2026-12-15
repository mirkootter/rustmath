use super::Node;
use crate::common::{Color, Font, FontStyle, Glyph, InkBounds};

const RADICAL: char = '√';

impl<G: Glyph> Node<G> {
    pub(crate) fn with_radical(
        self,
        font: &dyn Font<G>,
        size: f32,
        style: FontStyle,
        degree: Option<Self>,
    ) -> Self {
        let params = font.calculate_radical_params(size, style);
        let radicand_height = self.height(false);
        let min_height = radicand_height + self.depth() + params.gap + params.rule_thickness;
        let (sign, ink) = Self::radical_sign(font, size, style, min_height);
        // TeX splits the extra clearance of an oversized variant above and
        // below the radicand instead of letting all of it hang below.
        let gap = params.gap + (ink.top - ink.bottom - min_height).max(0.0) / 2.0;
        let rule_top = radicand_height + gap + params.rule_thickness;
        // The top of the sign is the start of the overbar. The radicand
        // keeps its own baseline, even if the sign descends below it.
        let sign_y = rule_top - ink.top;
        let root_depth = self.depth().max(-ink.bottom - sign_y);
        let root_height = rule_top + params.extra_ascender;

        let mut children = Vec::new();
        if let Some(degree) = degree {
            let before = params.kern_before_degree.max(0.0);
            let after = params.kern_after_degree.max(-degree.advance(false));
            let degree_y = -root_depth
                + params.degree_bottom_raise * (root_height + root_depth)
                + degree.depth();
            children.extend([
                (0.0, Self::Glue(before)),
                (degree_y, degree),
                (0.0, Self::Glue(after)),
            ]);
        }

        let width = self.advance(false);
        let mut content = vec![(0.0, self), (0.0, Self::Glue(gap))];
        if width > 0.0 && params.rule_thickness > 0.0 {
            let join = (sign.advance(false) - ink.right).max(0.0);
            content.push((-join, Self::new_rule(width + join, params.rule_thickness)));
            content.push((0.0, Self::Glue(params.extra_ascender)));
        } else {
            content.push((
                0.0,
                Self::Glue(params.rule_thickness + params.extra_ascender),
            ));
        }
        children.push((sign_y, sign));
        children.push((0.0, Self::new_vbox(content)));
        Self::new_hbox(children)
    }

    fn radical_sign(
        font: &dyn Font<G>,
        size: f32,
        style: FontStyle,
        min_height: f32,
    ) -> (Self, InkBounds) {
        let glyph = font.get_glyph_minheight(RADICAL, size, style, min_height);
        if let Some(glyph) = glyph {
            let ink = font.glyph_ink_bounds(&glyph, size, style);
            return (
                Self::Glyph {
                    glyph,
                    color: Color::Normal,
                },
                ink,
            );
        }
        if let Some(construction) = font.get_glyph_vert_construction(RADICAL, size, style) {
            if construction.can_reach(min_height) {
                let (_, parts) = construction.construct(min_height);
                let mut children = Vec::new();
                let mut y = 0.0;
                let mut width = 0.0_f32;
                let mut ink = InkBounds {
                    left: 0.0,
                    right: 0.0,
                    bottom: 0.0,
                    top: 0.0,
                };
                // Parts run from the bottom to the top. Use FullAdvance and
                // connector overlaps rather than the parts' bounding heights.
                for (overlap, part) in parts {
                    y -= overlap;
                    let bounds = font.glyph_ink_bounds(&part.glyph, size, style);
                    let glyph_y = y - bounds.bottom;
                    ink.left = ink.left.min(bounds.left);
                    ink.right = ink.right.max(bounds.right);
                    ink.bottom = ink.bottom.min(y);
                    ink.top = ink.top.max(glyph_y + bounds.top);
                    width = width.max(part.glyph.advance());
                    children.push((
                        0.0,
                        glyph_y,
                        Self::Glyph {
                            glyph: part.glyph.clone(),
                            color: Color::Normal,
                        },
                    ));
                    y += part.size;
                }
                let sign = Self::Positioned {
                    children,
                    height: ink.top,
                    depth: -ink.bottom,
                    advance: width,
                    accent_attachment: width / 2.0,
                };
                return (sign, ink);
            }
        }
        let (glyph, color) = font
            .get_tallest_glyph(RADICAL, size, style)
            .or_else(|| font.get_glyph(RADICAL, size, style))
            .map_or_else(
                || (font.get_fallback_glyph(size, style), Color::Error),
                |glyph| (glyph, Color::Normal),
            );
        let ink = font.glyph_ink_bounds(&glyph, size, style);
        (Self::Glyph { glyph, color }, ink)
    }
}
