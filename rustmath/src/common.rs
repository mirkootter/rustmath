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

pub trait Font<G: Glyph> {
    fn get_fallback_glyph(&self, size: f32, style: FontStyle) -> G;
    fn get_glyph(&self, ch: char, size: f32, style: FontStyle) -> Option<G>;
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
