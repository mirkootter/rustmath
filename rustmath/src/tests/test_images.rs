use std::io::Cursor;

fn decode_png(data: &[u8]) -> (png::OutputInfo, Vec<u8>) {
    let mut reader = png::Decoder::new(Cursor::new(data)).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    pixels.truncate(info.buffer_size());
    (info, pixels)
}

fn test_png_image(png: &[u8]) {
    let source = crate::get_source_from_png_metadata(png).unwrap();
    let encoded = crate::encode_png(&source, true).unwrap();
    assert_eq!(
        crate::get_source_from_png_metadata(&encoded).as_deref(),
        Some(source.as_str()),
    );

    // PNG encoder updates can change the compressed bytes without changing the image.
    let (expected_info, expected_pixels) = decode_png(png);
    let (actual_info, actual_pixels) = decode_png(&encoded);
    assert_eq!(
        (
            expected_info.width,
            expected_info.height,
            expected_info.color_type,
            expected_info.bit_depth
        ),
        (
            actual_info.width,
            actual_info.height,
            actual_info.color_type,
            actual_info.bit_depth
        ),
        "{source}",
    );
    assert!(
        expected_pixels == actual_pixels,
        "Rendered pixels differ for {source}"
    );
}

#[test]
fn test_images() {
    test_png_image(include_bytes!("../../../ci/test-images/basel.png"));
    test_png_image(include_bytes!("../../../ci/test-images/cauchy.png"));
    test_png_image(include_bytes!("../../../ci/test-images/euler.png"));
    test_png_image(include_bytes!("../../../ci/test-images/euler-lagrange.png"));
    test_png_image(include_bytes!("../../../ci/test-images/gamma.png"));
    test_png_image(include_bytes!(
        "../../../ci/test-images/minimal_surface.png"
    ));
    test_png_image(include_bytes!("../../../ci/test-images/parse_error.png"));
    test_png_image(include_bytes!("../../../ci/test-images/stokes.png"));
}

#[test]
fn png_accent_spellings_share_pixels_and_keep_their_source() {
    let expected = crate::render_string("ä").unwrap();
    for source in ["ä", "a\u{0308}", r"\ddot{a}"] {
        assert_eq!(crate::render_string(source).unwrap(), expected);
        let png = crate::encode_png(source, true).unwrap();
        assert_eq!(
            crate::get_source_from_metadata(&png).as_deref(),
            Some(source)
        );
    }
}

#[test]
fn indexed_radicals_render_to_png() {
    let square = crate::render_string(r"\sqrt{\frac{a}{b}}").unwrap();
    let source = r"\sqrt[3]{\frac{a}{b}}";
    let png = crate::encode_png(source, true).unwrap();
    let (info, _) = decode_png(&png);
    assert!(info.width > square.width());
    assert_eq!(
        crate::get_source_from_metadata(&png).as_deref(),
        Some(source)
    );
    assert!(crate::render_string(r"\sqrt{}").is_some());
}

#[test]
fn grids_and_empty_spacing_render_to_png() {
    let source = r"\begin{pmatrix}a&b\\c&d\end{pmatrix}";
    let png = crate::encode_png(source, true).unwrap();
    assert_eq!(
        crate::get_source_from_metadata(&png).as_deref(),
        Some(source)
    );
    let (info, _) = decode_png(&png);
    assert!(info.width > 50 && info.height > 50);
    assert!(crate::render_string(r"\!\!\frac{\!}{\!}").is_some());
}
