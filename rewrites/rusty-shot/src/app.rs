//! The eframe app (native egui renderer, no webview): one window that is hidden while idle and
//! becomes the region overlay, the editor, or a small panel for settings and messages.
//!
//! Idle: nothing repaints continuously. Tray, hotkey and capture events send a message on a
//! channel, then call `request_repaint()` (and show the window when needed), so the hidden
//! window wakes only for them. Messages are handled in [`eframe::App::logic`], which eframe
//! also runs while the window is hidden (on Windows too), so a hidden window can show itself.

use crate::actions::{self, EditorAction, Key, Mods};
use crate::annotate::{
    DEFAULT_COLOR, DEFAULT_WIDTH, Document, HIGHLIGHTER_ALPHA, HIGHLIGHTER_WIDTH_FACTOR, History,
    MAX_WIDTH, MIN_WIDTH, Rgba, Shape, ShapeKind, Tool, text_size,
};
use crate::capture::{self, CaptureError, Captured, DESKTOP_IN_POINTS};
use crate::clipboard::Clipboard;
use crate::export;
use crate::geometry::{self, MonitorRect, Pt, RectF, View};
use crate::hotkey::{self, HotkeyError, Hotkeys};
use crate::messages::{self, APP_NAME, ErrorKind, Message, Platform};
use crate::settings::{self, Settings};
use crate::tray;
use eframe::egui::{
    self, Color32, ColorImage, Context, Pos2, Rect, Sense, Stroke, TextureHandle, TextureOptions,
    Vec2, ViewportCommand,
};
use image::RgbaImage;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PRESETS: [Rgba; 6] = [
    DEFAULT_COLOR,
    [245, 160, 20, 255],
    [250, 220, 30, 255],
    [40, 170, 70, 255],
    [30, 110, 230, 255],
    [20, 20, 20, 255],
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureMode {
    Region,
    Full,
}

enum AppEvent {
    Captured(CaptureMode, Result<Captured, CaptureError>),
    /// A capture was asked for while the editor holds unsaved markup.
    ConfirmDiscard(CaptureMode),
    OpenSettings,
    Error(ErrorKind),
}

/// Set while a capture runs. Cleared when the guard drops, on the capture thread itself, so it
/// resets even if no frame ever runs to handle the result.
struct Busy(Arc<AtomicBool>);

impl Busy {
    /// The guard, or `None` when a capture is already running.
    fn start(flag: &Arc<AtomicBool>) -> Option<Busy> {
        (!flag.swap(true, Ordering::SeqCst)).then(|| Busy(flag.clone()))
    }
}

impl Drop for Busy {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Shared with the tray, hotkey and capture threads.
#[derive(Clone)]
struct Waker {
    ctx: Context,
    tx: Arc<Mutex<Sender<AppEvent>>>,
    visible: Arc<AtomicBool>,
    capturing: Arc<AtomicBool>,
    /// True while the editor shows markup that was neither copied nor saved.
    unsaved: Arc<AtomicBool>,
}

impl Waker {
    fn send(&self, ev: AppEvent, show: bool) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(ev);
        }
        if show {
            self.ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        }
        self.ctx.request_repaint();
    }

    /// A capture asked for from the hotkey or the tray. With unsaved markup in the editor, asks
    /// "Discard this screenshot?" first; otherwise captures.
    fn request_capture(&self, mode: CaptureMode) {
        if self.unsaved.load(Ordering::SeqCst) {
            self.send(AppEvent::ConfirmDiscard(mode), true);
        } else {
            self.start_capture(mode);
        }
    }

    /// Hides the app's window if shown, captures on a worker thread, then wakes the UI. Does
    /// nothing while another capture runs.
    fn start_capture(&self, mode: CaptureMode) {
        let Some(busy) = Busy::start(&self.capturing) else {
            return;
        };
        let was_visible = self.visible.load(Ordering::SeqCst);
        if was_visible {
            self.ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            self.ctx.request_repaint();
        }
        let waker = self.clone();
        std::thread::spawn(move || {
            let _busy = busy;
            if was_visible {
                std::thread::sleep(Duration::from_millis(300));
            }
            let result = capture::capture_under_cursor();
            let layout = match &result {
                Ok(c) => Layout::for_capture(mode, c),
                Err(_) => Layout::Panel,
            };
            for cmd in layout_commands(&layout, waker.ctx.pixels_per_point()) {
                waker.ctx.send_viewport_cmd(cmd);
            }
            waker.send(AppEvent::Captured(mode, result), true);
        });
    }
}

/// Window placement for each screen. Monitors are kept in desktop units and converted with
/// the window's current scale only when the commands are made (see
/// [`geometry::monitor_in_window_points`]).
#[derive(Debug, Clone, Copy, PartialEq)]
enum Layout {
    Hidden,
    Overlay(MonitorRect),
    Editor {
        monitor: MonitorRect,
        /// The image's size as a share of the monitor's (1.0 for a full screen).
        image: Vec2,
    },
    Panel,
}

impl Layout {
    fn for_capture(mode: CaptureMode, c: &Captured) -> Self {
        match mode {
            CaptureMode::Region => Layout::Overlay(c.monitor),
            CaptureMode::Full => Layout::Editor {
                monitor: c.monitor,
                image: Vec2::splat(1.0),
            },
        }
    }
}

/// The monitor's position and size in points of a window whose scale is `window_scale`.
fn monitor_points(m: &MonitorRect, window_scale: f32) -> (Vec2, Vec2) {
    let r = geometry::monitor_in_window_points(m, DESKTOP_IN_POINTS, window_scale);
    (
        Vec2::new(r.min.x, r.min.y),
        Vec2::new(r.width(), r.height()),
    )
}

/// The commands that place the window for `layout`; `window_scale` is the window's current
/// pixels per point.
fn layout_commands(layout: &Layout, window_scale: f32) -> Vec<ViewportCommand> {
    use egui::viewport::WindowLevel;
    match layout {
        Layout::Hidden => vec![ViewportCommand::Visible(false)],
        Layout::Overlay(m) => {
            let (origin, size) = monitor_points(m, window_scale);
            vec![
                ViewportCommand::Decorations(false),
                ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop),
                ViewportCommand::OuterPosition(origin.to_pos2()),
                ViewportCommand::InnerSize(size),
                ViewportCommand::Visible(true),
                ViewportCommand::Focus,
            ]
        }
        Layout::Editor { monitor, image } => {
            let (origin, monitor) = monitor_points(monitor, window_scale);
            let max = (monitor * 0.9).max(Vec2::new(640.0, 400.0));
            let want = monitor * *image + Vec2::new(24.0, 72.0);
            let size = want.max(Vec2::new(720.0, 420.0)).min(max);
            let pos = origin + ((monitor - size) * 0.5).max(Vec2::ZERO);
            vec![
                ViewportCommand::Decorations(true),
                ViewportCommand::WindowLevel(WindowLevel::Normal),
                ViewportCommand::InnerSize(size),
                ViewportCommand::OuterPosition(pos.to_pos2()),
                ViewportCommand::Title(APP_NAME.to_string()),
                ViewportCommand::Visible(true),
                ViewportCommand::Focus,
            ]
        }
        Layout::Panel => vec![
            ViewportCommand::Decorations(true),
            ViewportCommand::WindowLevel(WindowLevel::Normal),
            ViewportCommand::InnerSize(Vec2::new(480.0, 300.0)),
            ViewportCommand::Title(APP_NAME.to_string()),
            ViewportCommand::Visible(true),
            ViewportCommand::Focus,
        ],
    }
}

