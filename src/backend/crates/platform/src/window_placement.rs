//! Where a window sits and whether it is maximized, as the operating system
//! keeps it, and where a saved window may go back to.
//!
//! Windows keeps a window's normal (restored) rectangle apart from its
//! maximized state, so the normal rectangle is right even while the window
//! is maximized, and restoring it first puts a maximized window back on the
//! monitor it was maximized on.

use std::io;

/// A rectangle in physical screen pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl Rect {
    fn right(&self) -> i32 {
        self.x + self.width
    }

    fn bottom(&self) -> i32 {
        self.y + self.height
    }

    fn contains(&self, other: &Rect) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.right() <= self.right()
            && other.bottom() <= self.bottom()
    }

    fn overlap(&self, other: &Rect) -> i64 {
        let w = (self.right().min(other.right()) - self.x.max(other.x)).max(0) as i64;
        let h = (self.bottom().min(other.bottom()) - self.y.max(other.y)).max(0) as i64;
        w * h
    }
}

/// A window's normal rectangle and whether it is maximized.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placement {
    /// Where the window is when it is neither maximized nor minimized.
    pub normal: Rect,
    /// Maximized, or minimized from a maximized state.
    pub maximized: bool,
}

/// A connected monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Monitor {
    /// The part of the monitor windows can use: without the taskbar.
    pub work: Rect,
    pub primary: bool,
}

/// Where a saved normal rectangle goes back to. Unchanged while it lies fully
/// in the work area of a connected monitor. Otherwise it goes to the monitor
/// it overlaps most, or the primary monitor when it overlaps none (its
/// monitor was disconnected), shrunk to that work area when it is larger and
/// moved in until it is fully visible. `None` without monitors.
pub fn fit(rect: Rect, monitors: &[Monitor]) -> Option<Rect> {
    if monitors.iter().any(|m| m.work.contains(&rect)) {
        return Some(rect);
    }
    let target = monitors
        .iter()
        .max_by_key(|m| (m.work.overlap(&rect), m.primary))
        .filter(|m| m.work.overlap(&rect) > 0)
        .or_else(|| monitors.iter().find(|m| m.primary))
        .or_else(|| monitors.first())?;
    let work = target.work;
    let width = rect.width.min(work.width);
    let height = rect.height.min(work.height);
    Some(Rect {
        x: rect.x.clamp(work.x, work.right() - width),
        y: rect.y.clamp(work.y, work.bottom() - height),
        width,
        height,
    })
}

/// The placement of the window `hwnd` (a Win32 `HWND`).
///
/// The normal rectangle is in workspace coordinates, which equal screen
/// coordinates unless the taskbar sits at the top or left of the screen.
/// [`set`] takes the same coordinates, so a saved placement goes back where
/// it was.
pub fn get(hwnd: isize) -> io::Result<Placement> {
    imp::get(hwnd)
}

/// Moves the window `hwnd` to `normal` without showing it. The caller
/// maximizes it afterwards when the placement says so, which maximizes it on
/// the monitor `normal` lies on.
pub fn set(hwnd: isize, normal: Rect) -> io::Result<()> {
    imp::set(hwnd, normal)
}

#[cfg(windows)]
mod imp {
    use std::io;
    use std::mem;

    use windows_sys::Win32::Foundation::{HWND, RECT};
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowPlacement, SetWindowPlacement, SW_HIDE, SW_SHOWMAXIMIZED, SW_SHOWMINIMIZED,
        WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED,
    };

    use super::{Placement, Rect};

    fn placement_of(hwnd: HWND) -> io::Result<WINDOWPLACEMENT> {
        let mut placement: WINDOWPLACEMENT = unsafe { mem::zeroed() };
        placement.length = mem::size_of::<WINDOWPLACEMENT>() as u32;
        if unsafe { GetWindowPlacement(hwnd, &mut placement) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(placement)
    }

    pub(super) fn get(hwnd: isize) -> io::Result<Placement> {
        let placement = placement_of(hwnd as HWND)?;
        let r = placement.rcNormalPosition;
        let show = placement.showCmd as i32;
        let maximized = show == SW_SHOWMAXIMIZED
            || (show == SW_SHOWMINIMIZED && placement.flags & WPF_RESTORETOMAXIMIZED != 0);
        Ok(Placement {
            normal: Rect {
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            },
            maximized,
        })
    }

    pub(super) fn set(hwnd: isize, normal: Rect) -> io::Result<()> {
        let hwnd = hwnd as HWND;
        let mut placement = placement_of(hwnd)?;
        placement.flags = 0;
        placement.showCmd = SW_HIDE as u32;
        placement.rcNormalPosition = RECT {
            left: normal.x,
            top: normal.y,
            right: normal.x + normal.width,
            bottom: normal.y + normal.height,
        };
        // Twice: moving to a monitor with another scale makes Windows rescale
        // the window on the way, and the second call puts the size back.
        for _ in 0..2 {
            if unsafe { SetWindowPlacement(hwnd, &placement) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    use super::{Placement, Rect};

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "window placement is only available on Windows",
        )
    }

    pub(super) fn get(_hwnd: isize) -> io::Result<Placement> {
        Err(unsupported())
    }

    pub(super) fn set(_hwnd: isize, _normal: Rect) -> io::Result<()> {
        Err(unsupported())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    /// A 2560 by 1440 primary monitor with a 48 px taskbar, and a portrait
    /// 1080 by 1920 monitor to its right, 232 px higher.
    const MONITORS: [Monitor; 2] = [
        Monitor {
            work: rect(0, 0, 2560, 1392),
            primary: true,
        },
        Monitor {
            work: rect(2560, -232, 1080, 1872),
            primary: false,
        },
    ];

    #[test]
    fn a_window_inside_a_monitor_stays_where_it_was() {
        assert_eq!(
            fit(rect(2600, -200, 900, 1200), &MONITORS),
            Some(rect(2600, -200, 900, 1200))
        );
        assert_eq!(
            fit(rect(100, 100, 1200, 800), &MONITORS),
            Some(rect(100, 100, 1200, 800))
        );
    }

    #[test]
    fn a_window_over_the_edge_goes_fully_onto_the_monitor_it_covers_most() {
        // Mostly on the portrait monitor, sticking out at the bottom.
        assert_eq!(
            fit(rect(2500, 1000, 900, 1000), &MONITORS),
            Some(rect(2560, 640, 900, 1000))
        );
    }

    #[test]
    fn a_window_of_a_disconnected_monitor_opens_on_the_primary_one() {
        let primary_only = [MONITORS[0]];
        assert_eq!(
            fit(rect(2600, -200, 900, 1200), &primary_only),
            Some(rect(1660, 0, 900, 1200))
        );
    }

    #[test]
    fn a_window_larger_than_the_work_area_is_shrunk_to_it() {
        // The maximized frame of the primary monitor, saved as a normal size.
        assert_eq!(
            fit(rect(-8, -8, 2576, 1408), &MONITORS),
            Some(rect(0, 0, 2560, 1392))
        );
    }

    #[test]
    fn without_monitors_there_is_no_place() {
        assert_eq!(fit(rect(0, 0, 800, 600), &[]), None);
    }
}
