fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "selection",
            "pdf_status",
            "pdf_selection",
            "choose_pdfs",
            "clear_pdfs",
            "edit_pdf",
            "utility_selection",
            "choose_files",
            "clear_files",
            "hash_files",
            "preview_image",
            "choose_images",
            "clear_selection",
            "run_job",
            "cancel_job",
            "reveal_result",
            "license_text",
        ]));
    tauri_build::try_build(attributes).expect("Studio configuration must validate");
}
