fn main() {
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[
            "selection",
            "animation_selection",
            "choose_animation",
            "preview_animation",
            "save_animation_frame",
            "save_animation_frames",
            "subscribe_image_drop",
            "enable_image_drop",
            "cancel_image_drop",
            "utility_selection",
            "choose_files",
            "clear_files",
            "hash_files",
            "preview_image",
            "choose_images",
            "choose_watermark",
            "choose_output_directory",
            "clear_selection",
            "run_job",
            "preview_edits",
            "extract_palette",
            "inspect_image_metadata",
            "cancel_job",
            "reveal_result",
            "license_text",
        ]));
    tauri_build::try_build(attributes).expect("Studio configuration must validate");
}
