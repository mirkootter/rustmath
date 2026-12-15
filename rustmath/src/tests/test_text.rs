use crate::{
    backend::{
        opentype::{FontBackend, Glyph},
        svg::SvgRenderer,
    },
    common::{Family, FontBackend as _, FontStyle},
    layout::Node,
    mathlist::Style,
    parser::parse,
};

type RenderNode = Node<Glyph<SvgRenderer>>;
const SIZE: f32 = 36.0;

fn layout(source: &str) -> RenderNode {
    let font = FontBackend::<SvgRenderer>::default();
    parse(source)
        .unwrap()
        .translate(&font, SIZE, Style::Display)
}

fn drawing(source: &str) -> String {
    let svg = crate::render_svg(source, false).unwrap();
    assert!(!svg.contains("fill=\"red\""), "Error glyph in {source}");
    svg
}

#[test]
fn mathrm_is_scoped_and_retains_math_spacing_and_scripts() {
    use crate::backend::opentype::ttf_parser::GlyphId;

    fn glyphs(node: &RenderNode, ids: &mut Vec<GlyphId>) {
        match node {
            Node::Glyph { glyph, .. } => ids.push(glyph.id),
            Node::HBox { children, .. } | Node::VBox { children, .. } => {
                for (_, child) in children {
                    glyphs(child, ids);
                }
            }
            Node::Positioned { children, .. } => {
                for (_, _, child) in children {
                    glyphs(child, ids);
                }
            }
            Node::Glue(_) | Node::Rule { .. } => {}
        }
    }

    let font = FontBackend::<SvgRenderer>::default();
    let font = font.get_font(Family::Italic);
    let expected = ['a', '+', 'b', 'c', '𝑥', 'm', 'a', 'x']
        .map(|ch| font.get_glyph(ch, SIZE, FontStyle::Display).unwrap().id);
    let mut actual = Vec::new();
    glyphs(&layout(r"\mathrm{a+b^c}x_{\mathrm{max}}"), &mut actual);
    assert_eq!(actual, expected);
    assert!(layout(r"\mathrm{a+b}").advance(false) > layout(r"\text{a+b}").advance(false));
    assert_eq!(drawing(r"\mathrm d x"), drawing(r"\mathrm{d}x"));
}

#[test]
fn text_keeps_spaces_punctuation_and_original_source() {
    let spaces = layout(r"\text{  }").advance(false);
    assert!(spaces > 0.0);
    let padded = layout(r"\text{ if }").advance(false);
    let word = layout(r"\text{if}").advance(false);
    assert!((padded - word - spaces).abs() < 0.001);
    assert_eq!(
        drawing(r"\text{{if} $5, \{yes\}!}"),
        drawing(r"\mbox{if \$5, \{yes\}!}")
    );
    assert_eq!(drawing(r"\text{ä}"), drawing("\\text{a\u{0308}}"));

    let source = r"x=0\text{ if }t<0,\text{ with ä \& ö}";
    let svg = crate::render_svg(source, true).unwrap();
    assert!(!svg.contains("fill=\"red\""));
    assert_eq!(
        crate::get_source_from_metadata(svg.as_bytes()).as_deref(),
        Some(source)
    );
}

#[test]
fn text_shrinks_in_scripts_but_mbox_keeps_its_size() {
    fn subscript(node: &RenderNode) -> &RenderNode {
        let Node::HBox { children, .. } = node else {
            panic!("expected math list");
        };
        let [(_, Node::Positioned { children, .. })] = children.as_slice() else {
            panic!("expected a scripted atom");
        };
        &children[1].2
    }

    let normal_text = layout(r"\text{max}");
    let text_script = layout(r"x_\text{max}");
    let mbox_script = layout(r"x_\mbox{max}");
    assert!(subscript(&text_script).advance(false) < normal_text.advance(false));
    assert!(subscript(&text_script).height(false) < subscript(&mbox_script).height(false));
    assert_eq!(
        subscript(&mbox_script).advance(false),
        normal_text.advance(false)
    );
    assert_eq!(
        subscript(&mbox_script).height(false),
        normal_text.height(false)
    );
}

#[test]
fn unfinished_text_and_roman_commands_render_an_error() {
    for source in [
        r"\mathrm",
        r"\text{if",
        r"\mbox{word\",
        r"\text{before \unknown}",
    ] {
        let svg = crate::render_svg(source, false).unwrap();
        assert!(svg.contains("fill=\"red\""), "No error glyph in {source}");
    }
}