/// The size of a `part` of a captured image as a share of the `full` image, per axis.
fn image_share(part: (u32, u32), full: (u32, u32)) -> Vec2 {
    Vec2::new(
        part.0 as f32 / full.0.max(1) as f32,
        part.1 as f32 / full.1.max(1) as f32,
    )
}

/// Shows the window, restores it if minimised and gives it focus.
fn bring_to_front_commands() -> Vec<ViewportCommand> {
    vec![
        ViewportCommand::Visible(true),
        ViewportCommand::Minimized(false),
        ViewportCommand::Focus,
    ]
}

struct Overlay {
    captured: Captured,
    texture: TextureHandle,
    /// Drag start and latest position, in screen points.
    selection: Option<(Pos2, Pos2)>,
    /// How often the overlay was placed again after landing off its monitor.
    replaced: u8,
}

/// At most this many extra placements per overlay, in case a window manager refuses one.
const MAX_REPLACEMENTS: u8 = 4;

struct TextEditing {
    pos: Pt,
    text: String,
    index: Option<usize>,
    color: Rgba,
    width: f32,
    focused: bool,
}

struct Drag {
    start: Pt,
    current: Pt,
    points: Vec<Pt>,
}

struct Editor {
    base: RgbaImage,
    history: History,
    tool: Tool,
    color: Rgba,
    width: f32,
    texture: Option<TextureHandle>,
    rendered: Option<u64>,
    drag: Option<Drag>,
    text: Option<TextEditing>,
    notice: Option<(String, Instant)>,
    /// The history revision last copied or saved.
    sent: Option<u64>,
}

impl Editor {
    /// An editor for `base`, captured on a display with scale `scale`.
    fn new(base: RgbaImage, scale: f32) -> Self {
        let doc = Document::new(base.width(), base.height()).with_scale(scale);
        Self {
            base,
            history: History::new(doc),
            tool: Tool::Arrow,
            color: DEFAULT_COLOR,
            width: DEFAULT_WIDTH,
            texture: None,
            rendered: None,
            drag: None,
            text: None,
            notice: None,
            sent: None,
        }
    }

    fn exported(&self) -> RgbaImage {
        export::export(&self.base, self.history.doc())
    }

    /// True when there is markup (or text being typed) that was not copied or saved since it
    /// last changed.
    fn has_unsaved_markup(&self) -> bool {
        let typing = self
            .text
            .as_ref()
            .is_some_and(|t| !t.text.trim().is_empty());
        let changed = self.history.can_undo() && self.sent != Some(self.history.revision());
        typing || changed
    }

    /// Marks the current markup as copied or saved.
    fn mark_sent(&mut self) {
        self.sent = Some(self.history.revision());
    }
}

enum Screen {
    Hidden,
    Overlay(Box<Overlay>),
    Editor(Box<Editor>),
    Panel,
}

struct SettingsForm {
    hotkey: String,
    folder: String,
    error: Option<String>,
}

pub struct App {
    waker: Waker,
    rx: Receiver<AppEvent>,
    platform: Platform,
    settings: Settings,
    settings_path: Option<PathBuf>,
    hotkeys: Hotkeys,
    hotkey_id: Arc<AtomicU32>,
    hotkey_unavailable: bool,
    clipboard: Clipboard,
    screen: Screen,
    messages: Vec<Message>,
    form: Option<SettingsForm>,
    /// A capture waiting for "Discard this screenshot?" to be answered.
    confirm: Option<CaptureMode>,
    #[cfg(not(target_os = "linux"))]
    _tray: Option<tray_icon::TrayIcon>,
}

fn to_color32(c: Rgba) -> Color32 {
    Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3])
}

fn pt(p: Pos2) -> Pt {
    Pt::new(p.x, p.y)
}

fn pos(p: Pt) -> Pos2 {
    Pos2::new(p.x, p.y)
}

fn rectf(r: Rect) -> RectF {
    RectF::from_drag(pt(r.min), pt(r.max))
}

fn to_rect(r: RectF) -> Rect {
    Rect::from_min_max(pos(r.min), pos(r.max))
}

fn color_image(img: &RgbaImage) -> ColorImage {
    ColorImage::from_rgba_unmultiplied([img.width() as usize, img.height() as usize], img.as_raw())
}

/// Loads the settings on start. When `path` has no settings yet, the settings at `legacy` (from
/// before 0.2.0) are copied there first; a failed copy becomes a warning and the defaults.
fn startup_settings(path: Option<&Path>, legacy: Option<&Path>) -> (Settings, Option<String>) {
    let Some(path) = path else {
        return (Settings::default(), None);
    };
    let migrated = match legacy {
        Some(old) => settings::migrate_settings(old, path),
        None => Ok(settings::Migration::NothingToCopy),
    };
    let (settings, warning) = settings::load_from(path);
    match migrated {
        Ok(_) => (settings, warning),
        Err(e) => {
            let note = format!("Could not copy the earlier settings ({e}).");
            let warning = Some(match warning {
                Some(w) => format!("{note} {w}"),
                None => format!("{note} Using the default settings."),
            });
            (settings, warning)
        }
    }
}

/// Starts the app: no visible window, a tray icon and the hotkey.
pub fn run() -> eframe::Result {
    let size = 64;
    let viewport = egui::ViewportBuilder::default()
        .with_title(APP_NAME)
        .with_app_id(crate::settings::APP_ID)
        .with_visible(false)
        .with_inner_size([480.0, 300.0])
        .with_taskbar(false)
        .with_icon(egui::IconData {
            rgba: crate::icon::rgba(size),
            width: size,
            height: size,
        });
    let options = eframe::NativeOptions {
        viewport,
        run_and_return: false,
        event_loop_builder: event_loop_hook(),
        ..Default::default()
    };
    eframe::run_native(APP_NAME, options, Box::new(|cc| Ok(Box::new(App::new(cc)))))
}

/// On Linux, use X11 (XWayland on Wayland sessions) when available: it supports hiding,
/// positioning and borderless overlays consistently.
#[cfg(target_os = "linux")]
fn event_loop_hook() -> Option<eframe::EventLoopBuilderHook> {
    std::env::var_os("DISPLAY")?;
    Some(Box::new(|builder| {
        use winit::platform::x11::EventLoopBuilderExtX11;
        builder.with_x11();
    }))
}

