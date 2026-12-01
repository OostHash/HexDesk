//! Overlay windows: creating, placing, showing and closing them.
//!
//! An overlay window exists only while it has something to show. All of them
//! are created when the game starts and closed when it stops. Outside the game
//! a Settings preview creates the window it needs, and the window is closed
//! again when the preview ends.

use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use hexdesk_overlays::layout;
use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::app::events;
use crate::app::state::AppState;

/// The Relic Reward window.
pub(crate) const RELIC_REWARD: &str = "relic-overlay";

/// The Relic Pick window.
pub(crate) const RELIC_PICK: &str = "relic-pick-overlay";

/// The riven check window.
pub(crate) const RIVEN: &str = "riven-overlay";

/// The short status line above the game window.
pub(crate) const STATUS: &str = "overlay-status";

/// Overlay windows wait at this physical y coordinate, off screen, while
/// the game runs.
const PARKED_Y: i32 = -3000;

/// How long a new window has to load its page and start listening.
const READY_WAIT: Duration = Duration::from_secs(5);

/// One overlay window: its label, page and size in logical pixels before
/// it is placed.
struct Spec {
    label: &'static str,
    url: &'static str,
    width: f64,
    height: f64,
    /// Shown (off screen) once created, rather than left hidden. Hiding a transparent
    /// WebView2 window breaks its DirectComposition drawing, so these windows
    /// are moved off screen instead.
    shown: bool,
}

const SPECS: [Spec; 4] = [
    Spec {
        label: RELIC_REWARD,
        url: "index.html?overlay",
        width: 1920.0,
        height: 400.0,
        shown: true,
    },
    Spec {
        label: RELIC_PICK,
        url: "index.html#relicpickoverlay",
        width: 460.0,
        height: 80.0,
        shown: true,
    },
    Spec {
        label: STATUS,
        url: "index.html#overlaystatus",
        width: STATUS_WIDTH,
        height: STATUS_HEIGHT,
        shown: true,
    },
    Spec {
        label: RIVEN,
        url: "index.html#rivenoverlay",
        width: RIVEN_WIDTH,
        height: 120.0,
        shown: false,
    },
];

/// Windows whose page listens for events (`overlay_window_ready`).
static READY: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static READY_CHANGED: Condvar = Condvar::new();

/// Held while a window is created, so two callers never build the same one.
static CREATING: Mutex<()> = Mutex::new(());

fn game_is_running(app: &tauri::AppHandle) -> bool {
    app.try_state::<AppState>()
        .is_some_and(|state| state.game_running.load(Ordering::SeqCst))
}

fn mark_ready(label: &str, ready: bool) {
    let mut set = READY.lock().unwrap_or_else(|e| e.into_inner());
    let set = set.get_or_insert_with(HashSet::new);
    if ready {
        set.insert(label.to_string());
    } else {
        set.remove(label);
    }
    READY_CHANGED.notify_all();
}

/// Waits until the page of `label` listens, or `wait` is up.
fn wait_ready(label: &str, wait: Duration) -> bool {
    let set = READY.lock().unwrap_or_else(|e| e.into_inner());
    let (set, _) = READY_CHANGED
        .wait_timeout_while(set, wait, |set| {
            !set.as_ref().is_some_and(|set| set.contains(label))
        })
        .unwrap_or_else(|e| e.into_inner());
    set.as_ref().is_some_and(|set| set.contains(label))
}

