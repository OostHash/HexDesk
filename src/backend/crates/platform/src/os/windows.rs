//! Windows platform implementation.

use super::*;

// ─── Credential Store ─────────────────────────────────────────────────────────

pub fn save_credentials(target: &str, email: &str, token: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Credentials::{
        CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC,
    };

    let target_wide: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
    let user_wide: Vec<u16> = OsStr::new(email).encode_wide().chain(Some(0)).collect();
    let token_bytes = token.as_bytes();

    let cred = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target_wide.as_ptr() as *mut _,
        Comment: std::ptr::null_mut(),
        LastWritten: unsafe { std::mem::zeroed() },
        CredentialBlobSize: token_bytes.len() as u32,
        CredentialBlob: token_bytes.as_ptr() as *mut _,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: std::ptr::null_mut(),
        TargetAlias: std::ptr::null_mut(),
        UserName: user_wide.as_ptr() as *mut _,
    };
    let ok = unsafe { CredWriteW(&cred, 0) };
    if ok == 0 {
        Err("Failed to save to Windows Credential Manager".into())
    } else {
        Ok(())
    }
}

pub fn load_credentials(target: &str) -> Result<Option<(String, String)>, String> {
    use std::ffi::OsStr;
    use std::mem::MaybeUninit;
    use std::os::windows::ffi::OsStrExt;
    use std::slice;
    use windows_sys::Win32::Security::Credentials::{
        CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC,
    };

    let target_wide: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
    let mut cred_ptr = MaybeUninit::<*mut CREDENTIALW>::uninit();
    let ok = unsafe {
        CredReadW(
            target_wide.as_ptr(),
            CRED_TYPE_GENERIC,
            0,
            cred_ptr.as_mut_ptr(),
        )
    };
    if ok == 0 {
        return Ok(None);
    }
    // CredReadW writes the pointer only when it succeeds, and the buffer it
    // points to stays valid until CredFree.
    let cred_ptr = unsafe { cred_ptr.assume_init() };
    if cred_ptr.is_null() {
        return Ok(None);
    }

    let (user_name, credential_blob, credential_blob_size) = unsafe {
        (
            (*cred_ptr).UserName,
            (*cred_ptr).CredentialBlob,
            (*cred_ptr).CredentialBlobSize,
        )
    };
    let email = unsafe {
        let ptr = user_name;
        if ptr.is_null() {
            String::new()
        } else {
            let len = (0..).take_while(|&i| *ptr.offset(i) != 0).count();
            String::from_utf16_lossy(slice::from_raw_parts(ptr, len))
        }
    };
    let token = unsafe {
        if credential_blob.is_null() || credential_blob_size == 0 {
            String::new()
        } else {
            String::from_utf8_lossy(slice::from_raw_parts(
                credential_blob,
                credential_blob_size as usize,
            ))
            .to_string()
        }
    };
    unsafe {
        CredFree(cred_ptr as *mut _);
    }
    Ok(Some((email, token)))
}

pub fn delete_credentials(target: &str) -> Result<(), String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Security::Credentials::{CredDeleteW, CRED_TYPE_GENERIC};
    let target_wide: Vec<u16> = OsStr::new(target).encode_wide().chain(Some(0)).collect();
    unsafe {
        CredDeleteW(target_wide.as_ptr(), CRED_TYPE_GENERIC, 0);
    }
    Ok(())
}

// ─── Process Access ───────────────────────────────────────────────────────────

pub fn find_warframe_pid() -> Option<u32> {
    use std::mem;
    use windows_sys::Win32::{
        Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32First, Process32Next, PROCESSENTRY32,
            TH32CS_SNAPPROCESS,
        },
    };
    // CreateToolhelp32Snapshot can fail sporadically while processes are
    // spawning/exiting (e.g. during Warframe startup via the launcher). Only a
    // failed snapshot is worth retrying; a successful enumeration without a
    // match genuinely means "not found".
    for _ in 0..3 {
        let found = unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                None::<Option<u32>>
            } else {
                let mut entry: PROCESSENTRY32 = mem::zeroed();
                entry.dwSize = mem::size_of::<PROCESSENTRY32>() as u32;

                let mut found = None;
                if Process32First(snapshot, &mut entry) != 0 {
                    loop {
                        let name_len = entry.szExeFile.iter().position(|&b| b == 0).unwrap_or(260);
                        // szExeFile holds ANSI bytes typed as C `char`, which is i8.
                        let bytes: Vec<u8> = entry.szExeFile[..name_len]
                            .iter()
                            .map(|&b| b as u8)
                            .collect();
                        let name = String::from_utf8_lossy(&bytes).to_lowercase();
                        if is_game_process(&name) {
                            found = Some(entry.th32ProcessID);
                            break;
                        }
                        if Process32Next(snapshot, &mut entry) == 0 {
                            break;
                        }
                    }
                }
                CloseHandle(snapshot);
                Some(found)
            }
        };
        match found {
            // Snapshot succeeded (with or without a match): definitive result.
            Some(pid) => return pid,
            // Snapshot failed: wait briefly and retry.
            None => std::thread::sleep(std::time::Duration::from_millis(50)),
        }
    }
    None
}

