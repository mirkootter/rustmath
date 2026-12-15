use crate::{get_source_from_metadata, render_svg};

fn drawing(source: &str) -> String {
    let svg = render_svg(source, false).unwrap();
    assert!(!svg.contains("fill=\"red\""), "Error glyph in {source}");
    svg
}

#[test]
fn square_roots_consume_one_argument_and_keep_their_source() {
    let simple = drawing(r"\sqrt{x}");
    assert_eq!(simple.matches("<rect ").count(), 1);
    assert_eq!(simple, drawing(r"\sqrt x"));
    assert_eq!(simple, drawing(r"\sqrt[ ]{x}"));
    assert_eq!(drawing(r"\sqrt x^2"), drawing(r"\sqrt{x}^2"));
    assert_ne!(drawing(r"\sqrt x^2"), drawing(r"\sqrt{x^2}"));
    assert_eq!(drawing("\\sqrt a\u{0308}"), drawing("\\sqrt ä"));
    assert!(!drawing(r"\surd x").contains("<rect "));

    let source = r"\sqrt[3]{\sqrt{x}+1}";
    assert_eq!(drawing(source).matches("<rect ").count(), 2);
    let svg = render_svg(source, true).unwrap();
    assert_eq!(
        get_source_from_metadata(svg.as_bytes()).as_deref(),
        Some(source)
    );
}

#[test]
fn radical_sign_uses_larger_variants_and_assemblies_for_tall_content() {
    let small = drawing(r"\sqrt{x}");
    let fraction = drawing(r"\sqrt{\frac{a}{b}}");
    assert_eq!(fraction.matches("<rect ").count(), 2);
    let first_path = |svg: &str| {
        svg.lines()
            .find(|line| line.contains("<path "))
            .unwrap()
            .to_owned()
    };
    let small_outline = first_path(&small);
    let fraction_outline = first_path(&fraction);
    assert_ne!(
        small_outline.split(" d=").last(),
        fraction_outline.split(" d=").last()
    );

    let tall_radicand = r"\frac{\frac{a}{b}}{\frac{\frac{c}{d}}{\frac{e}{f}}}";
    let tall_root = drawing(&format!(r"\sqrt{{{tall_radicand}}}"));
    let radicand = drawing(tall_radicand);
    assert_eq!(
        tall_root.matches("<rect ").count(),
        radicand.matches("<rect ").count() + 1
    );
    assert!(tall_root.matches("<path ").count() > radicand.matches("<path ").count() + 1);
}

#[test]
fn oversized_radical_variant_splits_the_extra_clearance() {
    use crate::{
        backend::{opentype::FontBackend, svg::SvgRenderer},
        common::{Family, FontBackend as _, FontStyle},
        mathlist::Style,
        parser::parse,
    };

    let font = FontBackend::<SvgRenderer>::default();
    let size = 36.0;
    let params = font
        .get_font(Family::Italic)
        .calculate_radical_params(size, FontStyle::Display);
    let radicand = parse(r"1+\sqrt{x}")
        .unwrap()
        .translate(&font, size, Style::DisplayCramped);
    let radical = parse(r"\sqrt{1+\sqrt{x}}")
        .unwrap()
        .translate(&font, size, Style::Display);

    let extra_above = radical.height(false)
        - radicand.height(false)
        - params.gap
        - params.rule_thickness
        - params.extra_ascender;
    let extra_below = radical.depth() - radicand.depth();
    assert!(extra_above > 0.0);
    assert!(
        (extra_above - extra_below).abs() < 0.001,
        "{extra_above} above vs {extra_below} below"
    );
}

#[test]
fn unfinished_radicals_use_the_parser_error_rendering() {
    for source in [r"\sqrt", r"\sqrt[3", r"\sqrt[3]", r"{\sqrt}"] {
        let svg = render_svg(source, false).unwrap();
        assert!(svg.contains("fill=\"red\""), "No error glyph in {source}");
        assert!(!svg.contains("<rect "), "Unexpected overbar in {source}");
    }
}