/// The overlay window `label`, created first when it does not exist. A new
/// window is returned once its page listens, so events sent to it next are
/// not lost.
///
/// Blocks while the page loads, which needs the main thread: never call this
/// on the main thread, where synchronous commands run (see [`off_main`]).
pub(crate) fn ensure(app: &tauri::AppHandle, label: &str) -> Result<tauri::WebviewWindow, String> {
    let _creating = CREATING.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(win) = app.get_webview_window(label) {
        return Ok(win);
    }
    let spec = SPECS
        .iter()
        .find(|spec| spec.label == label)
        .ok_or_else(|| format!("{label} is not an overlay window"))?;
    let started = Instant::now();
    let win = WebviewWindowBuilder::new(app, spec.label, WebviewUrl::App(spec.url.into()))
        .title("HexDesk Overlay")
        .inner_size(spec.width, spec.height)
        .visible(false)
        .transparent(true)
        .decorations(false)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .build()
        .map_err(|e| format!("its window could not be created: {e}"))?;
    let closed = spec.label;
    win.on_window_event(move |event| {
        if let WindowEvent::Destroyed = event {
            mark_ready(closed, false);
        }
    });
    if spec.label == STATUS {
        // Display only: mouse input goes through to the game.
        let _ = win.set_ignore_cursor_events(true);
    }
    // Windows moves a new window that starts off screen back onto the
    // screen, so it is created hidden and moved off screen before it shows.
    let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
        x: 0,
        y: PARKED_Y,
    }));
    if spec.shown {
        let _ = win.show();
    }
    let mut ready = wait_ready(label, READY_WAIT);
    if !ready && load_deferred(app, &win, spec.url) {
        ready = wait_ready(label, READY_WAIT);
    }
    if !ready {
        let _ = win.destroy();
        return Err(format!(
            "its page did not load within {} s",
            READY_WAIT.as_secs()
        ));
    }
    hexdesk_diag::debug!(
        overlay,
        window = label,
        ms = started.elapsed().as_millis() as u64,
        "Overlay window created"
    );
    Ok(win)
}

/// WebView2 on Windows 10 can leave a window that starts off screen on
/// about:blank. Loads the page by hand then, from the main window's origin
/// (the dev server or the bundled app). Returns whether it did.
fn load_deferred(app: &tauri::AppHandle, win: &tauri::WebviewWindow, page: &str) -> bool {
    let blank = win.url().is_ok_and(|url| url.scheme() == "about");
    let target = app
        .get_webview_window("main")
        .and_then(|main| main.url().ok())
        .and_then(|origin| origin.join(page).ok());
    match (blank, target) {
        (true, Some(url)) => {
            hexdesk_diag::debug!(overlay, window = win.label(), url = %url, "Overlay page load was deferred; loading it");
            win.navigate(url).is_ok()
        }
        _ => false,
    }
}

/// Reports that the page in `window` listens for events.
#[tauri::command]
pub(crate) fn overlay_window_ready(window: tauri::WebviewWindow) {
    mark_ready(window.label(), true);
}

/// Creates every overlay window when the game starts and closes them all
/// when it stops.
pub(crate) fn game_running(app: &tauri::AppHandle, running: bool) {
    if !running {
        close_all(app);
        hexdesk_diag::info!(overlay, "Game stopped; overlay windows closed");
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let started = Instant::now();
        for spec in &SPECS {
            if !game_is_running(&app) {
                break;
            }
            if let Err(reason) = ensure(&app, spec.label) {
                hexdesk_diag::warn!(overlay, window = spec.label, reason = %reason, "Overlay window not created");
            }
        }
        if game_is_running(&app) {
            hexdesk_diag::info!(
                overlay,
                ms = started.elapsed().as_millis() as u64,
                "Game started; overlay windows created"
            );
        } else {
            // The game stopped while the windows were created.
            close_all(&app);
        }
    });
}

fn close_all(app: &tauri::AppHandle) {
    let _creating = CREATING.lock().unwrap_or_else(|e| e.into_inner());
    for spec in &SPECS {
        if let Some(win) = app.get_webview_window(spec.label) {
            let _ = win.destroy();
        }
    }
}

/// The key prefix of an overlay's offset in the settings file.
fn offset_prefix(label: &str) -> Option<&'static str> {
    match label {
        RELIC_REWARD => Some("relic"),
        RELIC_PICK => Some("relicPick"),
        RIVEN => Some("riven"),
        STATUS => Some("status"),
        _ => None,
    }
}

