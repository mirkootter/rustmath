use crate::{get_source_from_metadata, render_svg};

fn drawing(src: &str) -> String {
    let svg = render_svg(src, false).unwrap();
    assert!(!svg.contains("fill=\"red\""), "Error glyph in {src}");
    svg
}

#[test]
fn unicode_and_tex_accents_share_layout_and_keep_their_source() {
    let expected = drawing("ä");
    for source in ["ä", "a\u{0308}", r"\ddot{a}"] {
        assert_eq!(drawing(source), expected);
        let svg = render_svg(source, true).unwrap();
        assert_eq!(
            get_source_from_metadata(svg.as_bytes()).as_deref(),
            Some(source)
        );
    }

    assert_eq!(drawing(r"{q\dot}"), drawing(r"{\dot{q}}"));
    assert_eq!(drawing(r"\acute{i}"), drawing(r"\acute{𝚤}"));
    assert_eq!(drawing(r"a≠b"), drawing(r"a\notaccent{=}b"));
}

#[test]
fn fixed_and_wide_accents_use_different_shapes() {
    assert_ne!(drawing(r"\hat{abc}"), drawing(r"\widehat{abc}"));
    assert_ne!(drawing(r"\vec{ABCD}"), drawing(r"\overrightarrow{ABCD}"));
    let underline = drawing(r"\underline{x+y+z+x+y+z}");
    assert!(
        underline.matches("<path").count() > drawing("x+y+z+x+y+z").matches("<path").count() + 2
    );
    assert_eq!(underline, drawing(r"\mathunderbar{x+y+z+x+y+z}"));
}

#[test]
fn accents_work_with_scripts_and_brace_annotations() {
    let hat = drawing(r"\hat{x}^2");
    assert_eq!(hat.matches("<path").count(), 3);

    for (bare, annotated) in [
        (r"\overbrace{x+y}", r"\overbrace{x+y}^{n}"),
        (r"\underbrace{x+y}", r"\underbrace{x+y}_{n}"),
    ] {
        assert_eq!(
            drawing(annotated).matches("<path").count(),
            drawing(bare).matches("<path").count() + 1,
        );
    }
}
