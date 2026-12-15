use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    common::{Family, FontBackend as _},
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
