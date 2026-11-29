//! Where an overlay lands when the player drops it after dragging.
//!
//! Positions and sizes are physical pixels on the screen; offsets are the
//! logical pixels the settings file keeps on top of an overlay's built-in
//! place. The game window is the area overlays snap and stay in.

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
}