/// The player dropped the overlay in `window` after dragging it from
/// `from_x`, `from_y` (physical pixels). Puts it on the grid of the game
/// window, inside the game window, and saves how far it moved as its offset,
/// so it comes back there. The Relic Reward overlay only moves up or down:
/// its cards line up with the game's reward cards.
#[tauri::command]
pub(crate) fn overlay_dropped(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    from_x: i32,
    from_y: i32,
) -> Result<(), String> {
    let label = window.label().to_string();
    let prefix =
        offset_prefix(&label).ok_or_else(|| format!("{label} is not an overlay window"))?;
    let position = window.outer_position().map_err(|e| e.to_string())?;
    let size = window.outer_size().map_err(|e| e.to_string())?;
    let scale = window.scale_factor().unwrap_or(1.0);
    let (game, _) = game_area(&window)?;
    let keep_x = (label == RELIC_REWARD).then_some(from_x);
    let (x, y) = layout::snap(
        [
            position.x,
            position.y,
            size.width as i32,
            size.height as i32,
        ],
        game,
        scale,
        keep_x,
    );
    let _ = window.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));

    let state = app.state::<AppState>();
    let mut offset = (0.0, 0.0);
    state.settings.merge(|settings| {
        let offsets = settings
            .entry("overlayOffsets")
            .or_insert_with(|| serde_json::json!({}));
        if !offsets.is_object() {
            *offsets = serde_json::json!({});
        }
        let axis = |key: &str| offsets.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let saved = (axis(&format!("{prefix}X")), axis(&format!("{prefix}Y")));
        offset = layout::moved_offset(saved, (from_x, from_y), (x, y), scale);
        offsets[format!("{prefix}X")] = serde_json::json!(offset.0);
        offsets[format!("{prefix}Y")] = serde_json::json!(offset.1);
    })?;
    let _ = app.emit(events::SETTINGS_UPDATED, ());
    hexdesk_diag::info!(
        overlay,
        window = %label,
        x,
        y,
        offset_x = offset.0,
        offset_y = offset.1,
        "Overlay moved by the player"
    );
    Ok(())
}

/// Takes an overlay off screen. While the game runs the window stays, off
/// screen or hidden, so it shows again at once; otherwise it is closed.
pub(crate) fn release(app: &tauri::AppHandle, label: &str) -> Result<(), String> {
    let Some(win) = app.get_webview_window(label) else {
        return Ok(());
    };
    if !game_is_running(app) {
        return win.destroy().map_err(|e| e.to_string());
    }
    if label == RIVEN {
        return win.hide().map_err(|e| e.to_string());
    }
    win.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
        x: 0,
        y: PARKED_Y,
    }))
    .map_err(|e| e.to_string())
}

/// The riven window's width at overlay size 100 % when it is created; the
/// window then sizes itself to its content and the size set for it in
/// Settings (`fitRivenWindow` in src/frontend/src/api/overlays.ts).
const RIVEN_WIDTH: f64 = 300.0;
/// Gap between the Relic Pick window and the monitor's right edge, in
/// logical pixels.
const PICK_RIGHT_MARGIN: f64 = 100.0;

const STATUS_WIDTH: f64 = 440.0;
const STATUS_HEIGHT: f64 = 52.0;
const TESTING_FEEDBACK_WIDTH: f64 = 620.0;
const TESTING_FEEDBACK_HEIGHT: f64 = 100.0;

