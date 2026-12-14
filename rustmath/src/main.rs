fn main() {
    #[cfg(all(feature = "png", feature = "embedded-font"))]
    {
        let src = "\\int\\sum x+\\mathop{log}y=2\\mitalpha";
        rustmath::save_png(src, true, "image.png");
    }
}
