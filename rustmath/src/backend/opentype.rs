// Reexport ttf_parser
pub use ttf_parser;

use crate::common::{
    self, construction::ConstructionPart, Color, Construction, FontStyle, InkBounds, TextGlyph,
    TextRun,
};
use ttf_parser::{Face, GlyphId};

pub trait OutlineBuilder<Path>: ttf_parser::OutlineBuilder + Default {
    fn finish(self, scale: f32) -> Path;
}

pub trait OpenTypeRenderer: Clone {
    type Path: Clone;
    type OutlineBuilder: OutlineBuilder<Self::Path>;
    type Image;

    fn new(width: f32, height: f32) -> Self;
    fn render_path(&mut self, x0: f32, y0: f32, path: &Self::Path, color: crate::common::Color);
    fn render_box(&mut self, x0: f32, y0: f32, width: f32, height: f32);

    fn finish(self) -> Self::Image;
}

#[derive(Clone)]
pub struct Glyph<R: OpenTypeRenderer> {
    pub id: GlyphId,
    pub height: f32,
    pub depth: f32,
    pub advance: f32,
    pub italic_correction: f32,
    pub path: R::Path,
}

impl<R: OpenTypeRenderer> common::Glyph for Glyph<R> {
    fn height(&self) -> f32 {
        self.height
    }

    fn depth(&self) -> f32 {
        self.depth
    }

    fn advance(&self) -> f32 {
        self.advance
    }

    fn italic_correction(&self) -> f32 {
        self.italic_correction
    }

    fn set_advance(&mut self, advance: f32) {
        self.advance = advance;
    }
}

impl<R: OpenTypeRenderer> Glyph<R> {
    fn get_italic_correction(f: &Face, id: ttf_parser::GlyphId, scale: f32) -> Option<f32> {
        let value = f
            .tables()
            .math?
            .glyph_info?
            .italic_corrections?
            .get(id)?
            .value;
        Some(value as f32 * scale)
    }

    fn new_from_id(f: &Face, id: ttf_parser::GlyphId, size: f32) -> Option<Self> {
        let scale = size / 1000.0;

        let advance = f.glyph_hor_advance(id)? as f32 * scale;

        let mut outline_builder = R::OutlineBuilder::default();
        let bounds = f.outline_glyph(id, &mut outline_builder)?;
        let path = outline_builder.finish(scale);

        let italic_correction = Self::get_italic_correction(f, id, scale).unwrap_or(0.0);

        Some(Glyph {
            id,
            height: bounds.y_max.max(0) as f32 * scale,
            depth: (-bounds.y_min).max(0) as f32 * scale,
            advance,
            italic_correction,
            path,
        })
    }

    fn new(f: &Face, ch: char, size: f32) -> Option<Self> {
        let id = f.glyph_index(ch)?;
        Self::new_from_id(f, id, size)
    }
}

struct Font<'a, R: OpenTypeRenderer> {
    face: ttf_parser::Face<'a>,
    _phantom: std::marker::PhantomData<R>,
}

impl<'a, R: OpenTypeRenderer> Font<'a, R> {
    fn size_for_style(&self, size: f32, style: FontStyle) -> f32 {
        match style {
            FontStyle::Display | FontStyle::Text => size,
            FontStyle::Script => {
                size * (self
                    .face
                    .tables()
                    .math
                    .unwrap()
                    .constants
                    .unwrap()
                    .script_percent_scale_down() as f32
                    / 100.0)
            }
            FontStyle::SuperScript => {
                size * (self
                    .face
                    .tables()
                    .math
                    .unwrap()
                    .constants
                    .unwrap()
                    .script_script_percent_scale_down() as f32
                    / 100.0)
            }
        }
    }