#[cfg(not(target_os = "linux"))]
fn event_loop_hook() -> Option<eframe::EventLoopBuilderHook> {
    None
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = cc.egui_ctx.clone();
        let (tx, rx) = channel();
        let waker = Waker {
            ctx: ctx.clone(),
            tx: Arc::new(Mutex::new(tx)),
            visible: Arc::new(AtomicBool::new(false)),
            capturing: Arc::new(AtomicBool::new(false)),
            unsaved: Arc::new(AtomicBool::new(false)),
        };
        let wayland = hotkey::is_wayland();
        let platform = Platform::detect(wayland);
        let settings_path = settings::config_path();
        let (settings, warning) = startup_settings(
            settings_path.as_deref(),
            settings::legacy_config_path().as_deref(),
        );
        let mut messages = Vec::new();
        if let Some(w) = warning {
            messages.push(messages::message(platform, &ErrorKind::SettingsWarning(w)));
        }

        let mut hotkeys = Hotkeys::new();
        let hotkey_id = Arc::new(AtomicU32::new(0));
        let mut hotkey_unavailable = false;
        match hotkeys.register(&settings.hotkey) {
            Ok(id) => hotkey_id.store(id, Ordering::SeqCst),
            Err(e) => {
                hotkey_unavailable = e == HotkeyError::Unavailable;
                messages.push(hotkey_message(platform, &settings.hotkey, e));
            }
        }

        {
            let waker = waker.clone();
            let id = hotkey_id.clone();
            global_hotkey::GlobalHotKeyEvent::set_event_handler(Some(
                move |e: global_hotkey::GlobalHotKeyEvent| {
                    if e.state == global_hotkey::HotKeyState::Pressed
                        && e.id == id.load(Ordering::SeqCst)
                    {
                        waker.request_capture(CaptureMode::Region);
                    }
                },
            ));
        }
        {
            let waker = waker.clone();
            tray_icon::menu::MenuEvent::set_event_handler(Some(
                move |e: tray_icon::menu::MenuEvent| match e.id.0.as_str() {
                    tray::ID_CAPTURE_REGION => waker.request_capture(CaptureMode::Region),
                    tray::ID_CAPTURE_FULL => waker.request_capture(CaptureMode::Full),
                    tray::ID_SETTINGS => {
                        if !waker.visible.load(Ordering::SeqCst) {
                            for cmd in layout_commands(&Layout::Panel, waker.ctx.pixels_per_point())
                            {
                                waker.ctx.send_viewport_cmd(cmd);
                            }
                        }
                        waker.send(AppEvent::OpenSettings, true);
                    }
                    tray::ID_QUIT => std::process::exit(0),
                    _ => {}
                },
            ));
        }

        #[cfg(target_os = "linux")]
        {
            let waker = waker.clone();
            tray::spawn_linux(hotkey_unavailable, move |e| {
                for cmd in layout_commands(&Layout::Panel, waker.ctx.pixels_per_point()) {
                    waker.ctx.send_viewport_cmd(cmd);
                }
                waker.send(AppEvent::Error(ErrorKind::TrayFailed(e)), true);
            });
        }
        // macOS and Windows: a failure is reported like on Linux, through the event channel,
        // so it is shown in the panel on the first update.
        #[cfg(not(target_os = "linux"))]
        let tray = match tray::build(hotkey_unavailable) {
            Ok(t) => Some(t),
            Err(e) => {
                waker.send(AppEvent::Error(ErrorKind::TrayFailed(e)), true);
                None
            }
        };

        let mut app = Self {
            waker,
            rx,
            platform,
            settings,
            settings_path,
            hotkeys,
            hotkey_id,
            hotkey_unavailable,
            clipboard: Clipboard::default(),
            screen: Screen::Hidden,
            messages,
            form: None,
            confirm: None,
            #[cfg(not(target_os = "linux"))]
            _tray: tray,
        };
        if !app.messages.is_empty() {
            app.set_screen(&ctx, Screen::Panel, Layout::Panel);
        }
        app
    }

    fn set_screen(&mut self, ctx: &Context, screen: Screen, layout: Layout) {
        let visible = !matches!(screen, Screen::Hidden);
        self.screen = screen;
        self.confirm = None;
        self.waker.visible.store(visible, Ordering::SeqCst);
        self.update_unsaved();
        for cmd in layout_commands(&layout, ctx.pixels_per_point()) {
            ctx.send_viewport_cmd(cmd);
        }
        ctx.request_repaint();
    }

    /// Tells the hotkey and tray threads whether a capture must ask before discarding.
    fn update_unsaved(&self) {
        let unsaved = matches!(&self.screen, Screen::Editor(e) if e.has_unsaved_markup());
        self.waker.unsaved.store(unsaved, Ordering::SeqCst);
    }

    /// Back to idle, or to the panel while messages or settings are open. Drops images.
    fn close_screen(&mut self, ctx: &Context) {
        if self.messages.is_empty() && self.form.is_none() {
            self.set_screen(ctx, Screen::Hidden, Layout::Hidden);
        } else {
            self.set_screen(ctx, Screen::Panel, Layout::Panel);
        }
    }

    fn show_error(&mut self, kind: ErrorKind) {
        self.messages.push(messages::message(self.platform, &kind));
    }

    fn handle_event(&mut self, ctx: &Context, ev: AppEvent) {
        match ev {
            AppEvent::Captured(mode, result) => match result {
                Ok(c) => {
                    let layout = Layout::for_capture(mode, &c);
                    let screen = match mode {
                        CaptureMode::Region => {
                            let texture = ctx.load_texture(
                                "capture",
                                color_image(&c.image),
                                TextureOptions::LINEAR,
                            );
                            Screen::Overlay(Box::new(Overlay {
                                captured: c,
                                texture,
                                selection: None,
                                replaced: 0,
                            }))
                        }
                        CaptureMode::Full => {
                            Screen::Editor(Box::new(Editor::new(c.image, c.monitor.scale)))
                        }
                    };
                    self.set_screen(ctx, screen, layout);
                }
                Err(e) => {
                    let kind = match e {
                        CaptureError::PermissionDenied => ErrorKind::CapturePermission,
                        CaptureError::Failed(s) => ErrorKind::CaptureFailed(s),
                    };
                    self.show_error(kind);
                    self.set_screen(ctx, Screen::Panel, Layout::Panel);
                }
            },
            AppEvent::ConfirmDiscard(mode) => {
                if matches!(self.screen, Screen::Editor(_)) {
                    self.confirm = Some(mode);
                    for cmd in bring_to_front_commands() {
                        ctx.send_viewport_cmd(cmd);
                    }
                } else {
                    self.waker.start_capture(mode);
                }
            }
            AppEvent::OpenSettings => {
                self.form = Some(SettingsForm {
                    hotkey: self.settings.hotkey.clone(),
                    folder: self.settings.save_folder.display().to_string(),
                    error: None,
                });
                if matches!(self.screen, Screen::Hidden | Screen::Overlay(_)) {
                    self.set_screen(ctx, Screen::Panel, Layout::Panel);
                }
            }
            AppEvent::Error(kind) => {
                self.show_error(kind);
                if matches!(self.screen, Screen::Hidden) {
                    self.set_screen(ctx, Screen::Panel, Layout::Panel);
                }
            }
        }
    }

    fn save_settings(&mut self) {
        let Some(form) = &mut self.form else {
            return;
        };
        if let Err(e) = settings::parse_hotkey(&form.hotkey) {
            form.error = Some(format!("Invalid hotkey: {e}. The previous one is kept."));
            return;
        }
        let save_folder =
            match settings::resolve_save_folder(&form.folder, settings::home_dir().as_deref()) {
                Ok(p) => p,
                Err(e) => {
                    form.error = Some(e);
                    return;
                }
            };
        let new = Settings {
            hotkey: form.hotkey.trim().to_string(),
            save_folder,
        };
        let mut hotkey_error = None;
        if !self.hotkey_unavailable {
            match self.hotkeys.register(&new.hotkey) {
                Ok(id) => self.hotkey_id.store(id, Ordering::SeqCst),
                Err(e) => hotkey_error = Some(e),
            }
        }
        if let Some(e) = hotkey_error {
            let msg = hotkey_message(self.platform, &new.hotkey, e);
            form.error = Some(format!("{} The previous hotkey is kept.", msg.body));
            return;
        }
        if let Some(path) = &self.settings_path
            && let Err(e) = settings::save_to(&new, path)
        {
            form.error = Some(format!("Could not write the settings: {e}"));
            return;
        }
        self.settings = new;
        self.form = None;
    }

    fn run_action(&mut self, ctx: &Context, action: EditorAction) {
        let Screen::Editor(editor) = &mut self.screen else {
            return;
        };
        match action {
            EditorAction::Undo => {
                editor.history.undo();
            }
            EditorAction::Redo => {
                editor.history.redo();
            }
            EditorAction::Copy | EditorAction::CopyAndClose => {
                let img = editor.exported();
                match self.clipboard.copy_image(&img) {
                    Ok(()) if action == EditorAction::CopyAndClose => self.close_screen(ctx),
                    Ok(()) => {
                        editor.mark_sent();
                        editor.notice = Some(("Copied".into(), Instant::now()));
                    }
                    Err(e) => self.show_error(ErrorKind::ClipboardFailed(e)),
                }
            }
            EditorAction::Save => {
                let result = export::encode_png(&editor.exported()).and_then(|bytes| {
                    export::save_png(
                        &self.settings.save_folder,
                        &bytes,
                        chrono::Local::now().naive_local(),
                    )
                });
                match result {
                    Ok(path) => {
                        editor.mark_sent();
                        editor.notice = Some((format!("Saved {}", path.display()), Instant::now()));
                    }
                    Err(e) => self.show_error(ErrorKind::SaveFailed(e)),
                }
            }
            EditorAction::Cancel => self.close_screen(ctx),
            EditorAction::None => {}
        }
    }

    fn overlay_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        let Screen::Overlay(overlay) = &mut self.screen else {
            return;
        };
        place_overlay_again(ctx, overlay);
        let (enter, esc) = ctx.input(|i| {
            (
                i.key_pressed(egui::Key::Enter),
                i.key_pressed(egui::Key::Escape),
            )
        });
        let mut done: Option<Option<geometry::PixelRect>> = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show_inside(ui, |ui| {
                let rect = ui.max_rect();
                let resp = ui.allocate_rect(rect, Sense::click_and_drag());
                let painter = ui.painter_at(rect);
                let img = &overlay.captured.image;
                painter.image(
                    overlay.texture.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
                let view = View {
                    origin: pt(rect.min),
                    scale: rect.width() / img.width().max(1) as f32,
                };
                let shade = Color32::from_black_alpha(110);
                let latest = resp
                    .interact_pointer_pos()
                    .or_else(|| ctx.input(|i| i.pointer.latest_pos()));
                if resp.drag_started() {
                    let start = ctx.input(|i| i.pointer.press_origin()).or(latest);
                    overlay.selection = start.map(|s| (s, s));
                }
                if let (Some(sel), Some(p)) = (&mut overlay.selection, latest) {
                    sel.1 = p;
                }
                if let Some((a, b)) = overlay.selection {
                    let sel = Rect::from_two_pos(a, b).intersect(rect);
                    for r in [
                        Rect::from_min_max(rect.min, Pos2::new(rect.max.x, sel.min.y)),
                        Rect::from_min_max(Pos2::new(rect.min.x, sel.max.y), rect.max),
                        Rect::from_min_max(
                            Pos2::new(rect.min.x, sel.min.y),
                            Pos2::new(sel.min.x, sel.max.y),
                        ),
                        Rect::from_min_max(
                            Pos2::new(sel.max.x, sel.min.y),
                            Pos2::new(rect.max.x, sel.max.y),
                        ),
                    ] {
                        painter.rect_filled(r, 0.0, shade);
                    }
                    painter.rect_stroke(
                        sel,
                        0.0,
                        Stroke::new(1.5_f32, Color32::WHITE),
                        egui::StrokeKind::Outside,
                    );
                } else {
                    painter.rect_filled(rect, 0.0, Color32::from_black_alpha(50));
                    let hint =
                        "Drag to select a region. Click or Enter: whole screen. Esc: cancel.";
                    let at = rect.center_top() + Vec2::new(0.0, 40.0);
                    let galley = painter.layout_no_wrap(
                        hint.to_string(),
                        egui::FontId::proportional(16.0),
                        Color32::WHITE,
                    );
                    let bg = Rect::from_center_size(
                        at + Vec2::new(0.0, galley.size().y / 2.0),
                        galley.size() + Vec2::splat(16.0),
                    );
                    painter.rect_filled(bg, 6.0, Color32::from_black_alpha(170));
                    painter.galley(bg.min + Vec2::splat(8.0), galley, Color32::WHITE);
                }
                if resp.drag_stopped()
                    && let Some((a, b)) = overlay.selection.take()
                {
                    let (w, h) = img.dimensions();
                    let a = view.screen_to_image(pt(a));
                    let b = view.screen_to_image(pt(b));
                    done = Some(geometry::drag_to_pixel_rect(a, b, w, h));
                } else if resp.clicked() || enter {
                    done = Some(None);
                }
            });
        if esc {
            self.close_screen(ctx);
            return;
        }
        if let Some(region) = done {
            let Screen::Overlay(overlay) = std::mem::replace(&mut self.screen, Screen::Hidden)
            else {
                return;
            };
            let c = overlay.captured;
            let full = c.image.dimensions();
            let base = match region {
                Some(r) => image::imageops::crop_imm(&c.image, r.x, r.y, r.w, r.h).to_image(),
                None => c.image,
            };
            let image = image_share(base.dimensions(), full);
            self.set_screen(
                ctx,
                Screen::Editor(Box::new(Editor::new(base, c.monitor.scale))),
                Layout::Editor {
                    monitor: c.monitor,
                    image,
                },
            );
        }
    }

    fn editor_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = &ui.ctx().clone();
        // Keys first, so Enter/Cmd+C/Cmd+S see the current text state. Not while "Discard this
        // screenshot?" is asked: its own keys answer it.
        let Screen::Editor(editor) = &self.screen else {
            return;
        };
        let editing = editor.text.is_some();
        let mut todo: Vec<EditorAction> = Vec::new();
        let asking = self.confirm.is_some();
        ctx.input(|i| {
            if asking {
                return;
            }
            for ev in &i.events {
                let (key, m) = match ev {
                    egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers,
                        ..
                    } => (map_key(*key), mods(*modifiers)),
                    egui::Event::Copy => (Key::C, mods(i.modifiers).with_command()),
                    _ => continue,
                };
                let a = actions::map(key, m, editing);
                if a != EditorAction::None && !todo.contains(&a) {
                    todo.push(a);
                }
            }
        });
        for a in todo {
            self.run_action(ctx, a);
        }
        let Screen::Editor(editor) = &mut self.screen else {
            return;
        };

        let mut clicked: Option<EditorAction> = None;
        egui::Panel::top("toolbar").show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                for tool in Tool::ALL {
                    if ui
                        .selectable_label(editor.tool == tool, tool.label())
                        .clicked()
                    {
                        editor.tool = tool;
                    }
                }
                ui.separator();
                for c in PRESETS {
                    let (r, resp) = ui.allocate_exact_size(Vec2::splat(18.0), Sense::click());
                    ui.painter().rect_filled(r, 3.0, to_color32(c));
                    if editor.color == c {
                        ui.painter().rect_stroke(
                            r,
                            3.0,
                            Stroke::new(2.0_f32, ui.visuals().strong_text_color()),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if resp.clicked() {
                        editor.color = c;
                    }
                }
                let mut c32 = to_color32(editor.color);
                if ui.color_edit_button_srgba(&mut c32).changed() {
                    editor.color = c32.to_srgba_unmultiplied();
                }
                ui.add(
                    egui::Slider::new(&mut editor.width, MIN_WIDTH..=MAX_WIDTH)
                        .step_by(1.0)
                        .text("Width"),
                );
                ui.separator();
                let h = &editor.history;
                if ui
                    .add_enabled(h.can_undo(), egui::Button::new("Undo"))
                    .clicked()
                {
                    clicked = Some(EditorAction::Undo);
                }
                if ui
                    .add_enabled(h.can_redo(), egui::Button::new("Redo"))
                    .clicked()
                {
                    clicked = Some(EditorAction::Redo);
                }
                if ui.button("Copy").clicked() {
                    clicked = Some(EditorAction::Copy);
                }
                if ui.button("Save").clicked() {
                    clicked = Some(EditorAction::Save);
                }
                if ui.button("Done").clicked() {
                    clicked = Some(EditorAction::CopyAndClose);
                }
                if let Some((text, at)) = &editor.notice {
                    let left = Duration::from_secs(3).saturating_sub(at.elapsed());
                    if left.is_zero() {
                        editor.notice = None;
                    } else {
                        ui.label(egui::RichText::new(text.as_str()).strong());
                        ctx.request_repaint_after(left);
                    }
                }
            });
        });

        egui::CentralPanel::default().show_inside(ui, |ui| canvas(ui, ctx, editor));

        if let Some(a) = clicked {
            self.run_action(ctx, a);
        }
    }

    fn messages_ui(&mut self, ctx: &Context) {
        let mut dismiss = None;
        for (i, m) in self.messages.iter().enumerate() {
            egui::Window::new(&m.title)
                .id(egui::Id::new(("message", i)))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::new(0.0, i as f32 * 12.0))
                .show(ctx, |ui| {
                    ui.label(&m.body);
                    if ui.button("OK").clicked() {
                        dismiss = Some(i);
                    }
                });
        }
        if let Some(i) = dismiss {
            self.messages.remove(i);
        }
    }

    fn settings_ui(&mut self, ui: &mut egui::Ui) {
        let unavailable = self.hotkey_unavailable;
        let Some(form) = &mut self.form else {
            return;
        };
        let mut save = false;
        let mut cancel = false;
        ui.heading("Settings");
        egui::Grid::new("settings-grid")
            .num_columns(2)
            .spacing([12.0, 8.0])
            .show(ui, |ui| {
                ui.label("Capture hotkey");
                ui.text_edit_singleline(&mut form.hotkey);
                ui.end_row();
                ui.label("Save folder");
                ui.text_edit_singleline(&mut form.folder);
                ui.end_row();
            });
        ui.small("Hotkey: CmdOrCtrl, Cmd, Ctrl, Alt or Shift, plus a letter, digit or F1-F12, joined by +. Default: CmdOrCtrl+Shift+2.");
        if unavailable {
            ui.small("Hotkey unavailable on Wayland: capture from the tray icon menu.");
        }
        if let Some(e) = &form.error {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.small(format!("{APP_NAME} {}", crate::version()));
        ui.horizontal(|ui| {
            save = ui.button("Save").clicked();
            cancel = ui.button("Cancel").clicked();
        });
        if save {
            self.save_settings();
        } else if cancel {
            self.form = None;
        }
    }
}

