use base64::{engine::general_purpose::STANDARD, Engine as _};
use dioxus::prelude::*;

mod uploader;

fn generate_image_url(src: &str, include_metadata: bool, png: bool) -> Option<String> {
    if png {
        let data = rustmath::encode_png(src, include_metadata)?;
        Some(format!("data:image/png;base64,{}", STANDARD.encode(data)))
    } else {
        let data = rustmath::render_svg(src, include_metadata)?;
        Some(format!(
            "data:image/svg+xml;base64,{}",
            STANDARD.encode(data)
        ))
    }
}

fn main() {
    dioxus::launch(App);
}

#[component]
fn App() -> Element {
    let mut src = use_signal(|| None::<String>);
    let mut include_metadata = use_signal(|| true);
    let mut render_png = use_signal(|| true);
    let mut dragging = use_signal(|| false);
    let image_url = use_memo(move || {
        let src = src.read();
        generate_image_url(src.as_deref()?, include_metadata(), render_png())
    });

    rsx! {
        div {
            id: "rm-app",
            ondragover: move |event| {
                event.prevent_default();
                dragging.set(true);
            },
            ondragleave: move |_| dragging.set(false),
            ondrop: move |event| {
                event.prevent_default();
                dragging.set(false);
                let mut files = event.data_transfer().files();
                if files.len() == 1 {
                    spawn(uploader::load_source(files.remove(0), src));
                }
            },
            div {
                id: "rm-dropzone",
                class: if dragging() { "active" },
            }
            div {
                id: "rm-app-container",
                section {
                    class: "app",
                    h1 { "Demo" }
                    input {
                        r#type: "text",
                        value: src.read().as_deref().unwrap_or_default(),
                        oninput: move |event| {
                            let value = event.value();
                            src.set((!value.is_empty()).then_some(value));
                        },
                        placeholder: "Enter math code here",
                    }
                }
                div {
                    input {
                        r#type: "checkbox",
                        checked: include_metadata(),
                        onchange: move |event| include_metadata.set(event.checked()),
                        id: "include_metadata",
                    }
                    label {
                        r#for: "include_metadata",
                        "Include source as metadata"
                    }
                }
                div {
                    input {
                        r#type: "checkbox",
                        checked: render_png(),
                        onchange: move |event| render_png.set(event.checked()),
                        id: "render_png",
                    }
                    label {
                        r#for: "render_png",
                        "Render to PNG instead of SVG"
                    }
                }
                div {
                    class: "output",
                    if let Some(url) = image_url.read().as_ref() {
                        img { src: "{url}" }
                    }
                }
            }
        }
    }
}