/// True for the actual game process; launcher/helper processes excluded.
fn is_game_process(name: &str) -> bool {
    name.starts_with("warframe")
        && !name.contains("launcher")
        && !name.contains("companion")
        && !name.contains("crash")
        && !name.contains("downloader")
        && !name.contains("installer")
        && !name.contains("updater")
}

// ─── Process Handle ──────────────────────────────────────────────────────────

pub struct WindowsProcessHandle {
    handle: windows_sys::Win32::Foundation::HANDLE,
}

impl Drop for WindowsProcessHandle {
    fn drop(&mut self) {
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.handle);
        }
    }
}

impl ProcessHandle for WindowsProcessHandle {
    fn read_into(&self, addr: usize, buf: &mut [u8]) -> usize {
        use std::ffi::c_void;
        use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;

        unsafe {
            let mut n = 0usize;
            let ok = ReadProcessMemory(
                self.handle,
                addr as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                buf.len(),
                &mut n,
            );
            if ok == 0 {
                0
            } else {
                n
            }
        }
    }

    fn regions_from(&self, from: usize) -> Box<dyn Iterator<Item = MemoryRegionInfo> + '_> {
        Box::new(RegionIter {
            handle: self,
            addr: from,
        })
    }
}

struct RegionIter<'a> {
    handle: &'a WindowsProcessHandle,
    addr: usize,
}

impl Iterator for RegionIter<'_> {
    type Item = MemoryRegionInfo;

    fn next(&mut self) -> Option<MemoryRegionInfo> {
        use std::ffi::c_void;
        use std::mem;
        use windows_sys::Win32::System::Memory::{
            VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT,
        };

        unsafe {
            let mut mbi: MEMORY_BASIC_INFORMATION = mem::zeroed();
            if VirtualQueryEx(
                self.handle.handle,
                self.addr as *const c_void,
                &mut mbi,
                mem::size_of::<MEMORY_BASIC_INFORMATION>(),
            ) == 0
            {
                return None;
            }

            let region_end = (mbi.BaseAddress as usize).saturating_add(mbi.RegionSize);
            if region_end <= self.addr {
                return None;
            }
            self.addr = region_end;

            let protect = mbi.Protect;
            Some(MemoryRegionInfo {
                base_address: mbi.BaseAddress as usize,
                region_size: mbi.RegionSize,
                is_committed: mbi.State == MEM_COMMIT,
                is_readable: mbi.State == MEM_COMMIT
                    && (protect & 0x02 != 0
                        || protect & 0x04 != 0
                        || protect & 0x08 != 0
                        || protect & 0x20 != 0
                        || protect & 0x40 != 0
                        || protect & 0x80 != 0),
                is_executable: protect & 0x10 != 0 || protect & 0x20 != 0 || protect & 0x40 != 0,
                backing: if mbi.Type == 0x1000000 {
                    RegionBacking::File
                } else if mbi.State != MEM_COMMIT {
                    RegionBacking::Kernel
                } else {
                    RegionBacking::Anonymous
                },
            })
        }
    }
}

pub fn open_process(pid: u32) -> Result<Box<dyn ProcessHandle>, String> {
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ,
    };

    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, 0, pid);
        if handle.is_null() {
            let err = windows_sys::Win32::Foundation::GetLastError();
            return Err(format!("OpenProcess failed (error {})", err));
        }
        Ok(Box::new(WindowsProcessHandle { handle }))
    }
}

/// Whether this process runs with an elevated token.
pub fn is_elevated() -> Option<bool> {
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    unsafe {
        let mut token: HANDLE = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut returned = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elevation as *mut _ as *mut core::ffi::c_void,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut returned,
        );
        CloseHandle(token);
        (ok != 0).then_some(elevation.TokenIsElevated != 0)
    }
}

// Screen capture and OCR live in src/backend/crates/capture.

// ─── Locale ───────────────────────────────────────────────────────────────────

pub fn get_system_locale() -> String {
    let mut buf = [0u16; 85]; // LOCALE_NAME_MAX_LENGTH
    let len = unsafe {
        windows_sys::Win32::Globalization::GetUserDefaultLocaleName(
            buf.as_mut_ptr(),
            buf.len() as i32,
        )
    };
    if len > 1 {
        String::from_utf16_lossy(&buf[..(len as usize - 1)])
    } else {
        "en-US".to_string()
    }
}

// ─── Window Management ────────────────────────────────────────────────────────

pub fn get_warframe_window_rect() -> Result<[i32; 4], String> {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, GetClientRect};

    let title: Vec<u16> = "Warframe\0".encode_utf16().collect();
    let hwnd = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
    if hwnd.is_null() {
        return Err("Warframe window not found".into());
    }

    let mut r = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    unsafe { GetClientRect(hwnd, &mut r) };
    let mut origin = POINT { x: 0, y: 0 };
    unsafe { ClientToScreen(hwnd, &mut origin) };

    Ok([origin.x, origin.y, r.right - r.left, r.bottom - r.top])
}
