fn main() {
    // Only listed commands get a permission, and only capabilities/main.json grants them.
    let commands = tauri_build::AppManifest::new().commands(&[
        "server_address",
        "connect_server",
        "server_name",
        "session",
        "sign_in",
        "sign_out",
        "jellyfin_request",
        "player_open",
        "player_close",
        "player_load",
        "player_control",
        "player_enhance",
        "player_compare",
        "player_place",
        "player_pop_out",
        "player_capabilities",
        "player_stats",
        "player_media",
        "set_fullscreen",
        "window_action",
        "window_maximized",
        "check_for_update",
        "dismiss_update",
        "open_update_page",
        "download_update",
        "cancel_update",
        "install_update",
        "caption_model",
        "download_caption_model",
        "cancel_caption_model",
        "remove_caption_model",
        "player_captions",
        "configure_preload",
        "preload_status",
        "preload_season",
        "remove_preloaded_season",
        "clear_preloaded",
    ]);
    if let Err(error) =
        tauri_build::try_build(tauri_build::Attributes::new().app_manifest(commands))
    {
        println!("cargo:warning={error:#}");
        std::process::exit(1);
    }
}
