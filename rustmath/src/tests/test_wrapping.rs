use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    layout::Node,
    mathlist::{LineBreakOptions, Style},
    parser, Math,
};

#[test]
fn automatic_fences_follow_geometry_without_swallowing_breaks() {
    let font = FontBackend::<SvgRenderer>::default();
    for tall in [
        Math::from('∑').subscript(Math::row(['i', '<', 'n'])),
        Math::fraction('a', 'b'),
    ] {
        let expr = Math::row([
            '('.into(),
            tall,
            Math::row("(x)".chars()),
            '→'.into(),
            Math::text("longname"),
            ')'.into(),
        ]);
        let measured = expr.to_math_list().measure(&font, 20.0, Style::Display);
        let Node::HBox { children, .. } = measured.layout(LineBreakOptions::new(30.0)) else {
            panic!()
        };
        let outer = &children[0].1;
        let normal = Math::from('(').layout(&font, 20.0, Style::Display);
        assert!(outer.height(false) > normal.height(false));
        assert_eq!(
            outer.height(false),
            children.last().unwrap().1.height(false)
        );
        assert!(children
            .iter()
            .skip(1)
            .any(|(_, n)| n.height(false) == normal.height(false)));
        let Node::Positioned { children, .. } = measured.layout(LineBreakOptions::new(7.0)) else {
            panic!()
        };
        let Node::HBox {
            children: first, ..
        } = &children[0].2
        else {
            panic!()
        };
        assert_eq!(first[0].1.height(false), normal.height(false));
    }
}

#[test]
fn reflow_preserves_single_line_svg_and_first_baseline() {
    let font = FontBackend::<SvgRenderer>::default();
    let expr = Math::row([
        Math::text("Nat.Sorted(s)"),
        '→'.into(),
        Math::text("Nat.Sorted(t)"),
        '→'.into(),
        Math::text("Nat.PrimeList(t)"),
    ]);
    let full = font.render_inline(expr.to_math_list(), Style::Display);
    let measured = font.measure_inline(expr.to_math_list(), Style::Display);
    let small = font.render_wrapped(&measured, LineBreakOptions::new(12.0));
    assert!(small.metrics.width <= 12.0);
    assert!(small.metrics.depth > full.metrics.depth + 1.0);
    assert_eq!(small.metrics.height, full.metrics.height);
    assert!(
        font.render_wrapped(&measured, LineBreakOptions::new(60.0))
            .svg
            == full.svg
    );
}

#[test]
fn prefers_implication_and_discards_only_boundary_glue() {
    let font = FontBackend::<SvgRenderer>::default();
    let size = 20.0;
    let measure = |src| {
        parser::parse(src)
            .unwrap()
            .measure(&font, size, Style::Display)
    };
    let first = measure("a+b").layout(LineBreakOptions::new(10.0));
    let mut options = LineBreakOptions::new(5.0);
    options.continuation_indent = 0.5;
    let Node::Positioned { children, .. } = measure("a+b→c+d").layout(options) else {
        panic!("expected multiple lines");
    };
    let [(x, y, lhs), (indent, next_y, rhs)] = children.as_slice() else {
        panic!("expected two lines");
    };
    assert_eq!((*x, *y), (0.0, 0.0));
    assert_eq!(lhs.advance(false), first.advance(false));
    assert_eq!(*indent, size * 0.5);
    assert!((next_y + lhs.depth() + rhs.height(false) + size * options.line_gap).abs() < 0.001);
    let Node::HBox { children, .. } = rhs else {
        panic!()
    };
    assert!(matches!(children[0].1, Node::Glyph { .. }));
    assert!(matches!(children[1].1, Node::Glue(_)));
}

#[test]
fn identical_connectors_follow_group_structure_and_indent_nested_slots() {
    let font = FontBackend::<SvgRenderer>::default();
    let template = crate::Template::parse("a @text{ via } b", &["a", "b"]).unwrap();
    let join = |a, b| Math::instantiate(&template, vec![a, b]).unwrap();
    let word = Math::text("term");
    let pair = join(word.clone(), word.clone());
    let width = |m: &Math| m.layout(&font, 20.0, Style::Display).advance(false);
    let options = LineBreakOptions::new((width(&pair) + width(&Math::text(" via "))) / 20.0 + 0.1);
    for (left, right) in [(word.clone(), pair.clone()), (pair.clone(), word.clone())] {
        let expected = width(&left);
        let measured = join(left, right)
            .to_math_list()
            .measure(&font, 20.0, Style::Display);
        let Node::Positioned { children, .. } = measured.layout(options) else {
            panic!()
        };
        assert_eq!(children.len(), 2);
        assert_eq!(children[0].2.advance(false), expected);
    }
    let expr = join(word, pair);
    let measured = expr.to_math_list().measure(&font, 20.0, Style::Display);
    let Node::Positioned { children, .. } = measured.layout(LineBreakOptions::new(6.0)) else {
        panic!()
    };
    assert_eq!(children.len(), 3);
    assert!(children[2].0 > children[1].0);
}

#[test]
fn application_can_supply_a_break_between_ordinary_atoms() {
    let font = FontBackend::<SvgRenderer>::default();
    let expr = Math::row([Math::text("first"), Math::text("second").break_before(0)]);
    let measured = font.measure_inline(expr.to_math_list(), Style::Text);
    let inline = font.render_wrapped(&measured, LineBreakOptions::new(4.0));
    assert!(inline.metrics.width <= 4.0);
    assert!(inline.metrics.depth > 1.0);
}

#[test]
fn binary_operator_stays_binary_and_nested_lists_stay_intact() {
    let font = FontBackend::<SvgRenderer>::default();
    let list = parser::parse(r"a+\frac{b+c}{d+e}").unwrap();
    let node = list
        .measure(&font, 20.0, Style::Display)
        .layout(LineBreakOptions::new(1.0));
    let Node::Positioned { children, .. } = node else {
        panic!()
    };
    assert_eq!(children.len(), 2);
    let (x, _, Node::HBox { children, .. }) = &children[1] else {
        panic!()
    };
    assert_eq!(*x, 0.0);
    assert_eq!(children.len(), 3);
    assert!(matches!(children[1].1, Node::Glue(_)));
}