/// One overlay's saved x/y offset (logical pixels) from settings.json.
/// Missing settings or missing axes mean 0, which keeps the built-in placement.
pub(crate) fn saved_offset(app: &tauri::AppHandle, prefix: &str) -> (f64, f64) {
    let Some(state) = app.try_state::<AppState>() else {
        return (0.0, 0.0);
    };
    let settings = state.settings.snapshot();
    let Some(obj) = settings.get("overlayOffsets").and_then(|v| v.as_object()) else {
        return (0.0, 0.0);
    };
    let axis = |suffix: &str| -> f64 {
        obj.get(&format!("{prefix}{suffix}"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0)
    };
    (axis("X"), axis("Y"))
}

/// Left edge of the Relic Pick window, in logical pixels: its right edge
/// sits `PICK_RIGHT_MARGIN` from the monitor's right edge, whatever width
/// the window has (it follows the overlay size), then the user's offset.
pub(crate) fn pick_x(monitor_width: f64, window_width: f64, offset_x: f64) -> f64 {
    (monitor_width - PICK_RIGHT_MARGIN - window_width + offset_x).round()
}

/// Places the Relic Pick window at the right edge of the primary monitor,
/// 20 px from the top, plus the user's offset (Settings → Overlays), and
/// shows it. The window keeps its right edge when it resizes to its content
/// (`fitPickWindow` in src/frontend/src/api/overlays.ts).
pub(crate) fn show_relic_pick(app: &tauri::AppHandle) -> Result<(), String> {
    let win = ensure(app, RELIC_PICK)?;
    let monitor_width = win
        .primary_monitor()
        .ok()
        .flatten()
        .map_or(1920.0, |m| m.size().width as f64 / m.scale_factor());
    let scale = win.scale_factor().unwrap_or(1.0);
    let window_width = win.outer_size().map_or(460.0, |s| s.width as f64 / scale);
    let (off_x, off_y) = saved_offset(app, "relicPick");
    let _ = win.set_position(tauri::Position::Logical(tauri::LogicalPosition {
        x: pick_x(monitor_width, window_width, off_x),
        y: 20.0 + off_y,
    }));
    win.show().map_err(|e| e.to_string())
}

/// Where the riven window's top-left corner goes, in logical pixels: 10 px
/// from the game window's left edge and 20 % down its height, moved by the
/// user's offset. `game` is the game window in physical pixels (x, y, width,
/// height) and `scale` the scale factor of its monitor.
pub(crate) fn riven_place(game: [i32; 4], scale: f64, offset: (f64, f64)) -> (f64, f64) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let [x, y, _, h] = game.map(|v| v as f64 / scale);
    (
        (x + 10.0 + offset.0).round(),
        (y + h * 0.2 + offset.1).round(),
    )
}

/// The game client area and its monitor scale, or the primary monitor when
/// the game is not running.
fn game_area(win: &tauri::WebviewWindow) -> Result<([i32; 4], f64), String> {
    let game = get_warframe_window_rect().or_else(|why| {
        let monitor = win
            .primary_monitor()
            .ok()
            .flatten()
            .ok_or(format!("{why}; no monitor found either"))?;
        let (p, s) = (monitor.position(), monitor.size());
        Ok::<_, String>([p.x, p.y, s.width as i32, s.height as i32])
    })?;
    let scale = win
        .available_monitors()
        .ok()
        .and_then(|monitors| {
            monitors.into_iter().find(|m| {
                let (p, s) = (m.position(), m.size());
                game[0] >= p.x
                    && game[0] < p.x + s.width as i32
                    && game[1] >= p.y
                    && game[1] < p.y + s.height as i32
            })
        })
        .or_else(|| win.primary_monitor().ok().flatten())
        .map_or(1.0, |m| m.scale_factor());
    Ok((game, scale))
}

/// Places the riven window beside the riven card over the game window, or
/// on the primary monitor when the game is not running, and shows it. The
/// window sizes itself to what it shows.
pub(crate) fn show_riven(app: &tauri::AppHandle) -> Result<(), String> {
    let win = ensure(app, RIVEN)?;
    let (game, scale) = game_area(&win)?;
    let (x, y) = riven_place(game, scale, saved_offset(app, "riven"));
    let _ = win.set_position(tauri::Position::Logical(tauri::LogicalPosition { x, y }));
    win.show().map_err(|e| e.to_string())
}

/// Physical bounds for the status line window, centred over the game client
/// area. Its card sits 24 logical pixels below the top; the window starts 16
/// pixels higher, the room the page leaves above the card for its shadow.
fn status_bounds(game: [i32; 4], scale: f64, offset: (f64, f64)) -> (i32, i32, u32, u32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let width = (STATUS_WIDTH * scale).round() as u32;
    let height = (STATUS_HEIGHT * scale).round() as u32;
    let x = game[0] + ((game[2] - width as i32) as f64 / 2.0 + offset.0 * scale).round() as i32;
    let y = game[1] + ((8.0 + offset.1) * scale).round() as i32;
    (x, y, width, height)
}

