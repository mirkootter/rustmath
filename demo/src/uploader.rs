use dioxus::{html::FileData, prelude::*};

pub async fn load_source(file: FileData, mut src: Signal<Option<String>>) {
    let Ok(data) = file.read_bytes().await else {
        return;
    };

    if let Some(source) = rustmath::get_source_from_metadata(&data) {
        src.set(Some(source));
    } else if let Some(window) = web_sys::window() {
        let _ = window.alert_with_message("Unsupported file.");
    }
}