/// Places the overlay again when it did not land exactly on its monitor, for example when the
/// window's scale changed as it moved to a monitor with another one.
fn place_overlay_again(ctx: &Context, overlay: &mut Overlay) {
    if overlay.replaced >= MAX_REPLACEMENTS {
        return;
    }
    let Some(actual) = ctx.input(|i| i.viewport().outer_rect) else {
        return;
    };
    let scale = ctx.pixels_per_point();
    let target =
        geometry::monitor_in_window_points(&overlay.captured.monitor, DESKTOP_IN_POINTS, scale);
    if geometry::is_misplaced(rectf(actual), target) {
        overlay.replaced += 1;
        for cmd in layout_commands(&Layout::Overlay(overlay.captured.monitor), scale) {
            ctx.send_viewport_cmd(cmd);
        }
    }
}

fn hotkey_message(platform: Platform, hotkey: &str, e: HotkeyError) -> Message {
    let kind = match e {
        HotkeyError::Unavailable => ErrorKind::HotkeyUnavailable,
        HotkeyError::Invalid(error) | HotkeyError::Failed(error) => ErrorKind::HotkeyFailed {
            hotkey: hotkey.to_string(),
            error,
        },
    };
    messages::message(platform, &kind)
}

fn map_key(k: egui::Key) -> Key {
    match k {
        egui::Key::Enter => Key::Enter,
        egui::Key::Escape => Key::Escape,
        egui::Key::C => Key::C,
        egui::Key::S => Key::S,
        egui::Key::Z => Key::Z,
        egui::Key::Y => Key::Y,
        _ => Key::Other,
    }
}

