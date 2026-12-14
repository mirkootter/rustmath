mod test_generated_sources;

#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_accents;

#[cfg(all(feature = "png", feature = "embedded-font"))]
mod test_images;
