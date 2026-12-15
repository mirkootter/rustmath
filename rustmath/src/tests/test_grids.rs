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

fn drawing(source: &str) -> String {
    let svg = crate::render_svg(source, false).unwrap();
    assert!(!svg.contains("fill=\"red\""), "Error in {source}");
    svg
}

fn cells(grid: &RenderNode) -> (&RenderNode, &[(f32, f32, RenderNode)]) {
    let Node::HBox { children, .. } = grid else {
        panic!("expected a math list");
    };
    let [(_, table @ Node::Positioned { children, .. })] = children.as_slice() else {
        panic!("expected a single table");
    };
    (table, children)
}

#[test]
fn matrices_center_columns_and_align_the_table_on_the_math_axis() {
    let font = FontBackend::<SvgRenderer>::default();
    let size = 36.0;
    let node = parse(r"\begin{matrix}1&22\\333&4\end{matrix}")
        .unwrap()
        .translate(&font, size, Style::Display);
    let (table, children) = cells(&node);
    let [(x1, y1, a), (x2, y2, b), (x3, y3, c), (x4, y4, d)] = children else {
        panic!("expected four cells");
    };
    assert!((x1 + a.advance(false) / 2.0 - x3 - c.advance(false) / 2.0).abs() < 0.001);
    assert!((x2 + b.advance(false) / 2.0 - x4 - d.advance(false) / 2.0).abs() < 0.001);
    assert_eq!(y1, y2);
    assert_eq!(y3, y4);
    assert!(y1 > y3);
    let axis = font
        .get_font(Family::Italic)
        .calculate_general_params(size, FontStyle::Display, false)
        .axis_height;
    assert!(((table.height(false) - table.depth()) / 2.0 - axis).abs() < 0.001);
}

#[test]
fn aligned_rows_share_right_and_left_edges_in_each_pair() {
    let font = FontBackend::<SvgRenderer>::default();
    let source = r"\begin{aligned}x+y&=7&u&=v\\x&=4&u+w&=z\end{aligned}";
    let node = parse(source)
        .unwrap()
        .translate(&font, 36.0, Style::Display);
    let (_, children) = cells(&node);
    for column in [0, 2] {
        let (x1, y1, left1) = &children[column];
        let (x2, y2, left2) = &children[column + 4];
        assert!((x1 + left1.advance(false) - x2 - left2.advance(false)).abs() < 0.001);
        assert_eq!(children[column + 1].0, children[column + 5].0);
        assert!(y1 > y2);
    }
    let svg = crate::render_svg(source, true).unwrap();
    assert_eq!(
        crate::get_source_from_metadata(svg.as_bytes()).as_deref(),
        Some(source)
    );
}

#[test]
fn aligned_cells_use_display_style_and_matrix_cells_use_text_style() {
    let font = FontBackend::<SvgRenderer>::default();
    let formula = |environment: &str, style| {
        let source = format!(r"\begin{{{environment}}}\sum_{{i=1}}^n x_i\end{{{environment}}}");
        parse(&source).unwrap().translate(&font, 36.0, style)
    };
    let aligned = formula("aligned", Style::Text);
    let matrix = formula("matrix", Style::Display);
    let (_, aligned_cells) = cells(&aligned);
    let (_, matrix_cells) = cells(&matrix);
    let aligned_sum = &aligned_cells[0].2;
    let matrix_sum = &matrix_cells[0].2;
    assert!(aligned_sum.height(false) > matrix_sum.height(false));
    assert!(aligned_sum.depth() > matrix_sum.depth());
}

#[test]
fn grids_handle_fences_nested_formulas_and_trailing_row_breaks() {
    for name in ["pmatrix", "bmatrix", "Bmatrix", "vmatrix", "Vmatrix"] {
        let source = format!(r"\begin{{{name}}}a&b\\c&d\end{{{name}}}");
        assert!(drawing(&source).matches("<path ").count() >= 6);
    }
    let nested = r"\begin{bmatrix}\sqrt{2}&\begin{pmatrix}1&2\\3&4\end{pmatrix}\\\text{a \& b}&\frac{1}{2}\end{bmatrix}";
    assert_eq!(drawing(nested).matches("<rect ").count(), 2);
    assert_eq!(
        drawing(r"\begin{matrix}a&b\\c\\\end{matrix}"),
        drawing(r"\begin{matrix}a&b\\c\end{matrix}")
    );
    drawing(r"\left((x\rightarrow y)\right)");
    for invalid in [r"\begin{pmatrix}a&b", r"\begin{matrix}a\end{aligned}"] {
        assert!(crate::render_svg(invalid, false)
            .unwrap()
            .contains("fill=\"red\""));
    }
}