fn mods(m: egui::Modifiers) -> Mods {
    Mods {
        command: m.command,
        ctrl: m.ctrl,
        shift: m.shift,
        alt: m.alt,
    }
}

impl Mods {
    fn with_command(mut self) -> Self {
        self.command = true;
        self
    }
}

fn canvas(ui: &mut egui::Ui, ctx: &Context, editor: &mut Editor) {
    let (w, h) = editor.base.dimensions();
    let rev = editor.history.revision();
    if editor.rendered != Some(rev) || editor.texture.is_none() {
        let img = color_image(&export::render(&editor.base, editor.history.doc(), false));
        match &mut editor.texture {
            Some(t) => t.set(img, TextureOptions::LINEAR),
            None => editor.texture = Some(ctx.load_texture("editor", img, TextureOptions::LINEAR)),
        }
        editor.rendered = Some(rev);
    }
    let avail = ui.available_rect_before_wrap();
    let resp = ui.allocate_rect(avail, Sense::click_and_drag());
    let painter = ui.painter_at(avail);
    let view = View::fit(rectf(avail), w, h, 1.0 / ctx.pixels_per_point());
    let img_rect = to_rect(RectF {
        min: view.image_to_screen(Pt::new(0.0, 0.0)),
        max: view.image_to_screen(Pt::new(w as f32, h as f32)),
    });
    if let Some(t) = &editor.texture {
        painter.image(
            t.id(),
            img_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
    if let Some(crop) = editor.history.doc().crop {
        let c = to_rect(RectF {
            min: view.image_to_screen(crop.to_rectf().min),
            max: view.image_to_screen(crop.to_rectf().max),
        });
        let shade = Color32::from_black_alpha(140);
        for r in [
            Rect::from_min_max(img_rect.min, Pos2::new(img_rect.max.x, c.min.y)),
            Rect::from_min_max(Pos2::new(img_rect.min.x, c.max.y), img_rect.max),
            Rect::from_min_max(
                Pos2::new(img_rect.min.x, c.min.y),
                Pos2::new(c.min.x, c.max.y),
            ),
            Rect::from_min_max(
                Pos2::new(c.max.x, c.min.y),
                Pos2::new(img_rect.max.x, c.max.y),
            ),
        ] {
            painter.rect_filled(r, 0.0, shade);
        }
        painter.rect_stroke(
            c,
            0.0,
            Stroke::new(1.0_f32, Color32::WHITE),
            egui::StrokeKind::Outside,
        );
    }

    let to_img = |p: Pos2| view.screen_to_image(pt(p));
    let to_screen = |p: Pt| pos(view.image_to_screen(p));

    if resp.drag_started() && editor.tool != Tool::Text {
        let origin = ctx
            .input(|i| i.pointer.press_origin())
            .or(resp.interact_pointer_pos());
        if let Some(o) = origin {
            let s = to_img(o);
            editor.drag = Some(Drag {
                start: s,
                current: s,
                points: vec![s],
            });
        }
    }
    if let (Some(d), Some(p)) = (&mut editor.drag, resp.interact_pointer_pos()) {
        let p = to_img(p);
        d.current = p;
        if editor.tool == Tool::Highlighter && d.points.last().is_none_or(|l| l.distance(p) >= 1.0)
        {
            d.points.push(p);
        }
    }

    // In-progress preview.
    if let Some(d) = &editor.drag {
        let color = to_color32(editor.color);
        let width = (editor.width * view.scale).max(1.0);
        match editor.tool {
            Tool::Arrow => {
                let [l, tip, r] = geometry::arrow_head(d.start, d.current, editor.width);
                painter.line_segment([to_screen(d.start), to_screen(d.current)], (width, color));
                painter.add(egui::Shape::convex_polygon(
                    vec![to_screen(l), to_screen(tip), to_screen(r)],
                    color,
                    Stroke::NONE,
                ));
            }
            Tool::Rect => {
                painter.rect_stroke(
                    Rect::from_two_pos(to_screen(d.start), to_screen(d.current)),
                    0.0,
                    Stroke::new(width, color),
                    egui::StrokeKind::Middle,
                );
            }
            Tool::Highlighter => {
                let mut c = editor.color;
                c[3] = HIGHLIGHTER_ALPHA;
                painter.add(egui::Shape::line(
                    d.points.iter().map(|p| to_screen(*p)).collect(),
                    Stroke::new(width * HIGHLIGHTER_WIDTH_FACTOR, to_color32(c)),
                ));
            }
            Tool::Pixelate | Tool::Crop => {
                let r = Rect::from_two_pos(to_screen(d.start), to_screen(d.current));
                painter.rect_filled(r, 0.0, Color32::from_white_alpha(40));
                painter.rect_stroke(
                    r,
                    0.0,
                    Stroke::new(1.5_f32, Color32::WHITE),
                    egui::StrokeKind::Outside,
                );
            }
            Tool::Text => {}
        }
    }

    if resp.drag_stopped()
        && let Some(d) = editor.drag.take()
    {
        let shape = |kind| Shape::new(kind, editor.color, editor.width);
        match editor.tool {
            Tool::Arrow if geometry::is_drag(d.start, d.current) => {
                editor.history.add_shape(shape(ShapeKind::Arrow {
                    from: d.start,
                    to: d.current,
                }));
            }
            Tool::Rect => {
                let r = RectF::from_drag(d.start, d.current).clamp_to(w, h);
                if r.is_big_enough() {
                    editor.history.add_shape(shape(ShapeKind::Rect { rect: r }));
                }
            }
            Tool::Highlighter if d.points.len() >= 2 => {
                editor
                    .history
                    .add_shape(shape(ShapeKind::Highlighter { points: d.points }));
            }
            Tool::Pixelate => {
                if let Some(rect) = geometry::drag_to_pixel_rect(d.start, d.current, w, h) {
                    editor
                        .history
                        .add_shape(shape(ShapeKind::Pixelate { rect }));
                }
            }
            Tool::Crop => {
                if let Some(rect) = geometry::drag_to_pixel_rect(d.start, d.current, w, h) {
                    editor.history.set_crop(Some(rect));
                }
            }
            _ => {}
        }
    }

    if editor.tool == Tool::Text
        && resp.clicked()
        && editor.text.is_none()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let at = to_img(p);
        let existing = editor
            .history
            .doc()
            .shapes
            .iter()
            .enumerate()
            .rev()
            .find_map(|(i, s)| match &s.kind {
                ShapeKind::Text { pos, text }
                    if export::text_bounds(text, *pos, s.width).contains(at) =>
                {
                    Some((i, *pos, text.clone(), s.color, s.width))
                }
                _ => None,
            });
        editor.text = Some(match existing {
            Some((i, pos, text, color, width)) => TextEditing {
                pos,
                text,
                index: Some(i),
                color,
                width,
                focused: false,
            },
            None => TextEditing {
                pos: at,
                text: String::new(),
                index: None,
                color: editor.color,
                width: editor.width,
                focused: false,
            },
        });
    }

    let mut commit = false;
    if let Some(te) = &mut editor.text {
        let size = (text_size(te.width) * view.scale).max(8.0);
        egui::Area::new(egui::Id::new("text-annotation"))
            .fixed_pos(to_screen(te.pos))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let r = ui.add(
                    egui::TextEdit::singleline(&mut te.text)
                        .font(egui::FontId::proportional(size))
                        .text_color(to_color32(te.color))
                        .hint_text("Type, then Enter")
                        .desired_width(240.0_f32.max(size * 8.0)),
                );
                if !te.focused {
                    r.request_focus();
                    te.focused = true;
                }
                if r.lost_focus() {
                    commit = true;
                }
            });
    }
    if commit && let Some(te) = editor.text.take() {
        match te.index {
            Some(i) if !te.text.trim().is_empty() => {
                editor.history.edit_text(i, te.text);
            }
            None if !te.text.trim().is_empty() => editor.history.add_shape(Shape::new(
                ShapeKind::Text {
                    pos: te.pos,
                    text: te.text,
                },
                te.color,
                te.width,
            )),
            _ => {}
        }
    }
}

