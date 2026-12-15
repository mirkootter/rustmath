use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    common::{Family, FontBackend as _},
    layout::Node,
    mathlist::Style,
    parser::parse,
};

#[test]
fn explicit_spaces_use_style_scaled_mus_and_keep_neighbor_spacing() {
    let backend = FontBackend::<SvgRenderer>::default();
    let font = backend.get_font(Family::Italic);
    let size = 36.0;
    for style in [Style::Display, Style::Script] {
        let width = |src: &str| {
            parse(src)
                .unwrap()
                .translate(&backend, size, style)
                .advance(false)
        };
        let em = font.em_size(size, style.into());
        let base = width("a=b");
        for (command, mus) in [
            (",", 3.0),
            (":", 4.0),
            (";", 5.0),
            ("!", -3.0),
            ("quad", 18.0),
            ("qquad", 36.0),
        ] {
            let src = format!(r"a\{command}=b");
            let actual = width(&src) - base;
            let expected = em * mus / 18.0;
            assert!(
                (actual - expected).abs() < 0.001,
                "{src}: {actual} != {expected}"
            );
        }
    }
}

#[test]
fn binary_operators_get_spacing_only_in_binary_contexts() {
    let backend = FontBackend::<SvgRenderer>::default();
    let size = 36.0;
    let mu = backend
        .get_font(Family::Italic)
        .em_size(size, Style::Display.into())
        / 18.0;
    let cases: &[(&str, &[f32])] = &[
        ("-x", &[]),
        ("a-b", &[4.0, 4.0]),
        ("a+-b", &[4.0, 4.0]),
        ("(-x)", &[]),
        ("x-)", &[]),
        ("x-", &[]),
        ("x-=-y", &[5.0, 5.0]),
        ("x-,+y", &[3.0]),
        (r"\sin-x", &[3.0]),
        (r"\,-x", &[3.0]),
        (r"x\!-\;", &[-3.0, 5.0]),
        (r"a\!-\;b", &[-3.0, 4.0, 5.0, 4.0]),
        ("a==b", &[5.0, 5.0]),
        ("a=)", &[5.0]),
    ];
    for &(source, expected) in cases {
        let Node::HBox { children, .. } =
            parse(source)
                .unwrap()
                .translate(&backend, size, Style::Display)
        else {
            panic!("expected a math list");
        };
        let widths: Vec<_> = children
            .iter()
            .filter_map(|(_, child)| match child {
                Node::Glue(width) => Some(*width),
                _ => None,
            })
            .collect();
        assert_eq!(widths.len(), expected.len(), "{source}: {widths:?}");
        for (actual, mus) in widths.into_iter().zip(expected) {
            assert!((actual - mus * mu).abs() < 0.001, "{source}: {actual}");
        }
    }
}