    fn get_glyph_minsize(
        &self,
        construction: ttf_parser::math::GlyphConstruction<'a>,
        size: f32,
        min_size: f32,
    ) -> Option<Glyph<R>> {
        let min_size = (min_size * 1000.0 / size - 1e-3).round() as u16;
        for variant in construction.variants {
            if variant.advance_measurement >= min_size {
                return Glyph::new_from_id(&self.face, variant.variant_glyph, size);
            }
        }

        None
    }

    fn horizontal_construction(&self, ch: char) -> Option<ttf_parser::math::GlyphConstruction<'a>> {
        let glyph_id = self.face.glyph_index(ch)?;
        self.face
            .tables()
            .math?
            .variants?
            .horizontal_constructions
            .get(glyph_id)
    }

    fn vertical_construction(&self, ch: char) -> Option<ttf_parser::math::GlyphConstruction<'a>> {
        let glyph_id = self.face.glyph_index(ch)?;
        self.face
            .tables()
            .math?
            .variants?
            .vertical_constructions
            .get(glyph_id)
    }

    fn get_glyph_construction(
        &self,
        min_overlap: f32,
        assembly: ttf_parser::math::GlyphAssembly<'a>,
        size: f32,
    ) -> Construction<Glyph<R>> {
        let scale = size / 1000.0;
        let parts = assembly
            .parts
            .into_iter()
            .map(|part| ConstructionPart {
                glyph: Glyph::new_from_id(&self.face, part.glyph_id, size).unwrap(),
                size: scale * part.full_advance as f32,
                max_start_overlap: scale * part.start_connector_length as f32,
                max_end_overlap: scale * part.end_connector_length as f32,
                is_extender: part.part_flags.extender(),
            })
            .collect();
        Construction { min_overlap, parts }
    }
}

impl<'a, R: OpenTypeRenderer> common::Font<Glyph<R>> for Font<'a, R> {
    fn em_size(&self, size: f32, style: FontStyle) -> f32 {
        self.size_for_style(size, style)
    }

    fn get_glyph(&self, ch: char, size: f32, style: FontStyle) -> Option<Glyph<R>> {
        Glyph::new(&self.face, ch, self.size_for_style(size, style))
    }

    fn shape_text(&self, text: &str, size: f32, style: FontStyle) -> TextRun<Glyph<R>> {
        let face = rustybuzz::Face::from_face(self.face.clone());
        let mut buffer = rustybuzz::UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let shaped = rustybuzz::shape(&face, &[], buffer);
        let glyph_size = self.size_for_style(size, style);
        let scale = glyph_size / 1000.0;
        let mut run = TextRun {
            glyphs: Vec::new(),
            advance: 0.0,
        };
        let mut y = 0.0;

        for (info, pos) in shaped.glyph_infos().iter().zip(shaped.glyph_positions()) {
            let (glyph, color) = if info.glyph_id == 0 {
                (Some(self.get_fallback_glyph(size, style)), Color::Error)
            } else {
                let id = GlyphId(info.glyph_id as u16);
                (
                    Glyph::new_from_id(&self.face, id, glyph_size),
                    Color::Normal,
                )
            };
            // Spaces contribute to the advance even though they have no outline.
            if let Some(glyph) = glyph {
                run.glyphs.push(TextGlyph {
                    glyph,
                    color,
                    x: run.advance + pos.x_offset as f32 * scale,
                    y: y + pos.y_offset as f32 * scale,
                });
            }
            run.advance += pos.x_advance as f32 * scale;
            y += pos.y_advance as f32 * scale;
        }
        run
    }

    fn get_larger_glyph(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        include_italic_correction: bool,
    ) -> Option<Glyph<R>> {
        let mut glyph = self.get_display_operator(ch, size, style)?;

        // Preserve the legacy API for external callers. The layout engine
        // uses get_display_operator and positions scripts independently.
        if include_italic_correction {
            glyph.italic_correction = 0.0;
        } else {
            glyph.advance -= glyph.italic_correction;
        }

        Some(glyph)
    }

