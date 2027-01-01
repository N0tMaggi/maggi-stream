//! Everything the page can ask for. `async` commands run on worker threads, so
//! blocking on the network or on mpv does not freeze the window.

pub mod captions;
pub mod jellyfin;
pub mod player;
pub mod preload;
pub mod together;
pub mod updates;
pub mod window;