impl App {
    /// "Discard this screenshot?" over the editor. Discard starts the waiting capture; Cancel
    /// (or Esc) keeps the editor and brings it to the front.
    fn confirm_ui(&mut self, ctx: &Context) {
        let Some(mode) = self.confirm else {
            return;
        };
        let mut answer = None;
        let modal = egui::Modal::new(egui::Id::new("discard-screenshot")).show(ctx, |ui| {
            ui.heading("Discard this screenshot?");
            ui.label("Your markup has not been copied or saved. A new capture replaces it.");
            ui.horizontal(|ui| {
                if ui.button("Discard").clicked() {
                    answer = Some(true);
                }
                if ui.button("Cancel").clicked() {
                    answer = Some(false);
                }
            });
        });
        if answer.is_none() && modal.should_close() {
            answer = Some(false);
        }
        match answer {
            Some(true) => {
                self.confirm = None;
                self.waker.unsaved.store(false, Ordering::SeqCst);
                self.waker.start_capture(mode);
            }
            Some(false) => {
                self.confirm = None;
                for cmd in bring_to_front_commands() {
                    ctx.send_viewport_cmd(cmd);
                }
            }
            None => {}
        }
    }
}

impl eframe::App for App {
    /// Runs before every frame and also while the window is hidden, whenever a repaint is
    /// requested: tray, hotkey and capture messages are handled here, so they can show the
    /// hidden window.
    fn logic(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.form = None;
            self.messages.clear();
            self.set_screen(ctx, Screen::Hidden, Layout::Hidden);
        }
        while let Ok(ev) = self.rx.try_recv() {
            self.handle_event(ctx, ev);
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = &ui.ctx().clone();
        match &self.screen {
            Screen::Hidden => {}
            Screen::Overlay(_) => self.overlay_ui(ui),
            Screen::Editor(_) => {
                self.editor_ui(ui);
                if matches!(self.screen, Screen::Editor(_)) {
                    self.messages_ui(ctx);
                    if self.form.is_some() {
                        let mut open = true;
                        egui::Window::new("Settings")
                            .open(&mut open)
                            .collapsible(false)
                            .show(ctx, |ui| self.settings_ui(ui));
                        if !open {
                            self.form = None;
                        }
                    }
                    self.confirm_ui(ctx);
                }
            }
            Screen::Panel => {
                let mut dismiss = None;
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (i, m) in self.messages.iter().enumerate() {
                            ui.heading(&m.title);
                            ui.label(&m.body);
                            if ui.button("OK").clicked() {
                                dismiss = Some(i);
                            }
                            ui.separator();
                        }
                        self.settings_ui(ui);
                    });
                });
                if let Some(i) = dismiss {
                    self.messages.remove(i);
                }
                if self.messages.is_empty() && self.form.is_none() {
                    self.set_screen(ctx, Screen::Hidden, Layout::Hidden);
                }
            }
        }
        self.update_unsaved();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size_of(cmds: &[ViewportCommand]) -> Option<Vec2> {
        cmds.iter().find_map(|c| match c {
            ViewportCommand::InnerSize(s) => Some(*s),
            _ => None,
        })
    }

    fn monitor(x: f32, y: f32, w: f32, h: f32, scale: f32) -> MonitorRect {
        MonitorRect { x, y, w, h, scale }
    }

    fn position_of(cmds: &[ViewportCommand]) -> Option<Pos2> {
        cmds.iter().find_map(|c| match c {
            ViewportCommand::OuterPosition(p) => Some(*p),
            _ => None,
        })
    }

    #[test]
    fn hidden_layout_only_hides_the_window() {
        assert_eq!(
            layout_commands(&Layout::Hidden, 2.0),
            vec![ViewportCommand::Visible(false)]
        );
    }

    #[test]
    fn overlay_covers_the_monitor_without_decorations() {
        let cmds = layout_commands(
            &Layout::Overlay(monitor(100.0, 0.0, 1512.0, 982.0, 1.0)),
            1.0,
        );
        assert!(cmds.contains(&ViewportCommand::Decorations(false)));
        assert!(cmds.contains(&ViewportCommand::OuterPosition(Pos2::new(100.0, 0.0))));
        assert_eq!(size_of(&cmds), Some(Vec2::new(1512.0, 982.0)));
        assert_eq!(cmds.last(), Some(&ViewportCommand::Focus));
    }

    #[test]
    fn overlay_on_a_100_percent_secondary_next_to_a_200_percent_primary() {
        let secondary = monitor(3840.0, 0.0, 1920.0, 1080.0, 1.0);
        // The window is still on the 200% primary: egui multiplies these points by 2.
        let cmds = layout_commands(&Layout::Overlay(secondary), 2.0);
        let (pos, size) = (position_of(&cmds).unwrap(), size_of(&cmds).unwrap());
        let r = geometry::monitor_in_window_points(&secondary, DESKTOP_IN_POINTS, 2.0);
        assert_eq!(pos, Pos2::new(r.min.x, r.min.y));
        assert_eq!(size, Vec2::new(r.width(), r.height()));
        if !DESKTOP_IN_POINTS {
            assert_eq!(pos.to_vec2() * 2.0, Vec2::new(3840.0, 0.0));
            assert_eq!(size * 2.0, Vec2::new(1920.0, 1080.0));
        }
    }

    #[test]
    fn editor_fits_the_image_within_the_monitor() {
        let m = monitor(0.0, 0.0, 1000.0, 800.0, 1.0);
        let big = layout_commands(
            &Layout::Editor {
                monitor: m,
                image: Vec2::new(4.0, 3.75),
            },
            1.0,
        );
        assert_eq!(size_of(&big), Some(Vec2::new(1000.0, 800.0) * 0.9));
        let small = layout_commands(
            &Layout::Editor {
                monitor: monitor(50.0, 0.0, 1000.0, 800.0, 1.0),
                image: image_share((100, 100), (1000, 800)),
            },
            1.0,
        );
        let size = size_of(&small).unwrap();
        assert_eq!(size, Vec2::new(720.0, 420.0));
        let centred = Pos2::new(50.0 + (1000.0 - 720.0) / 2.0, (800.0 - 420.0) / 2.0);
        assert!(small.contains(&ViewportCommand::OuterPosition(centred)));
        assert!(small.contains(&ViewportCommand::Title(APP_NAME.to_string())));
    }

    #[test]
    fn image_share_is_per_axis() {
        assert_eq!(image_share((500, 200), (1000, 800)), Vec2::new(0.5, 0.25));
        assert_eq!(image_share((10, 10), (0, 0)), Vec2::new(10.0, 10.0));
    }

    #[test]
    fn panel_is_a_small_titled_window() {
        let cmds = layout_commands(&Layout::Panel, 1.0);
        assert_eq!(size_of(&cmds), Some(Vec2::new(480.0, 300.0)));
        assert!(cmds.contains(&ViewportCommand::Visible(true)));
    }

    #[test]
    fn bring_to_front_shows_restores_and_focuses() {
        let cmds = bring_to_front_commands();
        assert_eq!(cmds.first(), Some(&ViewportCommand::Visible(true)));
        assert!(cmds.contains(&ViewportCommand::Minimized(false)));
        assert_eq!(cmds.last(), Some(&ViewportCommand::Focus));
    }

    #[test]
    fn capture_flag_resets_when_the_guard_drops() {
        let flag = Arc::new(AtomicBool::new(false));
        let busy = Busy::start(&flag).unwrap();
        assert!(flag.load(Ordering::SeqCst));
        assert!(Busy::start(&flag).is_none(), "a second capture waits");
        // The capture thread owns the guard: when it ends, the flag resets, with no frame.
        std::thread::spawn(move || drop(busy)).join().unwrap();
        assert!(!flag.load(Ordering::SeqCst));
        assert!(Busy::start(&flag).is_some());
        assert!(!flag.load(Ordering::SeqCst));
    }

    fn test_waker() -> (Waker, Receiver<AppEvent>) {
        let (tx, rx) = channel();
        let waker = Waker {
            ctx: Context::default(),
            tx: Arc::new(Mutex::new(tx)),
            visible: Arc::new(AtomicBool::new(true)),
            capturing: Arc::new(AtomicBool::new(false)),
            unsaved: Arc::new(AtomicBool::new(false)),
        };
        (waker, rx)
    }

    #[test]
    fn capture_with_unsaved_markup_asks_first() {
        let (waker, rx) = test_waker();
        waker.unsaved.store(true, Ordering::SeqCst);
        waker.request_capture(CaptureMode::Region);
        assert!(matches!(
            rx.try_recv(),
            Ok(AppEvent::ConfirmDiscard(CaptureMode::Region))
        ));
        assert!(
            !waker.capturing.load(Ordering::SeqCst),
            "nothing captured yet"
        );
        // Busy: a request while a capture runs does nothing.
        waker.unsaved.store(false, Ordering::SeqCst);
        waker.capturing.store(true, Ordering::SeqCst);
        waker.request_capture(CaptureMode::Full);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn unsaved_markup_is_tracked_until_copied_or_saved() {
        let mut editor = Editor::new(RgbaImage::new(40, 30), 2.0);
        assert_eq!(editor.history.doc().scale, 2.0);
        assert!(!editor.has_unsaved_markup(), "a bare screenshot");
        editor.history.add_shape(Shape::new(
            ShapeKind::Rect {
                rect: RectF::from_drag(Pt::new(1.0, 1.0), Pt::new(20.0, 20.0)),
            },
            DEFAULT_COLOR,
            DEFAULT_WIDTH,
        ));
        assert!(editor.has_unsaved_markup());
        editor.mark_sent();
        assert!(!editor.has_unsaved_markup());
        editor.history.undo();
        assert!(!editor.has_unsaved_markup(), "back to the bare screenshot");
        editor.history.redo();
        assert!(editor.has_unsaved_markup(), "changed since it was copied");
        editor.mark_sent();
        editor.text = Some(TextEditing {
            pos: Pt::new(2.0, 2.0),
            text: "note".into(),
            index: None,
            color: DEFAULT_COLOR,
            width: DEFAULT_WIDTH,
            focused: false,
        });
        assert!(editor.has_unsaved_markup(), "text being typed");
    }

    #[test]
    fn editor_keys_map_to_actions() {
        assert_eq!(map_key(egui::Key::Enter), Key::Enter);
        assert_eq!(map_key(egui::Key::C), Key::C);
        assert_eq!(map_key(egui::Key::S), Key::S);
        assert_eq!(map_key(egui::Key::A), Key::Other);
        let m = mods(egui::Modifiers::COMMAND);
        assert!(m.command && !m.shift && !m.alt);
        assert!(mods(egui::Modifiers::NONE).with_command().command);
        assert_eq!(
            actions::map(
                map_key(egui::Key::Enter),
                mods(egui::Modifiers::NONE),
                false
            ),
            EditorAction::CopyAndClose
        );
    }

    #[test]
    fn hotkey_errors_become_messages() {
        let m = hotkey_message(
            Platform::LinuxWayland,
            "CmdOrCtrl+Shift+2",
            HotkeyError::Unavailable,
        );
        assert_eq!(m.title, "Hotkey unavailable on Wayland");
        let m = hotkey_message(
            Platform::Windows,
            "Ctrl+Shift+2",
            HotkeyError::Failed("taken".into()),
        );
        assert!(m.body.contains("Ctrl+Shift+2") && m.body.contains("taken"));
    }

    #[test]
    fn first_start_copies_earlier_settings_and_keeps_them() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("old").join(settings::FILE_NAME);
        let new = dir.path().join("new").join(settings::FILE_NAME);
        std::fs::create_dir_all(old.parent().unwrap()).unwrap();
        std::fs::write(&old, "hotkey = \"Alt+F9\"\n").unwrap();

        let (s, warning) = startup_settings(Some(&new), Some(&old));
        assert_eq!((s.hotkey.as_str(), warning), ("Alt+F9", None));
        assert!(old.exists() && new.exists());

        // Later starts read the new settings, even when the old ones differ.
        std::fs::write(&old, "hotkey = \"Ctrl+Alt+S\"\n").unwrap();
        let (s, _) = startup_settings(Some(&new), Some(&old));
        assert_eq!(s.hotkey, "Alt+F9");
    }

    #[test]
    fn startup_settings_without_paths_or_with_a_failed_copy() {
        let (s, warning) = startup_settings(None, None);
        assert_eq!((s, warning), (Settings::default(), None));

        let dir = tempfile::tempdir().unwrap();
        let new = dir.path().join("new").join(settings::FILE_NAME);
        let (s, warning) = startup_settings(Some(&new), None);
        assert_eq!((s, warning), (Settings::default(), None));

        // The old "file" is a folder, so it cannot be copied.
        let (s, warning) = startup_settings(Some(&new), Some(dir.path()));
        assert_eq!(s, Settings::default());
        let warning = warning.unwrap();
        assert!(
            warning.starts_with("Could not copy the earlier settings"),
            "{warning}"
        );
        assert!(!new.exists());
    }

    #[test]
    fn colours_and_rects_convert_to_egui() {
        assert_eq!(to_color32([255, 0, 0, 255]), Color32::from_rgb(255, 0, 0));
        let r = rectf(Rect::from_min_max(Pos2::new(1.0, 2.0), Pos2::new(3.0, 4.0)));
        assert_eq!(
            to_rect(r),
            Rect::from_min_max(Pos2::new(1.0, 2.0), Pos2::new(3.0, 4.0))
        );
    }
}