    fn get_display_operator(&self, ch: char, size: f32, style: FontStyle) -> Option<Glyph<R>> {
        // TODO: Choose the smallest variant that satisfies display_operator_min_height.
        let variant = self.vertical_construction(ch)?.variants.get(1)?;
        Glyph::new_from_id(
            &self.face,
            variant.variant_glyph,
            self.size_for_style(size, style),
        )
    }

    fn get_glyph_minwidth(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        min_width: f32,
    ) -> Option<Glyph<R>> {
        let construction = self.horizontal_construction(ch)?;
        let size = self.size_for_style(size, style);
        self.get_glyph_minsize(construction, size, min_width)
    }

    fn get_widest_glyph(&self, ch: char, size: f32, style: FontStyle) -> Option<Glyph<R>> {
        let variant = self
            .horizontal_construction(ch)?
            .variants
            .into_iter()
            .max_by_key(|variant| variant.advance_measurement)?;
        Glyph::new_from_id(
            &self.face,
            variant.variant_glyph,
            self.size_for_style(size, style),
        )
    }

    fn get_glyph_minheight(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
        min_height: f32,
    ) -> Option<Glyph<R>> {
        let construction = self.vertical_construction(ch)?;
        let size = self.size_for_style(size, style);
        self.get_glyph_minsize(construction, size, min_height)
    }

    fn get_tallest_glyph(&self, ch: char, size: f32, style: FontStyle) -> Option<Glyph<R>> {
        let variant = self
            .vertical_construction(ch)?
            .variants
            .into_iter()
            .max_by_key(|variant| variant.advance_measurement)?;
        Glyph::new_from_id(
            &self.face,
            variant.variant_glyph,
            self.size_for_style(size, style),
        )
    }

    fn get_glyph_hor_construction(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
    ) -> Option<common::Construction<Glyph<R>>> {
        let variants = self.face.tables().math?.variants?;
        let min_overlap = variants.min_connector_overlap;
        let assembly = self.horizontal_construction(ch)?.assembly?;
        let size = self.size_for_style(size, style);
        let scale = size / 1000.0;
        let mut construction =
            self.get_glyph_construction(min_overlap as f32 * scale, assembly, size);
        for part in &mut construction.parts {
            part.glyph.advance = part.size;
        }
        Some(construction)
    }

    fn get_glyph_vert_construction(
        &self,
        ch: char,
        size: f32,
        style: FontStyle,
    ) -> Option<common::Construction<Glyph<R>>> {
        let glyph_id = self.face.glyph_index(ch)?;
        let variants = self.face.tables().math?.variants?;
        let min_overlap = variants.min_connector_overlap;
        let construction = variants.vertical_constructions.get(glyph_id)?;
        let size = self.size_for_style(size, style);
        let scale = size / 1000.0;
        Some(self.get_glyph_construction(min_overlap as f32 * scale, construction.assembly?, size))
    }

    fn glyph_ink_bounds(&self, glyph: &Glyph<R>, size: f32, style: FontStyle) -> InkBounds {
        let scale = self.size_for_style(size, style) / 1000.0;
        if let Some(bounds) = self.face.glyph_bounding_box(glyph.id) {
            InkBounds {
                left: f32::from(bounds.x_min) * scale,
                right: f32::from(bounds.x_max) * scale,
                bottom: f32::from(bounds.y_min) * scale,
                top: f32::from(bounds.y_max) * scale,
            }
        } else {
            InkBounds {
                left: 0.0,
                right: glyph.advance,
                bottom: -glyph.depth,
                top: glyph.height,
            }
        }
    }

    fn top_accent_attachment(&self, glyph: &Glyph<R>, size: f32, style: FontStyle) -> Option<f32> {
        let attachment = self
            .face
            .tables()
            .math?
            .glyph_info?
            .top_accent_attachments?
            .get(glyph.id)?;
        Some(f32::from(attachment.value) * self.size_for_style(size, style) / 1000.0)
    }

