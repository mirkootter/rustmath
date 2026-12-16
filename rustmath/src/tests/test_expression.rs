use crate::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    mathlist::{LimitPlacement, Style},
    parser, render_layout, Math,
};

fn matches_tex(expr: Math, tex: &str) {
    for style in [Style::Display, Style::Text] {
        let font = FontBackend::<SvgRenderer>::default();
        let actual = expr.layout(&font, 24.0, style);
        let expected = parser::parse(tex).unwrap().translate(&font, 24.0, style);
        let draw = |node| {
            let mut svg = String::new();
            render_layout(FontBackend::<SvgRenderer>::default(), node)
                .unwrap()
                .write(&[], &mut svg)
                .unwrap();
            assert!(!svg.contains("fill=\"red\""), "Error glyph in {tex}");
            svg
        };
        assert!(draw(actual) == draw(expected), "Layout differs for {tex}");
    }
}

#[test]
fn templates_accept_new_operators_and_reordered_arguments() {
    let template =
        crate::Template::parse("@op{★}_{x < n} @break{900}{F}", &["F", "n", "x"]).unwrap();
    let expr = Math::instantiate(&template, vec!['y'.into(), 'm'.into(), 'k'.into()]).unwrap();
    matches_tex(expr, r"\mathop{★}_{k<m}y");
    let fraction = crate::Template::parse("@frac{b}{a}", &["a", "b"]).unwrap();
    matches_tex(
        Math::instantiate(&fraction, vec!['x'.into(), 'y'.into()]).unwrap(),
        r"\frac{y}{x}",
    );
    assert!(Math::instantiate(&fraction, vec![]).is_none());
}

#[test]
fn mirkomath_recursion_rules() {
    for (op, join) in [('∑', '+'), ('∏', '·')] {
        let big = |bound| Math::from(op).subscript(bound);
        matches_tex(
            Math::row([
                big(Math::row("i<n+1".chars())),
                'F'.into(),
                '='.into(),
                Math::row([big(Math::row("i<n".chars())), 'F'.into()]).delimited('(', ')'),
                join.into(),
                Math::row("F[i:=n]".chars()),
            ]),
            &format!(r"{op}_{{i<n+1}}F=\left({op}_{{i<n}}F\right){join}F[i:=n]"),
        );
    }
}

#[test]
fn grouped_operands_and_nested_scripts() {
    matches_tex(
        Math::fraction(
            Math::from('x').subscript('i').superscript('2'),
            Math::row("a+b".chars()).root('3'),
        )
        .delimited('[', ']'),
        r"\left[\frac{{x_i}^2}{\sqrt[3]{a+b}}\right]",
    );
    matches_tex(
        Math::row([Math::row(['a', '+']), Math::row(['b', '=', 'ä'])]),
        "a+b=ä",
    );
}

#[test]
fn named_operators_and_limit_overrides() {
    matches_tex(
        Math::row([
            Math::from('∑')
                .operator(LimitPlacement::AboveBelow)
                .scripts(Some(Math::row("i=0".chars())), Some('n'.into())),
            Math::text("Nat.at").operator(LimitPlacement::Side),
            Math::row("(s,i)".chars()),
        ]),
        r"\sum\limits_{i=0}^n\operatorname{Nat.at}(s,i)",
    );
}
