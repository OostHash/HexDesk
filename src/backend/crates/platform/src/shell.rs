//! How the Windows shell draws the taskbar, for icons shown in it.

/// Whether the taskbar uses the light theme. Dark when unknown, the Windows
/// default. See the `SystemUsesLightTheme` value under
/// `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize`.
pub fn taskbar_is_light() -> bool {
    imp::taskbar_is_light()
}

/// The size in pixels of a small icon, as the notification area shows it at
/// the current display scale: 16 at 100 %, 24 at 150 %, 32 at 200 %.
pub fn small_icon_size() -> u32 {
    imp::small_icon_size()
}

/// The smallest of `sizes` (ascending) that is at least `wanted`, else the
/// largest, so an icon is only ever scaled down.
pub fn pick_size(sizes: &[u32], wanted: u32) -> Option<u32> {
    sizes
        .iter()
        .copied()
        .find(|&size| size >= wanted)
        .or_else(|| sizes.last().copied())
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::Foundation::ERROR_SUCCESS;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSMICON};

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    pub(super) fn taskbar_is_light() -> bool {
        let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
        let value = wide("SystemUsesLightTheme");
        let mut data: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_DWORD,
                std::ptr::null_mut(),
                (&mut data as *mut u32).cast(),
                &mut size,
            )
        };
        status == ERROR_SUCCESS && data != 0
    }

    pub(super) fn small_icon_size() -> u32 {
        match unsafe { GetSystemMetrics(SM_CXSMICON) } {
            size if size > 0 => size as u32,
            _ => 16,
        }
    }
}

#[cfg(not(windows))]
mod imp {
    pub(super) fn taskbar_is_light() -> bool {
        false
    }

    pub(super) fn small_icon_size() -> u32 {
        16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_smallest_size_that_is_large_enough() {
        let sizes = [16, 24, 32, 48];
        assert_eq!(pick_size(&sizes, 16), Some(16));
        assert_eq!(pick_size(&sizes, 20), Some(24));
        assert_eq!(pick_size(&sizes, 32), Some(32));
        assert_eq!(pick_size(&sizes, 64), Some(48));
        assert_eq!(pick_size(&[], 16), None);
    }
}