    fn accent_base_height(&self, size: f32, style: FontStyle) -> Option<f32> {
        let constants = self.face.tables().math?.constants?;
        Some(
            f32::from(constants.accent_base_height().value) * self.size_for_style(size, style)
                / 1000.0,
        )
    }

    fn calculate_script_params(
        &self,
        size: f32,
        style: FontStyle,
        cramped: bool,
    ) -> common::font_params::ScriptParams {
        let constants = self.face.tables().math.unwrap().constants.unwrap();

        let glyph_size = self.size_for_style(size, style);
        let scale = |v: &ttf_parser::math::MathValue| v.value as f32 * glyph_size / 1000.0;

        let subscript = common::font_params::SubScriptParams {
            shift_down: scale(&constants.subscript_shift_down()),
            top_max: scale(&constants.subscript_top_max()),
            baseline_drop_min: scale(&constants.subscript_baseline_drop_min()),
        };

        let superscript = common::font_params::SuperScriptParams {
            shift_up: match cramped {
                true => scale(&constants.superscript_shift_up_cramped()),
                false => scale(&constants.superscript_shift_up()),
            },
            bottom_min: scale(&constants.superscript_bottom_min()),
            baseline_drop_max: scale(&constants.superscript_baseline_drop_max()),
        };

        common::font_params::ScriptParams {
            subscript,
            superscript,
            sub_super_gap_min: scale(&constants.sub_superscript_gap_min()),
            super_bottom_max_with_subscript: scale(
                &constants.superscript_bottom_max_with_subscript(),
            ),
        }
    }

    fn calculate_general_params(
        &self,
        size: f32,
        style: FontStyle,
        _cramped: bool,
    ) -> common::font_params::GeneralParams {
        let constants = self.face.tables().math.unwrap().constants.unwrap();

        let glyph_size = self.size_for_style(size, style);
        let scale = |v: &ttf_parser::math::MathValue| v.value as f32 * glyph_size / 1000.0;

        common::font_params::GeneralParams {
            axis_height: scale(&constants.axis_height()),
        }
    }

    fn space_after_script(&self, size: f32, style: FontStyle) -> f32 {
        let constants = self.face.tables().math.unwrap().constants.unwrap();
        let scale = self.size_for_style(size, style) / 1000.0;
        f32::from(constants.space_after_script().value) * scale
    }

    fn calculate_limit_params(
        &self,
        size: f32,
        style: FontStyle,
    ) -> common::font_params::LimitParams {
        let constants = self.face.tables().math.unwrap().constants.unwrap();
        let scale = self.size_for_style(size, style) / 1000.0;
        common::font_params::LimitParams {
            upper_gap_min: f32::from(constants.upper_limit_gap_min().value) * scale,
            upper_baseline_rise_min: f32::from(constants.upper_limit_baseline_rise_min().value)
                * scale,
            lower_gap_min: f32::from(constants.lower_limit_gap_min().value) * scale,
            lower_baseline_drop_min: f32::from(constants.lower_limit_baseline_drop_min().value)
                * scale,
        }
    }

    fn calculate_fraction_params(
        &self,
        size: f32,
        style: FontStyle,
        _cramped: bool,
    ) -> common::font_params::FractionParams {
        let constants = self.face.tables().math.unwrap().constants.unwrap();

        let glyph_size = self.size_for_style(size, style);
        let scale = |v: &ttf_parser::math::MathValue| v.value as f32 * glyph_size / 1000.0;

        let (numerator, denominator) = match style {
            FontStyle::Display => {
                let numerator = common::font_params::FractionPartParams {
                    shift: scale(&constants.fraction_numerator_display_style_shift_up()),
                    gap_min: scale(&constants.fraction_num_display_style_gap_min()),
                };
                let denominator = common::font_params::FractionPartParams {
                    shift: scale(&constants.fraction_denominator_display_style_shift_down()),
                    gap_min: scale(&constants.fraction_denom_display_style_gap_min()),
                };

                (numerator, denominator)
            }
            _ => {
                let numerator = common::font_params::FractionPartParams {
                    shift: scale(&constants.fraction_numerator_shift_up()),
                    gap_min: scale(&constants.fraction_numerator_gap_min()),
                };
                let denominator = common::font_params::FractionPartParams {
                    shift: scale(&constants.fraction_denominator_shift_down()),
                    gap_min: scale(&constants.fraction_denominator_gap_min()),
                };

                (numerator, denominator)
            }
        };

        common::font_params::FractionParams {
            numerator,
            denominator,
            rule_thickness: scale(&constants.fraction_rule_thickness()),
        }
    }

