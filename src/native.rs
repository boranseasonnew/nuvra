use std::path::Path;
use windows_sys::Win32::{
    Foundation::*,
    Security::Cryptography::*,
    System::{DataExchange::GetClipboardOwner, Threading::*},
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

pub fn excluded(list: &str) -> bool {
    if list.trim().is_empty() {
        return false;
    }
    let Some(name) = clipboard_owner() else {
        return true;
    };
    list.split([',', ';'])
        .any(|x| x.trim().eq_ignore_ascii_case(&name))
}
pub fn clipboard_owner() -> Option<String> {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetClipboardOwner(), &mut pid);
        if pid == 0 {
            return None;
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return None;
        }
        let mut buf = [0u16; 32768];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let name = Path::new(&path)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        Some(name.into_owned())
    }
}

// DPAPI binds persisted data to the current Windows account. Never fall back to plain text.
pub fn protect(bytes: &[u8], seal: bool) -> std::io::Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    let src = CRYPT_INTEGER_BLOB {
        cbData: bytes.len() as u32,
        pbData: bytes.as_ptr() as *mut _,
    };
    let mut dst = CRYPT_INTEGER_BLOB::default();
    unsafe {
        let ok = if seal {
            CryptProtectData(
                &src,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        } else {
            CryptUnprotectData(
                &src,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut dst,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let result = std::slice::from_raw_parts(dst.pbData, dst.cbData as usize).to_vec();
        LocalFree(dst.pbData.cast());
        Ok(result)
    }
}

thread_local! {static LAST:std::cell::Cell<(isize,u32)>=const{std::cell::Cell::new((0,0))};}
pub fn previous(h: isize) {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(h as HWND, &mut pid);
    }
    if pid != 0 && pid != std::process::id() {
        LAST.set((h, pid));
    }
}
pub fn paste() -> bool {
    let (hwnd, pid) = LAST.get();
    if hwnd == 0 {
        return false;
    }
    let hwnd = hwnd as HWND;
    unsafe {
        let mut actual = 0;
        GetWindowThreadProcessId(hwnd, &mut actual);
        if actual != pid || SetForegroundWindow(hwnd) == 0 || GetForegroundWindow() != hwnd {
            return false;
        }
        let key = |vk, flags| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        };
        let inputs = [
            key(VK_CONTROL, 0),
            key(0x56, 0),
            key(0x56, KEYEVENTF_KEYUP),
            key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];
        SendInput(4, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) == 4
    }
}

pub fn drag(paths: &[std::path::PathBuf]) -> windows::core::Result<()> {
    use windows::Win32::{
        System::{
            Com::{CoTaskMemFree, IDataObject},
            Ole::DROPEFFECT_COPY,
        },
        UI::Shell::*,
    };
    use windows::core::HSTRING;
    let mut ids = Vec::new();
    // The shell takes references only for the duration of this synchronous operation.
    unsafe {
        let result = (|| {
            for p in paths {
                let mut id = std::ptr::null_mut();
                SHParseDisplayName(&HSTRING::from(p.as_os_str()), None, &mut id, 0, None)?;
                ids.push(id as *const _);
            }
            let items = SHCreateShellItemArrayFromIDLists(&ids)?;
            let data: IDataObject = items.BindToHandler(None, &BHID_DataObject)?;
            SHDoDragDrop(None, &data, None, DROPEFFECT_COPY)?;
            Ok(())
        })();
        for id in ids {
            CoTaskMemFree(Some(id.cast()));
        }
        result
    }
}
// Called only from the explicit Capture button after minimizing our own window.
pub fn screen(mode: i32) -> Option<image::DynamicImage> {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let (x, y, w, h) = match mode {
            1 => (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            ),
            2 => {
                let hwnd = GetForegroundWindow();
                let mut pid = 0;
                GetWindowThreadProcessId(hwnd, &mut pid);
                let mut rect = RECT::default();
                if hwnd.is_null()
                    || pid == std::process::id()
                    || IsIconic(hwnd) != 0
                    || GetWindowRect(hwnd, &mut rect) == 0
                {
                    return None;
                }
                let x = rect.left.max(GetSystemMetrics(SM_XVIRTUALSCREEN));
                let y = rect.top.max(GetSystemMetrics(SM_YVIRTUALSCREEN));
                (
                    x,
                    y,
                    rect.right.min(
                        GetSystemMetrics(SM_XVIRTUALSCREEN) + GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    ) - x,
                    rect.bottom.min(
                        GetSystemMetrics(SM_YVIRTUALSCREEN) + GetSystemMetrics(SM_CYVIRTUALSCREEN),
                    ) - y,
                )
            }
            _ => (
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            ),
        };
        if w < 1 || h < 1 || w as i64 * h as i64 > 32_000_000 {
            return None;
        }
        let dc = GetDC(std::ptr::null_mut());
        if dc.is_null() {
            return None;
        }
        let mem = CreateCompatibleDC(dc);
        let bmp = CreateCompatibleBitmap(dc, w, h);
        let mut pixels = vec![0u8; w as usize * h as usize * 4];
        let mut ok = false;
        if !mem.is_null() && !bmp.is_null() {
            let old = SelectObject(mem, bmp);
            let copied = BitBlt(mem, 0, 0, w, h, dc, x, y, SRCCOPY);
            SelectObject(mem, old);
            let mut info = BITMAPINFO::default();
            info.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            };
            ok = copied != 0
                && GetDIBits(
                    mem,
                    bmp,
                    0,
                    h as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                ) == h;
        }
        if !bmp.is_null() {
            DeleteObject(bmp);
        }
        if !mem.is_null() {
            DeleteDC(mem);
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        if !ok {
            return None;
        }
        for p in pixels.chunks_exact_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        Some(image::DynamicImage::ImageRgba8(image::RgbaImage::from_raw(
            w as u32, h as u32, pixels,
        )?))
    }
}

#[test]
fn protected_storage_roundtrip() {
    let input = b"Nuvra test fixture";
    let bytes = protect(input, true).unwrap();
    assert_ne!(bytes, input);
    assert_eq!(protect(&bytes, false).unwrap(), input);
}
