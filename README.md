# rustmath
**Important:** This project is currently under heavy development and not production ready yet.

Simple and lightweight math formular renderer.

Features:
* OpenType Math support
* WASM compatible
* Renders PNG and SVG files, optionally with source included as metadata
* Library, embeddable into any rust application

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
