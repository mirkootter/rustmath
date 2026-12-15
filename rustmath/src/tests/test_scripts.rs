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

fn atom(source: &str, style: Style) -> RenderNode {
    let font = FontBackend::<SvgRenderer>::default();
    let Node::HBox { mut children, .. } = parse(source).unwrap().translate(&font, SIZE, style)
    else {
        panic!("expected math list");
    };
    assert_eq!(children.len(), 1, "{source}");
    children.pop().unwrap().1
}

fn positioned(node: &RenderNode) -> &[(f32, f32, RenderNode)] {
    let Node::Positioned { children, .. } = node else {
        panic!("expected a base with its scripts");
    };
    children
}

fn glyph(node: &RenderNode) -> &Glyph<SvgRenderer> {
    let Node::Glyph { glyph, .. } = node else {
        panic!("expected glyph");
    };
    glyph
}

fn assert_close(actual: f32, expected: f32) {
    assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
}

#[test]
fn italic_letters_offset_the_upper_script_and_use_font_spacing() {
    let font = FontBackend::<SvgRenderer>::default();
    let space = font
        .get_font(Family::Italic)
        .space_after_script(SIZE, FontStyle::Display);
    assert!(space > 0.0);

    let scripted_f = atom("f^2", Style::Display);
    let [(base_x, _, base), (upper_x, _, upper), ..] = positioned(&scripted_f) else {
        panic!("expected a superscript");
    };
    let metric = glyph(base);
    assert!(metric.italic_correction > 0.0);
    assert_close(*upper_x, base_x + metric.advance + metric.italic_correction);
    assert_close(
        scripted_f.advance(false),
        upper_x + upper.advance(false) + space,
    );
    let grouped = atom("{f}^2", Style::Display);
    let [(_, _, _), (grouped_upper_x, _, _), ..] = positioned(&grouped) else {
        panic!("expected a superscript on the grouped letter");
    };
    assert_close(*grouped_upper_x, *upper_x);

    let scripted_v = atom("V_i^2", Style::Display);
    let [(base_x, _, base), (lower_x, _, _), (upper_x, _, _), ..] = positioned(&scripted_v) else {
        panic!("expected both side scripts");
    };
    let metric = glyph(base);
    assert_close(*lower_x, base_x + metric.advance);
    assert_close(*upper_x, lower_x + metric.italic_correction);
}

#[test]
fn integral_advance_is_constant_for_side_and_stacked_limits() {
    for style in [Style::Display, Style::Text] {
        let bare = atom(r"\int", style);
        let side = atom(r"\int_0^1", style);
        let [(base_x, _, base), (lower_x, _, _), (upper_x, _, _), ..] = positioned(&side) else {
            panic!("expected integral side scripts");
        };
        let metric = glyph(&bare);
        assert!(metric.italic_correction > 0.0);
        assert_close(base.advance(false), metric.advance);
        assert_close(glyph(base).italic_correction, metric.italic_correction);
        assert_close(*lower_x, base_x + metric.advance - metric.italic_correction);
        assert_close(*upper_x, base_x + metric.advance);

        let stacked = atom(r"\int\limits_0^1", style);
        let [(base_x, _, base), (lower_x, _, lower), (upper_x, _, upper)] = positioned(&stacked)
        else {
            panic!("expected stacked limits");
        };
        assert_close(base.advance(false), metric.advance);
        let center = base_x + metric.advance / 2.0;
        assert_close(
            lower_x + lower.advance(false) / 2.0,
            center - metric.italic_correction / 2.0,
        );
        assert_close(
            upper_x + upper.advance(false) / 2.0,
            center + metric.italic_correction / 2.0,
        );
    }
}

#[test]
fn paired_scripts_use_the_calculated_baselines_even_with_a_descender() {
    let font = FontBackend::<SvgRenderer>::default();
    let params =
        font.get_font(Family::Italic)
            .calculate_script_params(SIZE, FontStyle::Display, false);
    let paired = atom("V_i^g", Style::Display);
    let [(_, _, _), (_, lower_y, lower), (_, upper_y, upper), ..] = positioned(&paired) else {
        panic!("expected both side scripts");
    };
    let single = atom("V^g", Style::Display);
    let [(_, _, _), (_, single_upper_y, _), ..] = positioned(&single) else {
        panic!("expected a superscript");
    };
    assert!(upper.depth() > 0.0);
    let gap = (upper_y - upper.depth()) - (lower_y + lower.height(false));
    let available_rise =
        (params.super_bottom_max_with_subscript - (single_upper_y - upper.depth())).max(0.0);
    assert!(gap >= params.sub_super_gap_min - 0.001);
    assert!(*upper_y <= single_upper_y + available_rise + 0.001);
}
