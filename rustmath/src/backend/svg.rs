use super::opentype;
use crate::common::Color;
use crate::mathlist::{LineBreakOptions, MathList, MeasuredMath, Style};

mod svg_core;
mod xml;

#[derive(Clone)]
pub struct SvgRenderer {
    image: svg_core::Image,
}

impl opentype::OpenTypeRenderer for SvgRenderer {
    type Path = String;
    type OutlineBuilder = svg_core::OutlineBuilder;

    type Image = svg_core::Image;

    fn new(width: f32, height: f32) -> Self {
        let image = svg_core::Image::new(width, height);
        Self { image }
    }

    fn render_path(&mut self, x0: f32, y0: f32, path: &Self::Path, color: Color) {
        self.image.draw_path(x0, y0, path.clone(), color);
    }

    fn render_box(&mut self, x0: f32, y0: f32, width: f32, height: f32) {
        self.image.draw_rect(x0, y0, width, height);
    }

    fn finish(self) -> Self::Image {
        self.image
    }
}

pub use xml::parse_metadata;

/// Logical dimensions in em, relative to the surrounding CSS font size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InlineMetrics {
    /// Horizontal advance, excluding any italic overhang.
    pub width: f32,
    /// Distance above the baseline.
    pub height: f32,
    /// Distance below the baseline.
    pub depth: f32,
}

/// A transparent SVG fragment ready to insert directly into an HTML line.
#[derive(Clone, Debug)]
pub struct InlineSvg {
    pub svg: String,
    pub metrics: InlineMetrics,
}

// Keep the viewBox in font units; the browser scales it with the text.
const EM: f32 = 1000.0;

/// Width-independent SVG metrics and outlines, reusable across resizes.
pub struct InlineFormula(MeasuredMath<opentype::Glyph<SvgRenderer>>);

impl opentype::FontBackend<'_, SvgRenderer> {
    /// Render a math list without padding. Set CSS `font-size` and `color` on
    /// the parent element to control sizing and foreground color. `style`
    /// controls mathematical layout (e.g. stacked limits), not CSS display.
    ///
    /// ```
    /// # #[cfg(feature = "embedded-font")] {
    /// use rustmath::{backend::{opentype::FontBackend, svg::SvgRenderer}, mathlist::Style, Math};
    /// let font = FontBackend::<SvgRenderer>::default();
    /// let x = Math::from('x').superscript('2');
    /// let inline = font.render_inline(x.to_math_list(), Style::Text);
    /// assert!(inline.metrics.width > 0.0);
    /// # }
    /// ```
    pub fn render_inline(
        &self,
        list: MathList<opentype::Glyph<SvgRenderer>>,
        style: Style,
    ) -> InlineSvg {
        self.draw_inline(list.translate(self, EM, style))
    }

    /// Prepare an expression once, then call `render_wrapped` at each width.
    pub fn measure_inline(
        &self,
        list: MathList<opentype::Glyph<SvgRenderer>>,
        style: Style,
    ) -> InlineFormula {
        InlineFormula(list.measure(self, EM, style))
    }

    /// Render one responsive SVG aligned to the first line's baseline.
    pub fn render_wrapped(&self, formula: &InlineFormula, options: LineBreakOptions) -> InlineSvg {
        self.draw_inline(formula.0.layout(options))
    }

    fn draw_inline(&self, node: crate::layout::Node<opentype::Glyph<SvgRenderer>>) -> InlineSvg {
        use opentype::OpenTypeRenderer;
        let width = node.advance(false).max(0.0);
        let height = node.height(false);
        let depth = node.depth();
        let metrics = InlineMetrics {
            width: width / EM,
            height: height / EM,
            depth: depth / EM,
        };
        let mut canvas = SvgRenderer::new(width, height + depth);
        node.render(&mut opentype::Renderer::new(&mut canvas, self), 0.0, depth);
        let mut svg = String::new();
        canvas.finish().write_inline(&metrics, &mut svg).unwrap();
        InlineSvg { svg, metrics }
    }
}
