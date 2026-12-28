pub const APP_ID: &str = match cfg!(debug_assertions) {
    true => "com.mattbothell.StremioTV.Devel",
    false => "com.mattbothell.StremioTV",
};
pub const APP_NAME: &str = "Stremio TV";
pub const URI_SCHEME: &str = "stremio://";
pub const STYLE: &str = include_str!("style.css");
