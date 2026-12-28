pub const DATA_DIR: &str = "stremio-tv";

pub const GETTEXT_DOMAIN: &str = "stremio";
pub const GETTEXT_DIR_FLATPAK: &str = "/app/share/locale";

/// The TV screens (the stremio-tv-web fork). Like upstream, they load through the streaming
/// server, so the page and the server share an address.
pub const STARTUP_URL: &str =
    "http://127.0.0.1:11470/proxy/d=https%3A%2F%2Fmattbothell.github.io/stremio-tv-web/";
pub const IPC_KEY: &str = "LINUX";
