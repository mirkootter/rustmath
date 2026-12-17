# rustmath
**Important:** This project is currently under heavy development and not production ready yet.

Simple and lightweight math formular renderer.

Features:
* OpenType Math support
* WASM compatible
* Renders PNG and SVG files, optionally with source included as metadata
* Library, embeddable into any rust application

## Building expressions in Rust

Use `Math` to typeset an expression tree directly, without generating TeX:

```rust
use rustmath::{
    backend::{opentype::FontBackend, svg::SvgRenderer},
    mathlist::Style,
    render_layout, Math,
};

let bound = Math::row(['i', '<', 'n']);
let formula = Math::row([
    Math::from('∑').subscript(bound),
    Math::from('x').scripts(Some('i'.into()), Some('2'.into())),
]);

let font = FontBackend::<SvgRenderer>::default();
let layout = formula.layout(&font, 24.0, Style::Display);
let mut svg = String::new();
render_layout(font, layout).unwrap().write(&[], &mut svg).unwrap();
```

Characters use automatic math spacing and letter styling. Use `Math::text("Nat.len")`
for an upright name. Nested rows share spacing with their neighbors, while a row
used as a script or fraction operand is grouped. `Math::to_math_list()` exposes
the same lower-level representation as `parser::parse()`.

Ordinary paired parentheses, brackets, braces, angle brackets, floors and
ceilings in `Math` grow with their contents. They can still break across
lines; separated endpoints revert to their normal size. TeX keeps its fixed
delimiters by default. Override the outer list with
`list.with_delimiter_sizing(DelimiterSizing::Automatic)` or `Fixed`.

### Structural wrapping

Mark a presentation unit with `.group()` and each operand with `.slot()`.
For example, `Math::row([a.slot(), Math::text(" via "), b.slot()]).group()`
can break before the connective even though it is ordinary text. Templates
mark these boundaries automatically, in display order. They do not insert
spacing or create boxes: the same atoms flow together on a wide line.

The line breaker prefers outer boundaries, increases continuation indentation
for nested groups, and can reduce indentation to keep an operand intact.
Atom classes and delimiter nesting supply fallback opportunities for plain
rows. Scripts, limits and fractions remain indivisible. Reflow uses the
measured atoms and does not reshape the formula.

### Display templates

`rustmath-template` is a standalone crate without font or rendering dependencies.
`rustmath` reexports its `Template` and can fill a template with expressions:

```rust
use rustmath::{Math, Template};

let template = Template::parse("∑_{i < n} F", &["i", "n", "F"]).unwrap();
let sum = Math::instantiate(&template, vec!['k'.into(), 'm'.into(), 'x'.into()]).unwrap();
```

Each named slot must occur exactly once, in any order. Alphabetic words are
slot names; `@arg{long_name}` accepts other names. Whitespace separates tokens.
Use `{...}` for grouping, `_{...}` and `^{...}` for scripts, `@op{...}` for
operator spacing and limits, `@rel{...}` for an upright relation, `@text{...}`
for literal text, `@frac{...}{...}`, `@sqrt{...}`, and `@break{penalty}{...}`
for a break hint. A backslash quotes one symbol. Arguments are never parsed
as template source.

### Inline SVG for the web

Reuse one font backend across formulas. With `formula` and `font` as above:

```rust
let inline = font.render_inline(formula.to_math_list(), Style::Text);
let svg = inline.svg;
let baseline_from_top = inline.metrics.height; // em
```

Insert the SVG directly into HTML so it inherits CSS `color` and `font-size`.
It has no padding or background. The SVG sets `vertical-align` to minus the
depth; the total height is `metrics.height + metrics.depth`. Use `Style::Display`
for stacked sum and product limits even inside a line. You can also pass a
math list from `parser::parse` to `render_inline`.

### Responsive line breaking

Measure once and reuse the result when the available width changes:

```rust
use rustmath::mathlist::LineBreakOptions;

let measured = font.measure_inline(formula.to_math_list(), Style::Display);
let wide = font.render_wrapped(&measured, LineBreakOptions::new(36.0));
let narrow = font.render_wrapped(&measured, LineBreakOptions::new(16.0));
```

Widths, continuation indentation and line gaps are in em. In a browser, divide
the container's content width by its computed font size. The first baseline
stays aligned with surrounding text; depth includes all continuation lines.
For other backends use `MathList::measure` followed by `MeasuredMath::layout`.

The line breaker balances unused space against penalties for splitting at
relations, binary operators, separators and inside ordinary parentheses.
Use `expr.break_before(0)` to suggest an extra break, or `Math::Relation`
for an indivisible named relation. Scripts, fractions, radicals and explicit
`Math::delimited` groups stay intact. An indivisible run can exceed the requested
width; check `metrics.width` when choosing a fallback.

## WebDemo
Try it live at https://mirkootter.github.io/math-demo

By default, the generated images include the source as metadata. This leads to slightly larger
image files, but they can be edited: Just drag&drop them into the web demo.

Accents accept both Unicode (`ä`) and TeX commands such as `\ddot{a}`, `\hat{x}^2`,
`\widehat{abc}`, `\underline{x+y}`, and `\overbrace{x+y}^{n}`.
Use `\sqrt{x}` for a square root or `\sqrt[3]{x}` for an indexed root.
In display style, sums and products stack their limits, while integrals keep them
on the right. Use `\limits` or `\nolimits` immediately after the operator to override that.
Use `\mathrm{d}x` for upright math letters, `x=0\text{ if }t<0` for plain
text within a formula, and `\mbox{...}` when the text should stay full size in a script.
Text runs use the bundled math font and keep word spaces and punctuation. They are
single-line and don't expand TeX macros; use Unicode accents and escapes such as `\{` and `\%`.

Named operators such as `\sin`, `\log`, `\lim`, and `\max` use upright letters and
math operator spacing. Use `\operatorname{rank}` for a custom name or
`\operatorname*{arg\,max}_{x\in S}` for a name that stacks limits in display style.
Explicit spaces include `\,`, `\:`, `\;`, `\!`, `\quad`, and `\qquad`.

Use `&` between columns and `\\` between rows in `matrix`, `pmatrix`, `bmatrix`,
`Bmatrix`, `vmatrix`, `Vmatrix`, and `aligned`:

```tex
A=\begin{pmatrix}a&b\\c&d\end{pmatrix}
\qquad
\begin{aligned}x+y&=7\\x-y&=1\end{aligned}
```

To run the demo locally with stable Rust and [Trunk](https://trunkrs.dev/):

```sh
rustup target add wasm32-unknown-unknown
trunk serve
```

Open http://127.0.0.1:3000/math-demo/. Run `cargo test --workspace --locked` to test the workspace.

## Sample images
**Note:** The following images are taken from the `ci/test-images` folder and are therefore tested
by the CI. Therefore, the CI ensures that they match the current version.

![](ci/test-images/cauchy.png)

![](ci/test-images/basel.png)

![](ci/test-images/euler.png)

![](ci/test-images/euler-lagrange.png)

![](ci/test-images/gamma.png)

![](ci/test-images/minimal_surface.png)

![](ci/test-images/stokes.png)
