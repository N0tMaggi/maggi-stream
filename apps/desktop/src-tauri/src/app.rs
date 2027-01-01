use std::time::Duration;

use maggi_jellyfin::SessionStore;
use maggi_preload::Preloader;
use maggi_together::Together;
use maggi_updates::{Edition, Updates};
use tauri::webview::{Color, NewWindowResponse, PageLoadEvent};
use tauri::{App, Manager, Url, WebviewWindowBuilder, WindowEvent};

use crate::captions::CaptionHost;
use crate::commands::{captions, jellyfin, player, preload, together, updates, window};
use crate::media_protocol;
use crate::platform;
use crate::player::PlayerHost;
use crate::session::SessionState;
use crate::together::GroupPage;

const TRANSPARENT: Color = Color(0, 0, 0, 0);
const LEAVE_PATIENCE: Duration = Duration::from_secs(3);

pub fn run() -> tauri::Result<()> {
    let app = tauri::Builder::default()
        .manage(SessionState::load(SessionStore::new(
            "maggi-stream/desktop",
        )))
        .manage(PlayerHost::new())
        .register_asynchronous_uri_scheme_protocol(media_protocol::SCHEME, media_protocol::handle)
        .invoke_handler(tauri::generate_handler![
            jellyfin::server_address,
            jellyfin::connect_server,
            jellyfin::server_name,
            jellyfin::session,
            jellyfin::sign_in,
            jellyfin::sign_out,
            jellyfin::jellyfin_request,
            player::player_open,
            player::player_close,
            player::player_load,
            player::player_control,
            player::player_enhance,
            player::player_compare,
            player::player_place,
            player::player_pop_out,
            player::player_capabilities,
            player::player_stats,
            player::player_media,
            window::set_fullscreen,
            window::window_action,
            window::window_maximized,
            updates::check_for_update,
            updates::dismiss_update,
            updates::open_update_page,
            updates::download_update,
            updates::cancel_update,
            updates::install_update,
            captions::caption_model,
            captions::download_caption_model,
            captions::cancel_caption_model,
            captions::remove_caption_model,
            captions::player_captions,
            preload::configure_preload,
            preload::preload_status,
            preload::preload_season,
            preload::remove_preloaded_season,
            preload::clear_preloaded,
            together::together_events,
            together::together_groups,
            together::create_group,
            together::join_group,
            together::leave_group,
            together::group_request,
            together::give_up_title,
        ])
        .setup(|app| {
            let data = app.path().app_local_data_dir()?;
            app.manage(Updates::load(data.join("updates.json"), Edition::Standard));
            app.manage(Preloader::open(data.join("episodes")));
            app.manage(CaptionHost::new(data));
            let page = GroupPage::default();
            app.manage(page.clone());
            app.manage(Together::new(move |event| page.send(event)));
            jellyfin::use_client(
                app.state::<SessionState>().signed_in().ok(),
                &app.state::<Preloader>(),
                &app.state::<Together>(),
            );
            Ok(open_window(app)?)
        })
        .on_window_event(|window, event| {
            let recheck_display = match event {
                // The window of mpv belongs to another process. If it is still inside
                // when the main window is destroyed, the app does not end.
                WindowEvent::CloseRequested { .. } => {
                    let _ = window.hide();
                    window.state::<Together>().leave();
                    window.state::<PlayerHost>().shut_down();
                    // The process ends next, the group still has to hear about it.
                    return window.state::<Together>().close(LEAVE_PATIENCE);
                }
                WindowEvent::Resized(_) | WindowEvent::Moved(_) => false,
                // HDR may have been switched in the Windows settings meanwhile.
                WindowEvent::ScaleFactorChanged { .. } | WindowEvent::Focused(true) => true,
                _ => return,
            };
            window
                .state::<PlayerHost>()
                .window_changed(window, recheck_display);
        })
        .build(tauri::generate_context!())?;
    app.run(|_, _| ());
    Ok(())
}

fn open_window(app: &App) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.first() else {
        return Err(tauri::Error::WindowNotFound);
    };
    let dev_url = app
        .config()
        .build
        .dev_url
        .clone()
        .filter(|_| tauri::is_dev());
    let window = platform::window_options(WebviewWindowBuilder::from_config(app, config)?)
        // The page is the only document that may ever be shown.
        .on_navigation(move |url| is_own_page(url, dev_url.as_ref()))
        .on_new_window(|_, _| NewWindowResponse::Deny)
        .on_page_load(|window, payload| match payload.event() {
            // After a reload nobody knows the old player any more. Its group stays, and the
            // new page offers to watch again.
            PageLoadEvent::Started => {
                window.state::<PlayerHost>().shut_down();
                window.state::<Preloader>().stopped();
            }
            // Shown once there is something to see.
            PageLoadEvent::Finished => {
                let _ = window.show();
            }
        })
        .build()?;
    platform::prepare_window(&window)?;
    // Only the webview, the window behind it stays dark.
    window.as_ref().set_background_color(Some(TRANSPARENT))
}

fn is_own_page(url: &Url, dev_url: Option<&Url>) -> bool {
    (url.scheme(), url.host_str().unwrap_or_default()) == platform::PAGE_ORIGIN
        || dev_url.is_some_and(|dev| dev.origin() == url.origin())
}
