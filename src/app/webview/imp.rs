use std::{
    cell::{Cell, RefCell},
    fs,
    time::{Duration, Instant},
};

use adw::subclass::prelude::*;
use gtk::{
    GestureClick,
    gdk::RGBA,
    gsk,
    glib::{self, clone},
    prelude::*,
};
use tracing::error;
use webkit::{
    AutoplayPolicy, CacheModel, MemoryPressureSettings, WebContext, WebView as WebKitWebView,
    WebsitePolicies, prelude::*,
};

use super::ext::SettingsExt;
use crate::utils;

/// How much memory (MB) the page may use before WebKit starts dropping pictures it isn't showing.
/// Without this it keeps every poster it ever drew, and a 4K home screen fills a 4 GB TV box.
fn page_memory_limit() -> u32 {
    let total = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|info| {
            let line = info.lines().find(|line| line.starts_with("MemTotal:"))?;
            line.split_whitespace().nth(1)?.parse::<u32>().ok()
        })
        .unwrap_or(4 * 1024 * 1024)
        / 1024;

    (total / 3).clamp(900, 2000)
}

fn web_context() -> WebContext {
    let mut memory = MemoryPressureSettings::new();
    // Thresholds are shares of the limit; the last one ends the page's process, and it reloads.
    memory.set_memory_limit(page_memory_limit());
    memory.set_kill_threshold(1.5);
    memory.set_strict_threshold(0.8);
    memory.set_conservative_threshold(0.6);
    memory.set_poll_interval(2.0);

    let context = WebContext::builder()
        .memory_pressure_settings(&memory)
        .build();
    // One app, not a browser with many pages to go back to.
    context.set_cache_model(CacheModel::DocumentBrowser);
    context
}

/// The menus are drawn with at most this many lines and stretched to the screen: at 4K they need
/// over 1 GB more. Video is drawn separately, at the screen's full resolution.
const MENU_LINES: f64 = 1080.0;

pub struct WebView {
    pub webview: WebKitWebView,
    /// How much the menus are stretched: 2 on a 4K screen, 1 up to 1080p.
    stretch: Cell<f64>,
    /// The interface size chosen in Stremio's settings: 1 is 100%.
    interface_scale: Cell<f64>,
}

impl Default for WebView {
    fn default() -> Self {
        let website_policies = WebsitePolicies::builder()
            .autoplay(AutoplayPolicy::Allow)
            .build();

        Self {
            webview: WebKitWebView::builder()
                .web_context(&web_context())
                .website_policies(&website_policies)
                .build(),
            stretch: Cell::new(1.0),
            interface_scale: Cell::new(1.0),
        }
    }
}

#[glib::object_subclass]
impl ObjectSubclass for WebView {
    const NAME: &'static str = "WebView";
    type Type = super::WebView;
    type ParentType = gtk::Box;
}

impl ObjectImpl for WebView {
    fn constructed(&self) {
        self.parent_constructed();

        let object = self.obj();

        self.webview.set_vexpand(true);
        self.webview.set_hexpand(true);
        self.webview
            .set_background_color(&RGBA::new(0.0, 0.0, 0.0, 0.0));

        if let Some(settings) = WebViewExt::settings(&self.webview) {
            settings.set_enable_media(true);
            settings.set_enable_media_capabilities(false);
            settings.set_enable_media_stream(false);
            settings.set_enable_webaudio(false);
            settings.set_javascript_can_access_clipboard(true);

            // https://github.com/Stremio/stremio-linux-shell/issues/170
            //
            // Not applied on the NVIDIA proprietary driver: with TextureMapper, the web process
            // leaks one sync_file fd per composited frame until it hits RLIMIT_NOFILE (1024),
            // at which point GPU fence creation fails and the UI freezes.
            if webkit::functions::major_version() == 2
                && webkit::functions::minor_version() == 54
                && !utils::is_nvidia_gl_driver()
            {
                // Use TextureMapper instead of Skia for layer composition
                if let Some(compositor) = settings.find_feature("UseSkiaForComposition") {
                    settings.set_feature_enabled(&compositor, false);
                }

                // Disable damage tracking for compositing to repaint the entire view.
                if let Some(damage_tracking) =
                    settings.find_feature("UseDamagingInformationForCompositing")
                {
                    settings.set_feature_enabled(&damage_tracking, false);
                }
            }
        }

        // The page's process ended (too much memory, or a crash): load it again. If that keeps
        // happening, close instead of flashing forever; StreamTV is behind this window.
        let ends = RefCell::new(Vec::<Instant>::new());
        self.webview
            .connect_web_process_terminated(move |webview, reason| {
                error!("The page's process ended: {reason:?}");

                let mut ends = ends.borrow_mut();
                ends.retain(|at| at.elapsed() < Duration::from_secs(60));
                ends.push(Instant::now());

                if ends.len() < 3 {
                    webview.reload();
                } else {
                    std::process::exit(70);
                }
            });

        let gesture = GestureClick::new();
        gesture.set_button(0);
        gesture.connect_pressed(clone!(
            #[weak(rename_to = webview)]
            self.webview,
            move |gesture, _, _, _| {
                let button = gesture.current_button();
                match button {
                    8 => webview.go_back(),
                    9 => webview.go_forward(),
                    _ => {}
                }
            }
        ));
        self.webview.add_controller(gesture);

        object.append(&self.webview);
        // Placed by size_allocate below instead.
        object.set_layout_manager(None::<gtk::LayoutManager>);
    }
}

impl WebView {
    pub fn set_interface_scale(&self, scale: f64) {
        self.interface_scale.set(scale);
        self.update_zoom();
    }

    /// Fewer, larger pixels, but the same layout as without stretching.
    fn update_zoom(&self) {
        self.webview
            .set_zoom_level(self.interface_scale.get() / self.stretch.get());
    }
}

impl WidgetImpl for WebView {
    fn measure(&self, orientation: gtk::Orientation, for_size: i32) -> (i32, i32, i32, i32) {
        self.webview.measure(orientation, for_size)
    }

    fn size_allocate(&self, width: i32, height: i32, _baseline: i32) {
        let screen_scale = self
            .obj()
            .native()
            .and_then(|native| native.surface())
            .map_or(1.0, |surface| surface.scale());
        let stretch = (f64::from(height) * screen_scale / MENU_LINES).max(1.0);

        if (stretch - self.stretch.get()).abs() > 0.001 {
            self.stretch.set(stretch);
            self.update_zoom();
        }

        self.webview.allocate(
            (f64::from(width) / stretch).ceil() as i32,
            (f64::from(height) / stretch).ceil() as i32,
            -1,
            Some(gsk::Transform::new().scale(stretch as f32, stretch as f32)),
        );
    }
}

impl BoxImpl for WebView {}
