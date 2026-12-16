use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    mathlist::Style,
    parser, Math,
};

#[test]
fn inline_svg_aligns_the_baseline_and_scales_like_text() {
    let font = FontBackend::<SvgRenderer>::default();
    let expr = Math::fraction('x', 'y');
    let layout = expr.layout(&font, 16.0, Style::Text);
    let inline = font.render_inline(expr.to_math_list(), Style::Text);
    let m = inline.metrics;
    assert!(m.depth > 0.0);
    assert!((m.width * 16.0 - layout.advance(false)).abs() < 0.001);
    assert!((m.height * 16.0 - layout.height(false)).abs() < 0.001);
    assert!((m.depth * 16.0 - layout.depth()).abs() < 0.001);
    let root = inline.svg.lines().next().unwrap();
    assert!(root.contains(&format!("width=\"{}em\"", m.width)));
    assert!(root.contains(&format!("height=\"{}em\"", m.height + m.depth)));
    assert!(root.contains(&format!("vertical-align:-{}em", m.depth)));
    assert!(root.contains("fill=\"currentColor\""));
    assert!(inline.svg.contains("<rect "));
    assert!(inline.svg.ends_with("</svg>"));
}

#[test]
fn inline_svg_reuses_the_font_across_frontends_and_styles() {
    let font = FontBackend::<SvgRenderer>::default();
    let expr = Math::from('∏').subscript(Math::row(['i', '<', 'n']));
    let display = font.render_inline(expr.to_math_list(), Style::Display);
    let text = font.render_inline(parser::parse(r"\prod_{i<n}").unwrap(), Style::Text);
    assert!(display.metrics.depth > text.metrics.depth);
    assert_eq!(
        text.svg,
        font.render_inline(expr.to_math_list(), Style::Text).svg
    );
}
