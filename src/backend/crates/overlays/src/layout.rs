//! Where overlays go: their built-in places over the game window and the
//! monitor, and where one lands when the player drops it after dragging.
//!
//! Positions and sizes are physical pixels on the screen unless a function
//! says logical; offsets are the logical pixels the settings file keeps on
//! top of an overlay's built-in place. The game window is the area overlays
//! snap and stay in.

/// The grid an overlay snaps to, in logical pixels from the game window's
/// top-left corner, so dropped overlays line up with each other.
pub const GRID: f64 = 10.0;

/// The furthest an offset can move an overlay from its built-in place, in
/// logical pixels.
pub const OFFSET_LIMIT: f64 = 3000.0;

/// A rectangle: x, y, width, height.
pub type Rect = [i32; 4];

/// Where a dropped overlay goes: its top-left corner on the grid of the game
/// window, kept inside the game window. `window` is where the player let go
/// (x, y, width, height); `scale` is the monitor's scale factor. With
/// `keep_x` the overlay keeps that x and only moves up or down.
pub fn snap(window: Rect, game: Rect, scale: f64, keep_x: Option<i32>) -> (i32, i32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let grid = GRID * scale;
    let [x, y, w, h] = window;
    let [gx, gy, gw, gh] = game;
    let on_grid = |pos: i32, origin: i32| {
        origin + (((pos - origin) as f64 / grid).round() * grid).round() as i32
    };
    // A window larger than the game keeps its top-left corner in the game.
    let inside = |pos: i32, origin: i32, room: i32| pos.min(origin + (room).max(0)).max(origin);
    let x = keep_x.unwrap_or_else(|| inside(on_grid(x, gx), gx, gw - w));
    let y = inside(on_grid(y, gy), gy, gh - h);
    (x, y)
}

/// The offset after a drop: the saved offset moved by how far the overlay
/// went, from where it was picked up to where it landed, in logical pixels
/// and within [`OFFSET_LIMIT`].
pub fn moved_offset(
    offset: (f64, f64),
    from: (i32, i32),
    to: (i32, i32),
    scale: f64,
) -> (f64, f64) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let axis = |offset: f64, from: i32, to: i32| {
        (offset + (to - from) as f64 / scale)
            .round()
            .clamp(-OFFSET_LIMIT, OFFSET_LIMIT)
    };
    (axis(offset.0, from.0, to.0), axis(offset.1, from.1, to.1))
}

/// Gap between the Relic Pick window and the monitor's right edge, in
/// logical pixels.
pub const PICK_RIGHT_MARGIN: f64 = 100.0;

/// The status line window's size at 100 %, in logical pixels.
pub const STATUS_WIDTH: f64 = 440.0;
pub const STATUS_HEIGHT: f64 = 52.0;

/// Left edge of the Relic Pick window, in logical pixels: its right edge
/// sits [`PICK_RIGHT_MARGIN`] from the monitor's right edge, whatever width
/// the window has (it follows the overlay size), then the user's offset.
pub fn pick_x(monitor_width: f64, window_width: f64, offset_x: f64) -> f64 {
    (monitor_width - PICK_RIGHT_MARGIN - window_width + offset_x).round()
}

/// Where the riven window's top-left corner goes, in logical pixels: 10 px
/// from the game window's left edge and 20 % down its height, moved by the
/// user's offset. `game` is the game window in physical pixels (x, y, width,
/// height) and `scale` the scale factor of its monitor.
pub fn riven_place(game: Rect, scale: f64, offset: (f64, f64)) -> (f64, f64) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let [x, y, _, h] = game.map(|v| v as f64 / scale);
    (
        (x + 10.0 + offset.0).round(),
        (y + h * 0.2 + offset.1).round(),
    )
}

/// Physical bounds for the status line window, centred over the game client
/// area. Its card sits 24 logical pixels below the top; the window starts 16
/// pixels higher, the room the page leaves above the card for its shadow.
pub fn status_bounds(game: Rect, scale: f64, offset: (f64, f64)) -> (i32, i32, u32, u32) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let width = (STATUS_WIDTH * scale).round() as u32;
    let height = (STATUS_HEIGHT * scale).round() as u32;
    let x = game[0] + ((game[2] - width as i32) as f64 / 2.0 + offset.0 * scale).round() as i32;
    let y = game[1] + ((8.0 + offset.1) * scale).round() as i32;
    (x, y, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GAME: Rect = [100, 50, 1920, 1080];

    #[test]
    fn a_drop_lands_on_the_ten_pixel_grid_of_the_game_window() {
        assert_eq!(snap([1234, 567, 300, 200], GAME, 1.0, None), (1230, 570));
        // At 150 % the grid is 15 physical pixels.
        assert_eq!(snap([1234, 567, 300, 200], GAME, 1.5, None), (1240, 560));
    }

    #[test]
    fn a_drop_stays_inside_the_game_window() {
        assert_eq!(snap([-400, 20, 300, 200], GAME, 1.0, None), (100, 50));
        assert_eq!(snap([1900, 1100, 300, 200], GAME, 1.0, None), (1720, 930));
        // Wider than the game: its left edge stays on the game's left edge.
        assert_eq!(snap([500, 300, 2500, 200], GAME, 1.0, None), (100, 300));
    }

    #[test]
    fn a_locked_overlay_only_moves_up_or_down() {
        assert_eq!(
            snap([640, 412, 1920, 300], GAME, 1.0, Some(100)),
            (100, 410)
        );
    }

    #[test]
    fn the_offset_moves_by_the_distance_dropped_in_logical_pixels() {
        assert_eq!(
            moved_offset((20.0, 0.0), (1000, 400), (1150, 370), 1.5),
            (120.0, -20.0)
        );
        assert_eq!(moved_offset((0.0, 0.0), (0, 0), (0, 0), 1.0), (0.0, 0.0));
        assert_eq!(
            moved_offset((2990.0, 0.0), (0, 0), (100, 0), 1.0),
            (3000.0, 0.0)
        );
    }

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
