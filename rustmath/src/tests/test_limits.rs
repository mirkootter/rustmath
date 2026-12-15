use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    common::{Family, FontBackend as _, FontStyle},
    layout::Node,
    mathlist::Style,
    parser::parse,
    render_layout,
};

fn drawing(source: &str, style: Style) -> String {
    let font = FontBackend::<SvgRenderer>::default();
    let node = parse(source).unwrap().translate(&font, 36.0, style);
    let mut svg = String::new();
    render_layout(font, node)
        .unwrap()
        .write(&[], &mut svg)
        .unwrap();
    assert!(!svg.contains("fill=\"red\""), "Error glyph in {source}");
    svg
}

#[test]
fn operator_limits_follow_the_style_unless_overridden() {
    for (operator, display_stacks) in [
        (r"\sum", true),
        ("∏", true),
        (r"\bigcup", true),
        (r"\mathop{M}", true),
        (r"\int", false),
        (r"\oint", false),
    ] {
        let source = format!(r"{operator}_{{k=1}}^n");
        let forced = format!(r"{operator}\limits_{{k=1}}^n");
        let side = format!(r"{operator}\nolimits_{{k=1}}^n");
        let display = drawing(&source, Style::Display);
        let forced_display = drawing(&forced, Style::Display);
        let side_display = drawing(&side, Style::Display);
        assert_ne!(forced_display, side_display);
        assert_eq!(
            display,
            if display_stacks {
                forced_display
            } else {
                side_display
            }
        );

        assert_eq!(drawing(&source, Style::Text), drawing(&side, Style::Text));
        assert_ne!(drawing(&source, Style::Text), drawing(&forced, Style::Text));
    }
}

#[test]
fn stacked_limits_are_centered_and_respect_font_clearances() {
    let font = FontBackend::<SvgRenderer>::default();
    let size = 36.0;
    let params = font
        .get_font(Family::Italic)
        .calculate_limit_params(size, FontStyle::Display);
    let result = parse(r"\sum_{k=1}^{m+n}")
        .unwrap()
        .translate(&font, size, Style::Display);
    let Node::HBox { children, .. } = result else {
        panic!("expected a math list");
    };
    let [(_, Node::Positioned { children, .. })] = children.as_slice() else {
        panic!("expected stacked limits");
    };
    let [(base_x, _, base), (lower_x, lower_y, lower), (upper_x, upper_y, upper)] =
        children.as_slice()
    else {
        panic!("expected the operator and both limits");
    };
    let center = base_x + base.advance(false) / 2.0;
    assert!((lower_x + lower.advance(false) / 2.0 - center).abs() < 0.001);
    assert!((upper_x + upper.advance(false) / 2.0 - center).abs() < 0.001);
    assert!(-base.depth() - (lower_y + lower.height(false)) >= params.lower_gap_min - 0.001);
    assert!(upper_y - upper.depth() - base.height(false) >= params.upper_gap_min - 0.001);
}

#[test]
fn limit_modifiers_accept_spaces_and_do_not_match_command_prefixes() {
    let source = r"\sum_{k=1} \limits \nolimits ^n";
    assert_eq!(
        drawing(source, Style::Display),
        drawing(r"\sum\nolimits_{k=1}^n", Style::Display)
    );
    for invalid in [r"x\limits^2", r"\sum\limitsfoo^2"] {
        assert!(crate::render_svg(invalid, false)
            .unwrap()
            .contains("fill=\"red\""));
    }
}

#[test]
fn named_operators_use_operator_spacing_and_limit_defaults() {
    assert_eq!(
        drawing(r"\sin x", Style::Display),
        drawing(r"\operatorname{sin}x", Style::Display)
    );
    assert_ne!(
        drawing(r"\sin x", Style::Display),
        drawing(r"\text{sin}x", Style::Display)
    );
    assert_eq!(
        drawing(r"\log_n", Style::Display),
        drawing(r"\log\nolimits_n", Style::Display)
    );
    for name in [r"\lim", r"\max", r"\limsup", r"\operatorname*{arg\,max}"] {
        let source = format!(r"{name}_{{x\to0}}");
        let stacked = format!(r"{name}\limits_{{x\to0}}");
        let side = format!(r"{name}\nolimits_{{x\to0}}");
        assert_eq!(
            drawing(&source, Style::Display),
            drawing(&stacked, Style::Display)
        );
        assert_eq!(drawing(&source, Style::Text), drawing(&side, Style::Text));
        assert_ne!(
            drawing(&source, Style::Display),
            drawing(&side, Style::Display)
        );
    }
}
