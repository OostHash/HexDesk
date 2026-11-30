//! Starting an app when the user signs in to Windows.
//!
//! The entry is a value under the user's own `Run` key, so it needs no admin
//! rights. The value holds the path of the running executable; an app that
//! writes it again at each start keeps it right after an update moves the
//! executable.
//! See <https://learn.microsoft.com/en-us/windows/win32/setupapi/run-and-runonce-registry-keys>.

use std::io;
use std::path::Path;

/// The command stored for `exe`: its path in quotes, so a path with spaces
/// starts the right file.
pub fn command_for(exe: &Path) -> String {
    format!("\"{}\"", exe.display())
}

/// The command stored under `name`, or `None` when there is no entry.
pub fn registered(name: &str) -> io::Result<Option<String>> {
    imp::registered(name)
}

/// Starts `exe` at sign-in under `name`, replacing an entry of that name.
pub fn enable(name: &str, exe: &Path) -> io::Result<()> {
    imp::enable(name, &command_for(exe))
}

/// Removes the entry `name`. No entry is not an error.
pub fn disable(name: &str) -> io::Result<()> {
    imp::disable(name)
}

#[cfg(windows)]
mod imp {
    use std::io;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS, WIN32_ERROR};
    use windows_sys::Win32::System::Registry::{
        RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ,
    };

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn check(status: WIN32_ERROR) -> io::Result<()> {
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(status as i32))
        }
    }

    pub(super) fn registered(name: &str) -> io::Result<Option<String>> {
        let key = wide(RUN_KEY);
        let value = wide(name);
        let mut size: u32 = 0;
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut size,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        check(status)?;
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        Ok(Some(String::from_utf16_lossy(&buffer[..len])))
    }

    pub(super) fn enable(name: &str, command: &str) -> io::Result<()> {
        let key = wide(RUN_KEY);
        let value = wide(name);
        let data = wide(command);
        check(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                value.as_ptr(),
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            )
        })
    }

    pub(super) fn disable(name: &str) -> io::Result<()> {
        let key = wide(RUN_KEY);
        let value = wide(name);
        let status = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), value.as_ptr()) };
        if status == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        check(status)
    }
}

#[cfg(not(windows))]
mod imp {
    use std::io;

    fn unsupported() -> io::Error {
        io::Error::new(
            io::ErrorKind::Unsupported,
            "starting at sign-in is only implemented for Windows",
        )
    }

    pub(super) fn registered(_name: &str) -> io::Result<Option<String>> {
        Ok(None)
    }

    pub(super) fn enable(_name: &str, _command: &str) -> io::Result<()> {
        Err(unsupported())
    }

    pub(super) fn disable(_name: &str) -> io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn the_command_quotes_the_path() {
        assert_eq!(
            command_for(Path::new(r"C:\Program Files\HexDesk\hexdesk.exe")),
            r#""C:\Program Files\HexDesk\hexdesk.exe""#
        );
    }

    #[cfg(windows)]
    #[test]
    fn an_entry_can_be_added_read_and_removed() {
        let name = format!("HexDesk test {}", std::process::id());
        let exe = Path::new(r"C:\HexDesk test\hexdesk.exe");
        assert_eq!(registered(&name).unwrap(), None);
        enable(&name, exe).unwrap();
        assert_eq!(registered(&name).unwrap(), Some(command_for(exe)));
        disable(&name).unwrap();
        assert_eq!(registered(&name).unwrap(), None);
        disable(&name).unwrap();
    }
}