    fn calculate_radical_params(
        &self,
        size: f32,
        style: FontStyle,
    ) -> common::font_params::RadicalParams {
        let constants = self.face.tables().math.unwrap().constants.unwrap();
        let scale = self.size_for_style(size, style) / 1000.0;
        let gap = if style == FontStyle::Display {
            constants.radical_display_style_vertical_gap()
        } else {
            constants.radical_vertical_gap()
        };
        common::font_params::RadicalParams {
            gap: f32::from(gap.value) * scale,
            rule_thickness: f32::from(constants.radical_rule_thickness().value) * scale,
            extra_ascender: f32::from(constants.radical_extra_ascender().value) * scale,
            kern_before_degree: f32::from(constants.radical_kern_before_degree().value) * scale,
            kern_after_degree: f32::from(constants.radical_kern_after_degree().value) * scale,
            degree_bottom_raise: f32::from(constants.radical_degree_bottom_raise_percent()) / 100.0,
        }
    }

    fn get_fallback_glyph(&self, size: f32, style: FontStyle) -> Glyph<R> {
        // TODO: Better character?
        Self::get_glyph(self, '?', size, style).unwrap()
    }
}

pub struct FontBackend<'a, R: OpenTypeRenderer> {
    font: Font<'a, R>,
}

impl<'a, R: OpenTypeRenderer> common::FontBackend for FontBackend<'a, R> {
    type Glyph = Glyph<R>;

    fn get_font(&self, _family: common::Family) -> &dyn common::Font<Self::Glyph> {
        &self.font
    }
}

impl<'a, R: OpenTypeRenderer> FontBackend<'a, R> {
    pub fn new_from_font_data(data: &'a [u8]) -> Option<Self> {
        let face = ttf_parser::Face::parse(data, 0).ok()?;
        let font = Font {
            face,
            _phantom: Default::default(),
        };
        Some(Self { font })
    }
}

#[cfg(feature = "embedded-font")]
impl<R: OpenTypeRenderer> Default for FontBackend<'static, R> {
    fn default() -> Self {
        Self::new_from_font_data(include_bytes!("../../data/NewCMMath-Regular.otf")).unwrap()
    }
}

pub struct Renderer<'a, R: OpenTypeRenderer, FB> {
    renderer: &'a mut R,
    backend: FB,
}

impl<'a, R: OpenTypeRenderer, FB> Renderer<'a, R, FB> {
    pub fn new(renderer: &'a mut R, backend: FB) -> Self {
        Renderer { renderer, backend }
    }

    pub fn font_backend(&self) -> &FB {
        &self.backend
    }
}

impl<'a, R: OpenTypeRenderer, FB: std::borrow::Borrow<FontBackend<'a, R>>> common::Renderer
    for Renderer<'a, R, FB>
{
    type FontBackend = FontBackend<'static, R>;

    fn render_glyph(
        &mut self,
        glyph: &<Self::FontBackend as common::FontBackend>::Glyph,
        x0: f32,
        y0: f32,
        color: Color,
    ) {
        self.renderer.render_path(x0, y0, &glyph.path, color);
    }

    fn render_box(&mut self, x0: f32, y0: f32, width: f32, height: f32) {
        self.renderer.render_box(x0, y0, width, height);
    }
}
