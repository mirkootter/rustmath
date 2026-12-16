mod test_generated_sources;

#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_accents;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_expression;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_grids;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_inline;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_limits;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_radicals;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_scripts;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_spacing;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_text;
#[cfg(all(feature = "svg", feature = "embedded-font"))]
mod test_wrapping;

#[cfg(all(feature = "png", feature = "embedded-font"))]
mod test_images;