/// Places the click-through status line at the top centre of the game window.
#[tauri::command]
pub(crate) async fn show_overlay_status_window(app: tauri::AppHandle) -> Result<(), String> {
    off_main(move || show_status(&app, STATUS_WIDTH, STATUS_HEIGHT)).await
}

/// Takes the status line off screen once it has nothing to show.
#[tauri::command]
pub(crate) fn park_overlay_status_window(app: tauri::AppHandle) -> Result<(), String> {
    release(&app, STATUS)
}

/// Runs `job` on a blocking thread, off the main thread, so it may call
/// [`ensure`].
pub(crate) async fn off_main<T: Send + 'static>(
    job: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(job)
        .await
        .map_err(|e| e.to_string())?
}

/// Places the status line at the top centre of the game window.
pub(crate) fn show_status_line(app: &tauri::AppHandle) -> Result<(), String> {
    show_status(app, STATUS_WIDTH, STATUS_HEIGHT)
}

/// Places the persistent Page Up/Page Down prompt over the game.
pub(crate) fn show_testing_feedback(app: &tauri::AppHandle) -> Result<(), String> {
    show_status(app, TESTING_FEEDBACK_WIDTH, TESTING_FEEDBACK_HEIGHT)
}

fn show_status(app: &tauri::AppHandle, width: f64, height: f64) -> Result<(), String> {
    let win = ensure(app, STATUS)?;
    let (game, scale) = game_area(&win)?;
    let mut bounds = status_bounds(game, scale, saved_offset(app, "status"));
    bounds.0 -= (((width - STATUS_WIDTH) * scale) / 2.0).round() as i32;
    bounds.2 = (width * scale).round() as u32;
    bounds.3 = (height * scale).round() as u32;
    let (x, y, width, height) = bounds;
    let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize { width, height }));
    let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition { x, y }));
    let _ = win.set_always_on_top(true);
    win.show().map_err(|e| e.to_string())
}

/// Returns the Warframe game CLIENT AREA as [x, y, width, height] in screen pixels.
/// Uses GetClientRect + ClientToScreen so the rect matches what the OCR captures —
/// both exclude the window title bar and borders in windowed mode.
#[tauri::command]
pub(crate) fn get_warframe_window_rect() -> Result<[i32; 4], String> {
    use hexdesk_platform::{Platform, WindowManager};
    Platform::get_warframe_window_rect()
}

/// Position and show the pick window without emitting a payload — used by the
/// outline toggle and by live offset changes, which only need the placement.
#[tauri::command]
pub(crate) async fn show_relic_pick_window(app: tauri::AppHandle) {
    if let Err(reason) = off_main(move || show_relic_pick(&app)).await {
        hexdesk_diag::debug!(relic_pick, reason = %reason, "Relic Pick preview not shown");
    }
}

/// Places the Relic Reward window over the game and brings it on screen.
/// The caller passes physical pixels.
#[tauri::command]
pub(crate) async fn show_overlay_window(
    app: tauri::AppHandle,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
) -> Result<(), String> {
    off_main(move || show_reward(&app, x, y, w, h)).await
}

fn show_reward(app: &tauri::AppHandle, x: i32, y: i32, w: u32, h: u32) -> Result<(), String> {
    let win = ensure(app, RELIC_REWARD)?;
    let _ = win.set_size(tauri::Size::Physical(tauri::PhysicalSize {
        width: w,
        height: h,
    }));
    // Offsets are stored as logical pixels: scale them with the window's own
    // monitor so the shift reads the same at any DPI.
    let (off_x, off_y) = saved_offset(app, "relic");
    let scale = win.scale_factor().unwrap_or(1.0);
    let _ = win.set_position(tauri::Position::Physical(tauri::PhysicalPosition {
        x: x + (off_x * scale).round() as i32,
        y: y + (off_y * scale).round() as i32,
    }));
    let _ = win.show();
    let _ = win.set_always_on_top(true);
    Ok(())
}

/// Takes the Relic Reward window off screen.
#[tauri::command]
pub(crate) fn move_overlay_offscreen(app: tauri::AppHandle) -> Result<(), String> {
    release(&app, RELIC_REWARD)
}

