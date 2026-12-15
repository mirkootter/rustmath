pub mod construction;
pub mod font_params;

pub use construction::Construction;

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Color {
    Normal,
    Error,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Family {
    Roman,
    Italic,
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum FontStyle {
    Display,
    Text,
    Script,
    SuperScript,
}

pub trait Glyph: Clone {
    fn height(&self) -> f32;
    fn depth(&self) -> f32;
    fn advance(&self) -> f32;
    fn italic_correction(&self) -> f32;

    fn set_advance(&mut self, advance: f32);
}

pub trait FontBackend {
    type Glyph: Glyph;

    fn get_font(&self, family: Family) -> &dyn Font<Self::Glyph>;
}

pub struct InkBounds {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub top: f32,
}

pub struct TextGlyph<G: Glyph> {
    pub glyph: G,
    pub color: Color,
    pub x: f32,
    pub y: f32,
}

pub struct TextRun<G: Glyph> {
    pub glyphs: Vec<TextGlyph<G>>,
    pub advance: f32,
}

pub trait Font<G: Glyph> {
    fn em_size(&self, size: f32, _style: FontStyle) -> f32 {
        size
    }

    fn get_fallback_glyph(&self, size: f32, style: FontStyle) -> G;
    fn get_glyph(&self, ch: char, size: f32, style: FontStyle) -> Option<G>;

    /// Shape a single line of text. Backends without a shaper can place individual glyphs.
    fn shape_text(&self, text: &str, size: f32, style: FontStyle) -> TextRun<G> {
        let mut run = TextRun {
            glyphs: Vec::new(),
            advance: 0.0,
        };
        for ch in text.chars() {
            let (glyph, color) = match self.get_glyph(ch, size, style) {
                Some(glyph) => (glyph, Color::Normal),
                None if ch.is_whitespace() => {
                    let width = self
                        .get_glyph('n', size, style)
                        .map_or(size / 4.0, |glyph| glyph.advance() / 2.0);
                    run.advance += width;
                    continue;
                }
                None => (self.get_fallback_glyph(size, style), Color::Error),
            };
            let x = run.advance;
            run.advance += glyph.advance();
            run.glyphs.push(TextGlyph {
                glyph,
                color,
                x,
                y: 0.0,
            });
        }
        run
    }

    /// Compatibility API for requesting a display variant with adjusted script metrics.
    /// Use `get_display_operator` when laying out the glyph and its scripts separately.
    fn get_larger_glyph(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        include_italic_correction: bool,
    ) -> Option<G>;

    /// Select a display operator without adjusting its advance or italic correction for side scripts.
    fn get_display_operator(&self, ch: char, size: f32, style: FontStyle) -> Option<G> {
        self.get_larger_glyph(ch, size, style, true)
    }

    fn get_glyph_minwidth(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        min_width: f32,
    ) -> Option<G>;
    fn get_widest_glyph(&self, _ch: char, _size: f32, _style: FontStyle) -> Option<G> {
        None
    }
    fn get_glyph_minheight(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        min_height: f32,
    ) -> Option<G>;
    fn get_tallest_glyph(&self, _ch: char, _size: f32, _style: FontStyle) -> Option<G> {
        None
    }
    fn get_glyph_hor_construction(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
    ) -> Option<Construction<G>>;
    fn get_glyph_vert_construction(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
    ) -> Option<Construction<G>>;

    fn glyph_ink_bounds(&self, glyph: &G, _size: f32, _style: FontStyle) -> InkBounds {
        InkBounds {
            left: 0.0,
            right: glyph.advance(),
            bottom: -glyph.depth(),
            top: glyph.height(),
        }
    }

    fn top_accent_attachment(&self, _glyph: &G, _size: f32, _style: FontStyle) -> Option<f32> {
        None
    }

    fn accent_base_height(&self, _size: f32, _style: FontStyle) -> Option<f32> {
        None
    }

    fn calculate_script_params(
        &self,
        size: f32,
        style: FontStyle,
        cramped: bool,
    ) -> font_params::ScriptParams;

    fn space_after_script(&self, _size: f32, _style: FontStyle) -> f32 {
        0.0
    }

    fn calculate_general_params(
        &self,
        size: f32,
        style: FontStyle,
        cramped: bool,
    ) -> font_params::GeneralParams;

    fn calculate_limit_params(&self, size: f32, _style: FontStyle) -> font_params::LimitParams {
        font_params::LimitParams {
            upper_gap_min: size * 0.20,
            upper_baseline_rise_min: size * 0.11,
            lower_gap_min: size * 0.17,
            lower_baseline_drop_min: size * 0.60,
        }
    }

    fn calculate_fraction_params(
        &self,
        size: f32,
        style: FontStyle,
        cramped: bool,
    ) -> font_params::FractionParams;

    fn calculate_radical_params(&self, size: f32, style: FontStyle) -> font_params::RadicalParams {
        let gap = if style == FontStyle::Display {
            0.15
        } else {
            0.05
        };
        font_params::RadicalParams {
            gap: size * gap,
            rule_thickness: size * 0.04,
            extra_ascender: size * 0.04,
            kern_before_degree: size * 0.28,
            kern_after_degree: -size * 0.55,
            degree_bottom_raise: 0.6,
        }
    }
}

pub trait Renderer {
    type FontBackend: FontBackend;

    fn render_glyph(
        &mut self,
        glyph: &<Self::FontBackend as FontBackend>::Glyph,
        x0: f32,
        y0: f32,
        color: Color,
    );

    fn render_box(&mut self, x0: f32, y0: f32, width: f32, height: f32);
}
