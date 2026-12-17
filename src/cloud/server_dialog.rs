use super::{profiles::Profile, Outcome, Settings};
use crate::{dialog::*, editor::rect, wide};
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};

const BUTTONS: [(i32, &str, i32, i32); 2] =
    [(IDOK, "Save", 348, 92), (IDCANCEL, "Cancel", 252, 88)];
const LABELS: [&str; 3] = ["Name (optional)", "Server address", "Upload key"];
const BAD:&str="Enter an HTTPS address and a valid upload key. Local servers can use HTTP on localhost or 127.0.0.1.";

fn parse(initial: Option<&Profile>, name: &str, url: &str, key: &str) -> Outcome<Profile> {
    let url = url.trim().trim_end_matches('/');
    let key = key.trim();
    if url.chars().chain(key.chars()).any(char::is_control) {
        return Err(BAD);
    }
    let mut settings = Settings::parse(&format!("server={url}\ntoken={key}")).map_err(|_| BAD)?;
    if let Some(previous) = initial {
        if previous.settings.origin != settings.origin && previous.settings.token == settings.token
        {
            return Err("The address changed. Enter an upload key from the new server.");
        }
        settings.expiry.clone_from(&previous.settings.expiry);
    }
    Profile::new(name, settings)
}
unsafe fn is_password(hwnd: HWND) -> bool {
    GetWindowLongPtrW(GetDlgItem(hwnd, 10), GWL_STYLE) & ES_READONLY as isize != 0
}
unsafe fn layout(hwnd: HWND) {
    let dpi = GetDpiForWindow(hwnd) as i32;
    let px = |n: i32| (n * dpi + 48) / 96;
    let font = crate::graphics::geist(px(15), false, DEFAULT_QUALITY);
    let old = SetWindowLongPtrW(hwnd, GWLP_USERDATA, font as isize);
    for i in 0..3 {
        let field = GetDlgItem(hwnd, 10 + i);
        SendMessageW(field, WM_SETFONT, font as usize, 1);
        MoveWindow(field, px(36), px(56 + i * 78), px(392), px(22), 1);
    }
    if old != 0 {
        DeleteObject(old as HGDIOBJ);
    }
    for (id, _, left, width) in BUTTONS {
        MoveWindow(
            GetDlgItem(hwnd, id),
            px(left),
            px(300),
            px(width),
            px(40),
            1,
        );
    }
    InvalidateRect(hwnd, null(), 0);
}
unsafe extern "system" fn window(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PRINTCLIENT {
                w as HDC
            } else {
                BeginPaint(hwnd, &mut ps)
            };
            let mut bounds = RECT::default();
            GetClientRect(hwnd, &mut bounds);
            let dpi = GetDpiForWindow(hwnd) as i32;
            let px = |n: i32| (n * dpi + 48) / 96;
            draw(dc, bounds, |g| {
                let labels = if is_password(hwnd) {
                    ["Upload to", "Link password", "Confirm password"]
                } else {
                    LABELS
                };
                for (i, label) in labels.iter().enumerate() {
                    let y = 20 + i as i32 * 78;
                    g.ui_text(
                        rect(px(24), px(y), px(416), px(22)),
                        label,
                        px(13),
                        INK,
                        true,
                        0,
                    );
                    let field = rect(px(24), px(y + 27), px(416), px(40));
                    g.round(field, px(8), WELL);
                    let focus = GetFocus() == GetDlgItem(hwnd, 10 + i as i32);
                    g.stroke_round(
                        field,
                        px(8),
                        if focus { SECONDARY } else { BORDER_ACTIVE },
                        1.,
                    );
                }
                g.ui_text(
                    rect(px(24), px(248), px(416), px(28)),
                    if is_password(hwnd) {
                        "Use 8 to 200 characters. Share the password separately."
                    } else {
                        "Only use an upload key from a server you trust."
                    },
                    px(13),
                    SECONDARY,
                    false,
                    0,
                );
                g.fill(rect(0, px(284), bounds.right, px(1)), DIVIDER);
            });
            if msg == WM_PAINT {
                EndPaint(hwnd, &ps);
            }
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => {
            SetTextColor(w as HDC, crate::prefs::ui_color(INK).swap_bytes() >> 8);
            SetBkColor(w as HDC, crate::prefs::ui_color(WELL).swap_bytes() >> 8);
            SetDCBrushColor(w as HDC, crate::prefs::ui_color(WELL).swap_bytes() >> 8);
            return GetStockObject(DC_BRUSH) as isize;
        }
        WM_DRAWITEM if (1..=2).contains(&w) && l != 0 => {
            button(
                hwnd,
                w,
                l,
                if is_password(hwnd) && w == 1 {
                    "Upload"
                } else {
                    BUTTONS[w - 1].1
                },
            );
            return 1;
        }
        WM_COMMAND => match w as u16 as i32 {
            IDCANCEL => {
                DestroyWindow(hwnd);
            }
            IDOK => {
                PostMessageW(hwnd, WM_APP, 0, 0);
            }
            _ => {
                InvalidateRect(hwnd, null(), 0);
            }
        },
        WM_DPICHANGED => {
            let r = &*(l as *const RECT);
            SetWindowPos(
                hwnd,
                null_mut(),
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
            layout(hwnd);
        }
        WM_NCDESTROY => {
            let font = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            if font != 0 {
                DeleteObject(font as HGDIOBJ);
            }
            return DefWindowProcW(hwnd, msg, w, l);
        }
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}
unsafe fn create_editor(owner: HWND, initial: Option<&Profile>, editing: bool) -> Option<HWND> {
    let title = if editing {
        "Edit server"
    } else {
        "Add and select server"
    };
    let values = initial.map_or(["", "", ""], |p| {
        [p.name.as_str(), &p.settings.origin, &p.settings.token]
    });
    form(owner, title, values, false)
}
unsafe fn form(owner: HWND, title: &str, values: [&str; 3], password: bool) -> Option<HWND> {
    let hwnd = create(
        owner,
        "Skrinsut.Server",
        title,
        Some(window),
        (464, 356),
        &BUTTONS,
    )?;
    for (i, value) in values.iter().enumerate() {
        let field = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(value).as_ptr(),
            WS_TABSTOP
                | WS_CHILD
                | WS_VISIBLE
                | ES_AUTOHSCROLL as u32
                | if password && i == 0 {
                    ES_READONLY as u32
                } else if password || i == 2 {
                    ES_PASSWORD as u32
                } else {
                    0
                },
            0,
            0,
            0,
            0,
            hwnd,
            (10 + i) as HMENU,
            GetModuleHandleW(null()),
            null(),
        );
        if field.is_null() {
            DestroyWindow(hwnd);
            return None;
        }
    }
    layout(hwnd);
    Some(hwnd)
}
pub fn edit(owner: HWND, initial: Option<&Profile>, editing: bool) -> Outcome<Option<Profile>> {
    unsafe {
        let hwnd =
            create_editor(owner, initial, editing).ok_or("Could not open server settings.")?;
        prompt(hwnd, 10, |fields| {
            parse(initial, &fields[0], &fields[1], &fields[2])
        })
    }
}
pub fn password(owner: HWND, origin: &str) -> Outcome<Option<String>> {
    unsafe {
        let hwnd = form(owner, "Protect this screenshot", [origin, "", ""], true)
            .ok_or("Cannot open password prompt.")?;
        prompt(hwnd, 11, |[_, key, confirm]| {
            if !(8..=200).contains(&key.encode_utf16().count()) || key.contains(['\r', '\n']) {
                return Err("Use 8 to 200 characters.");
            }
            if key != confirm {
                return Err("Passwords do not match.");
            }
            Ok(key)
        })
    }
}
unsafe fn prompt<T>(
    hwnd: HWND,
    first: i32,
    validate: impl Fn([String; 3]) -> Outcome<T>,
) -> Outcome<Option<T>> {
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    SetFocus(GetDlgItem(hwnd, first));
    let field = |id| {
        let control = GetDlgItem(hwnd, id);
        let mut buf = vec![0; GetWindowTextLengthW(control) as usize + 1];
        let n = GetWindowTextW(control, buf.as_mut_ptr(), buf.len() as i32);
        String::from_utf16_lossy(&buf[..n as usize])
    };
    let mut msg = MSG::default();
    while IsWindow(hwnd) != 0 {
        match GetMessageW(&mut msg, null_mut(), 0, 0) {
            0 => {
                PostQuitMessage(msg.wParam as i32);
                break;
            }
            -1 => break,
            _ => {}
        }
        if msg.message == WM_KEYDOWN && GetParent(msg.hwnd) == hwnd {
            match msg.wParam as u16 {
                VK_ESCAPE => break,
                VK_RETURN => {
                    if GetDlgCtrlID(msg.hwnd) == IDCANCEL {
                        break;
                    }
                    PostMessageW(hwnd, WM_APP, 0, 0);
                    continue;
                }
                VK_A if crate::session::down(VK_CONTROL) && GetDlgCtrlID(msg.hwnd) >= 10 => {
                    SendMessageW(msg.hwnd, windows_sys::Win32::UI::Controls::EM_SETSEL, 0, -1);
                    continue;
                }
                _ => (),
            }
        }
        if msg.hwnd == hwnd && msg.message == WM_APP {
            match validate([field(10), field(11), field(12)]) {
                Ok(p) => {
                    DestroyWindow(hwnd);
                    return Ok(Some(p));
                }
                Err(e) => crate::error(hwnd, e),
            }
        } else if IsDialogMessageW(hwnd, &msg) == 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    if IsWindow(hwnd) != 0 {
        DestroyWindow(hwnd);
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn protect_credentials() {
        let key = "a".repeat(43);
        let p = parse(None, "Home", "https://shots.example.com/", &key).unwrap();
        assert_eq!(p.settings.origin, "https://shots.example.com");
        assert!(parse(Some(&p), "Home", "https://b.example", &key).is_err());
        assert!(parse(
            None,
            "Home",
            "https://a.example",
            &format!("{key}\nexpiry=week")
        )
        .is_err());
        let _gdip = crate::tests::GdiPlus::start();
        unsafe {
            use crate::graphics::Surface;
            let hwnd = create_editor(null_mut(), Some(&p), true).unwrap();
            SetWindowPos(
                hwnd,
                null_mut(),
                -32000,
                -32000,
                0,
                0,
                SWP_SHOWWINDOW | SWP_NOACTIVATE | SWP_NOSIZE | SWP_NOZORDER,
            );
            let mut r = RECT::default();
            GetClientRect(hwnd, &mut r);
            let image = Surface::new(r.right, r.bottom).unwrap();
            SendMessageW(hwnd, WM_PRINTCLIENT, image.dc as usize, PRF_CLIENT as isize);
            for id in [10, 11, 12, IDOK, IDCANCEL] {
                let child = GetDlgItem(hwnd, id);
                assert!(!child.is_null());
                let mut pos = RECT::default();
                GetWindowRect(child, &mut pos);
                let mut p = POINT {
                    x: pos.left,
                    y: pos.top,
                };
                ScreenToClient(hwnd, &mut p);
                let (w, h) = (pos.right - pos.left, pos.bottom - pos.top);
                let button = Surface::new(w, h).unwrap();
                SendMessageW(
                    child,
                    WM_PRINTCLIENT,
                    button.dc as usize,
                    PRF_CLIENT as isize,
                );
                BitBlt(image.dc, p.x, p.y, w, h, button.dc, 0, 0, SRCCOPY);
            }
            assert!(image.png(&wide("target/server-test.png")));

            assert_ne!(
                GetWindowLongW(GetDlgItem(hwnd, 12), GWL_STYLE) & ES_PASSWORD,
                0
            );
            SendMessageW(GetDlgItem(hwnd, IDOK), BM_CLICK, 0, 0);
            assert_ne!(
                PeekMessageW(&mut MSG::default(), hwnd, WM_APP, WM_APP, PM_REMOVE),
                0
            );
            SendMessageW(GetDlgItem(hwnd, IDCANCEL), BM_CLICK, 0, 0);
            assert_eq!(IsWindow(hwnd), 0);
        }
    }
}