/// Takes the Relic Reward window off screen.
pub(crate) fn park_reward(app: &tauri::AppHandle) {
    let _ = release(app, RELIC_REWARD);
}

/// Takes the Relic Pick window off screen.
pub(crate) fn park_relic_pick(app: &tauri::AppHandle) -> Result<(), String> {
    release(app, RELIC_PICK)
}

/// Takes the Relic Pick window off screen when its Settings preview ends.
#[tauri::command]
pub(crate) fn park_relic_pick_window(app: tauri::AppHandle) -> Result<(), String> {
    park_relic_pick(&app)
}

/// Takes the riven window off screen: its close button and the end of its
/// Settings preview.
#[tauri::command]
pub(crate) fn hide_riven_window(app: tauri::AppHandle) -> Result<(), String> {
    release(&app, RIVEN)
}

/// Whether an overlay window is on screen.
pub(crate) fn visible(app: &tauri::AppHandle, label: &str) -> bool {
    app.get_webview_window(label)
        .is_some_and(|w| w.is_visible().unwrap_or(false))
}

/// Whether the Relic Pick window is on screen.
pub(crate) fn relic_pick_visible(app: &tauri::AppHandle) -> bool {
    app.get_webview_window(RELIC_PICK).is_some_and(|win| {
        win.is_visible().unwrap_or(false)
            && win
                .outer_position()
                .map_or(true, |position| position.y != PARKED_Y)
    })
}

/// Where an overlay window is and whether it can be seen, for the log:
/// "x=1700 y=20 w=440 h=600 visible on_top", or why that is not known.
pub(crate) fn describe(app: &tauri::AppHandle, label: &str) -> String {
    let Some(win) = app.get_webview_window(label) else {
        return "window does not exist".to_string();
    };
    let position = win
        .outer_position()
        .map(|p| format!("x={} y={}", p.x, p.y))
        .unwrap_or_else(|e| format!("position unknown ({e})"));
    let size = win
        .outer_size()
        .map(|s| format!("w={} h={}", s.width, s.height))
        .unwrap_or_else(|e| format!("size unknown ({e})"));
    let visible = if win.is_visible().unwrap_or(false) {
        "visible"
    } else {
        "hidden"
    };
    let on_top = if win.is_always_on_top().unwrap_or(false) {
        " on_top"
    } else {
        ""
    };
    format!("{position} {size} {visible}{on_top}")
}

#[cfg(test)]
mod tests {
    use super::{pick_x, riven_place, status_bounds};

    #[test]
    fn the_pick_window_keeps_its_right_edge_off_the_monitor_edge() {
        // 460 px wide on a 1920 px monitor: right edge 100 px from the edge.
        assert_eq!(pick_x(1920.0, 460.0, 0.0), 1360.0);
        // Twice as wide at a larger overlay size: it moves left, not off screen.
        assert_eq!(pick_x(1920.0, 920.0, 0.0), 900.0);
        // The user's offset still applies.
        assert_eq!(pick_x(2560.0, 460.0, -40.0), 1960.0);
    }

    #[test]
    fn the_riven_window_sits_left_over_the_game_window() {
        // A 2560 by 1440 game window at 150 % scale, moved 20 px right.
        assert_eq!(
            riven_place([0, 0, 2560, 1440], 1.5, (20.0, 0.0)),
            (30.0, 192.0)
        );
        // An unknown scale counts as 100 %.
        assert_eq!(
            riven_place([100, 50, 1920, 1080], 0.0, (0.0, -10.0)),
            (110.0, 256.0)
        );
    }

    #[test]
    fn the_status_line_is_centred_at_the_top_of_the_game_window() {
        assert_eq!(
            status_bounds([100, 50, 1920, 1080], 1.0, (0.0, 0.0)),
            (840, 58, 440, 52)
        );
        assert_eq!(
            status_bounds([1920, 0, 2560, 1440], 1.5, (20.0, -10.0)),
            (2900, -3, 660, 78)
        );
    }
}
