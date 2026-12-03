use std::ptr;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateFontW, CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, InvalidateRect,
    RoundRect, SelectObject, SetBkColor, SetBkMode, SetTextColor, UpdateWindow, CLEARTYPE_QUALITY,
    CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER, DT_SINGLELINE, DT_VCENTER,
    HBRUSH, HDC, HFONT, OUT_DEFAULT_PRECIS, PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetWindowLongPtrW, GetWindowRect, GetWindowTextLengthW,
    GetWindowTextW, LoadCursorW, MessageBoxW, RegisterClassExW, SendMessageW, SetWindowLongPtrW,
    SetWindowPos, SetWindowTextW, ShowWindow, TranslateMessage, BN_CLICKED, BS_OWNERDRAW, GWLP_USERDATA, IDC_ARROW,
    MB_ICONERROR, MB_OK, MSG, SWP_NOZORDER, SW_SHOW, WM_APP, WM_CLOSE, WM_COMMAND, WM_CTLCOLORDLG,
    WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DRAWITEM, WM_ERASEBKGND, WM_SETFONT, WNDCLASSEXW,
    WS_BORDER, WS_CAPTION, WS_CHILD, WS_EX_DLGMODALFRAME, WS_OVERLAPPED, WS_SYSMENU, WS_TABSTOP,
    WS_VISIBLE,
};

use crate::config::{PingMethod, TargetEntry, TargetKind};
use crate::ui::win_util::{
    apply_exe_icon, enable_dark_title_bar, get_dpi_scale, get_monitor_work_area, method_color, rgb,
    scale_px, to_wide, BG_BOX,
};

const ES_CENTER: u32 = 0x0001;
const ES_AUTOHSCROLL: u32 = 0x0080;
const SS_LEFT: u32 = 0x0000;
const SS_CENTER: u32 = 0x0001;
const SS_CENTERIMAGE: u32 = 0x0200;
const ODS_SELECTED: u32 = 0x0001;
const BN_DOUBLECLICKED_CODE: u32 = 5;

const ID_BTN_KIND: u16 = 401;
const ID_BTN_METHOD: u16 = 402;
const ID_BTN_CANCEL: u16 = 403;
const ID_BTN_APPLY: u16 = 404;
const ID_BTN_MOVE_UP: u16 = 405;
const ID_BTN_MOVE_DOWN: u16 = 406;

pub const WM_APP_REORDER_TARGET: u32 = WM_APP + 5;

pub struct TargetEditResult {
    pub entry: TargetEntry,
    pub new_index: usize,
}

struct TargetEditState {
    hwnd: HWND,
    parent: HWND,
    scale: f32,
    kind: TargetKind,
    method: Option<PingMethod>,
    index: usize,
    orig_index: usize,
    total: usize,
    result: Option<TargetEditResult>,
    closed: bool,
    font_bold: HFONT,
    brush_bg: HBRUSH,
    brush_edit: HBRUSH,
    brush_edit_disabled: HBRUSH,
    edit_alias: HWND,
    edit_interval: HWND,
    edit_host: HWND,
    edit_user: HWND,
    edit_pass: HWND,
    btn_method: HWND,
    lbl_order: HWND,
    btn_up: HWND,
    btn_down: HWND,
}

unsafe fn read_edit(hwnd: HWND) -> String {
    if hwnd.is_null() {
        return String::new();
    }
    let len = GetWindowTextLengthW(hwnd);
    if len <= 0 {
        return String::new();
    }
    let mut buf = vec![0u16; (len + 1) as usize];
    let copied = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
    String::from_utf16_lossy(&buf[..copied as usize])
}

impl TargetEditState {
    unsafe fn update_auth_enabled(&self) {
        let en = if self.kind == TargetKind::Direct { 0 } else { 1 };
        EnableWindow(self.edit_user, en);
        EnableWindow(self.edit_pass, en);
        InvalidateRect(self.edit_user, ptr::null(), 1);
        InvalidateRect(self.edit_pass, ptr::null(), 1);
    }

    unsafe fn draw_button(&self, dis: &DRAWITEMSTRUCT) {
        let id = dis.CtlID as u16;
        let pressed = (dis.itemState & ODS_SELECTED) != 0;

        let (text, bg, fg): (String, u32, u32) = match id {
            ID_BTN_KIND => {
                let lbl = match self.kind {
                    TargetKind::Direct => "IP (Direct)",
                    TargetKind::Socks5 => "S5 (SOCKS5)",
                    TargetKind::Http => "HT (HTTP)",
                };
                (lbl.to_string(), rgb(0x22, 0x22, 0x22), self.kind.color())
            }
            ID_BTN_METHOD => {
                let lbl = match (self.kind, self.method) {
                    (TargetKind::Http, _) => "TCP",
                    (_, None) => "AUTO",
                    (_, Some(m)) => m.as_upper(),
                };
                let col = match (self.kind, self.method) {
                    (TargetKind::Http, _) => method_color(PingMethod::Tcp),
                    (_, Some(m)) => method_color(m),
                    (_, None) => rgb(0x99, 0x99, 0x99),
                };
                (lbl.to_string(), rgb(0x22, 0x22, 0x22), col)
            }
            ID_BTN_CANCEL => (
                "CANCEL".to_string(),
                rgb(0x3a, 0x3a, 0x3a),
                rgb(0xcc, 0xcc, 0xcc),
            ),
            ID_BTN_APPLY => (
                "APPLY".to_string(),
                rgb(0x00, 0xaa, 0x44),
                rgb(0xff, 0xff, 0xff),
            ),
            ID_BTN_MOVE_UP => (
                "\u{25B2}".to_string(),
                rgb(0x22, 0x22, 0x22),
                if self.index > 0 { rgb(0x00, 0xcc, 0xff) } else { rgb(0x55, 0x55, 0x55) },
            ),
            ID_BTN_MOVE_DOWN => (
                "\u{25BC}".to_string(),
                rgb(0x22, 0x22, 0x22),
                if self.index + 1 < self.total { rgb(0x00, 0xcc, 0xff) } else { rgb(0x55, 0x55, 0x55) },
            ),
            _ => (String::new(), rgb(0x22, 0x22, 0x22), rgb(0xff, 0xff, 0xff)),
        };

        let fill_color = if pressed {
            rgb(
                ((bg & 0xFF) as u16 * 3 / 4) as u8,
                (((bg >> 8) & 0xFF) as u16 * 3 / 4) as u8,
                (((bg >> 16) & 0xFF) as u16 * 3 / 4) as u8,
            )
        } else {
            bg
        };

        let hdc = dis.hDC;
        FillRect(hdc, &dis.rcItem, self.brush_bg);

        let brush = CreateSolidBrush(fill_color);
        let pen = CreatePen(PS_SOLID as i32, 1, rgb(0x2e, 0x2e, 0x2e));
        let old_b = SelectObject(hdc, brush as _);
        let old_p = SelectObject(hdc, pen as _);
        let corner = scale_px(4, self.scale);
        RoundRect(
            hdc,
            dis.rcItem.left,
            dis.rcItem.top,
            dis.rcItem.right,
            dis.rcItem.bottom,
            corner,
            corner,
        );
        SelectObject(hdc, old_b);
        SelectObject(hdc, old_p);
        DeleteObject(brush as _);
        DeleteObject(pen as _);

        SetBkMode(hdc, TRANSPARENT as i32);
        SetTextColor(hdc, fg);
        SelectObject(hdc, self.font_bold as _);
        let wide = to_wide(&text);
        let mut r = dis.rcItem;
        DrawTextW(
            hdc,
            wide.as_ptr(),
            -1,
            &mut r,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE,
        );
    }

    unsafe fn try_apply(&mut self) {
        let host = read_edit(self.edit_host).trim().to_string();
        if host.is_empty() {
            let msg = to_wide("Address cannot be empty.");
            let cap = to_wide("Error");
            MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
            return;
        }

        let raw_interval = read_edit(self.edit_interval).trim().to_string();
        let interval_ms = if raw_interval.is_empty() {
            None
        } else {
            match raw_interval.parse::<u64>() {
                Ok(ms) => Some(ms.max(10)),
                Err(_) => {
                    let msg = to_wide("Interval must be a valid number (ms) or left empty.");
                    let cap = to_wide("Error");
                    MessageBoxW(self.hwnd, msg.as_ptr(), cap.as_ptr(), MB_OK | MB_ICONERROR);
                    return;
                }
            }
        };

        let alias: String = read_edit(self.edit_alias)
            .trim()
            .chars()
            .filter(|c| !matches!(c, '=' | ',' | '|' | ':' | '@' | '/'))
            .collect();
        let user = read_edit(self.edit_user).trim().to_string();
        let pass = read_edit(self.edit_pass).trim().to_string();

        let host_with_auth = if self.kind != TargetKind::Direct && !user.is_empty() {
            if !pass.is_empty() {
                format!("{user}:{pass}@{host}")
            } else {
                format!("{user}@{host}")
            }
        } else {
            host
        };

        let address = if !alias.is_empty() {
            format!("{alias}={host_with_auth}")
        } else {
            host_with_auth
        };

        let method = match self.kind {
            TargetKind::Http => Some(PingMethod::Tcp),
            TargetKind::Socks5 if self.method == Some(PingMethod::Icmp) => Some(PingMethod::Tcp),
            _ => self.method,
        };

        self.result = Some(TargetEditResult {
            entry: TargetEntry {
                address,
                kind: self.kind,
                method,
                interval_ms,
            },
            new_index: self.index,
        });
        self.close();
    }

    unsafe fn close(&mut self) {
        if self.result.is_none() && self.index != self.orig_index {
            SendMessageW(
                self.parent,
                WM_APP_REORDER_TARGET,
                self.index,
                self.orig_index as isize,
            );
            self.index = self.orig_index;
        }
        self.closed = true;
        EnableWindow(self.parent, 1);
        SetFocus(self.parent);
        DestroyWindow(self.hwnd);
    }
}

unsafe extern "system" fn target_edit_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let state_ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut TargetEditState;
    if state_ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let state = &mut *state_ptr;

    match msg {
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rc: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rc);
            FillRect(hdc, &rc, state.brush_bg);
            1
        }
        WM_CTLCOLORDLG | WM_CTLCOLORSTATIC => {
            let hdc = wparam as HDC;
            let ctrl = lparam as HWND;
            if ctrl == state.edit_user || ctrl == state.edit_pass {
                SetTextColor(hdc, rgb(0x66, 0x66, 0x66));
                SetBkColor(hdc, rgb(0x18, 0x18, 0x18));
                return state.brush_edit_disabled as LRESULT;
            }
            SetTextColor(hdc, rgb(0xbb, 0xbb, 0xbb));
            SetBkColor(hdc, BG_BOX);
            state.brush_bg as LRESULT
        }
        WM_CTLCOLOREDIT => {
            let hdc = wparam as HDC;
            SetTextColor(hdc, rgb(0xff, 0xff, 0xff));
            SetBkColor(hdc, rgb(0x22, 0x22, 0x22));
            state.brush_edit as LRESULT
        }
        WM_DRAWITEM => {
            let dis = &*(lparam as *const DRAWITEMSTRUCT);
            state.draw_button(dis);
            1
        }
        WM_COMMAND => {
            let id = (wparam & 0xFFFF) as u16;
            let code = ((wparam >> 16) & 0xFFFF) as u32;
            if code == BN_CLICKED || code == BN_DOUBLECLICKED_CODE {
                match id {
                    ID_BTN_KIND => {
                        state.kind = state.kind.next();
                        match state.kind {
                            TargetKind::Http => state.method = Some(PingMethod::Tcp),
                            TargetKind::Socks5 if state.method == Some(PingMethod::Icmp) => {
                                state.method = Some(PingMethod::Tcp);
                            }
                            TargetKind::Direct => state.method = None,
                            _ => {}
                        }
                        state.update_auth_enabled();
                        InvalidateRect(lparam as HWND, ptr::null(), 0);
                        InvalidateRect(state.btn_method, ptr::null(), 0);
                    }
                    ID_BTN_METHOD => {
                        if state.kind != TargetKind::Http {
                            let mut tmp = TargetEntry {
                                address: String::new(),
                                kind: state.kind,
                                method: state.method,
                                interval_ms: None,
                            };
                            tmp.cycle_method();
                            state.method = tmp.method;
                            InvalidateRect(lparam as HWND, ptr::null(), 0);
                        }
                    }
                    ID_BTN_CANCEL => state.close(),
                    ID_BTN_APPLY => state.try_apply(),
                    ID_BTN_MOVE_UP => {
                        if state.index > 0 {
                            let old_idx = state.index;
                            state.index -= 1;
                            SendMessageW(
                                state.parent,
                                WM_APP_REORDER_TARGET,
                                old_idx,
                                state.index as isize,
                            );
                            let txt = to_wide(&format!("{} / {}", state.index + 1, state.total));
                            SetWindowTextW(state.lbl_order, txt.as_ptr());
                            InvalidateRect(state.lbl_order, ptr::null(), 1);
                            InvalidateRect(state.btn_up, ptr::null(), 0);
                            InvalidateRect(state.btn_down, ptr::null(), 0);
                        }
                    }
                    ID_BTN_MOVE_DOWN => {
                        if state.index + 1 < state.total {
                            let old_idx = state.index;
                            state.index += 1;
                            SendMessageW(
                                state.parent,
                                WM_APP_REORDER_TARGET,
                                old_idx,
                                state.index as isize,
                            );
                            let txt = to_wide(&format!("{} / {}", state.index + 1, state.total));
                            SetWindowTextW(state.lbl_order, txt.as_ptr());
                            InvalidateRect(state.lbl_order, ptr::null(), 1);
                            InvalidateRect(state.btn_up, ptr::null(), 0);
                            InvalidateRect(state.btn_down, ptr::null(), 0);
                        }
                    }
                    _ => {}
                }
            }
            0
        }
        WM_CLOSE => {
            state.close();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn show_target_editor(parent: HWND, entry: &TargetEntry, index: usize, total: usize) -> Option<TargetEditResult> {
    let (alias_opt, raw_addr) = entry.split_alias_and_addr();
    let (auth_opt, host_port) = entry.split_proxy_auth();
    let init_alias = alias_opt.unwrap_or("");
    let init_host = if entry.kind == TargetKind::Direct {
        raw_addr
    } else {
        host_port
    };
    let init_user = auth_opt.map(|(u, _)| u).unwrap_or("");
    let init_pass = auth_opt.map(|(_, p)| p).unwrap_or("");
    let init_interval = entry
        .interval_ms
        .map(|v| v.to_string())
        .unwrap_or_default();

    unsafe {
        let hinst = GetModuleHandleW(ptr::null());
        let class_name = to_wide("NanoPingTargetEditWindow");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(target_edit_wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: ptr::null_mut(),
            hCursor: LoadCursorW(ptr::null_mut(), IDC_ARROW),
            hbrBackground: ptr::null_mut(),
            lpszMenuName: ptr::null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: ptr::null_mut(),
        };
        RegisterClassExW(&wc);

        let title = to_wide("Edit Target");
        let hwnd = CreateWindowExW(
            WS_EX_DLGMODALFRAME,
            class_name.as_ptr(),
            title.as_ptr(),
            WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU,
            0,
            0,
            340,
            260,
            parent,
            ptr::null_mut(),
            hinst,
            ptr::null(),
        );
        if hwnd.is_null() {
            return None;
        }

        enable_dark_title_bar(hwnd);
        apply_exe_icon(hwnd);

        let scale = get_dpi_scale(hwnd);
        let px = |v: i32| scale_px(v, scale);
        let segoe = to_wide("Segoe UI");
        let mk_font = |h: i32, weight: i32| -> HFONT {
            CreateFontW(
                -px(h),
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                DEFAULT_PITCH as u32,
                segoe.as_ptr(),
            )
        };
        let font_regular = mk_font(13, 400);
        let font_bold = mk_font(12, 700);
        let brush_bg = CreateSolidBrush(BG_BOX);
        let brush_edit = CreateSolidBrush(rgb(0x22, 0x22, 0x22));
        let brush_edit_disabled = CreateSolidBrush(rgb(0x18, 0x18, 0x18));

        let pad = px(14);
        let client_w = px(350);
        let content_w = client_w - pad * 2;
        let cls_static = to_wide("STATIC");
        let cls_edit = to_wide("EDIT");
        let cls_btn = to_wide("BUTTON");

        let mk = |class: &[u16], text: &str, style: u32, x: i32, y: i32, w: i32, h: i32, id: u16, font: HFONT| -> HWND {
            let wt = to_wide(text);
            let ch = CreateWindowExW(
                0,
                class.as_ptr(),
                wt.as_ptr(),
                WS_CHILD | WS_VISIBLE | style,
                x,
                y,
                w,
                h,
                hwnd,
                id as usize as _,
                hinst,
                ptr::null(),
            );
            SendMessageW(ch, WM_SETFONT, font as usize, 1);
            ch
        };

        let mut y = px(12);
        let lbl_h = px(17);
        let fld_h = px(23);

        let top_gap = px(10);
        let int_w = px(106);
        let alias_w = content_w - int_w - top_gap;
        mk(&cls_static, "Label / Alias (optional):", SS_LEFT | SS_CENTERIMAGE, pad, y, alias_w, lbl_h, 0, font_bold);
        mk(&cls_static, "Interval ms (opt):", SS_LEFT | SS_CENTERIMAGE, pad + alias_w + top_gap, y, int_w, lbl_h, 0, font_bold);
        y += lbl_h + px(2);
        let edit_alias = mk(&cls_edit, init_alias, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, pad, y, alias_w, fld_h, 0, font_regular);
        let edit_interval = mk(&cls_edit, &init_interval, WS_TABSTOP | WS_BORDER | ES_CENTER | ES_AUTOHSCROLL, pad + alias_w + top_gap, y, int_w, fld_h, 0, font_regular);
        y += fld_h + px(8);

        mk(&cls_static, "Host / IP (or host:port for proxy):", SS_LEFT | SS_CENTERIMAGE, pad, y, content_w, lbl_h, 0, font_bold);
        y += lbl_h + px(2);
        let edit_host = mk(&cls_edit, init_host, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, pad, y, content_w, fld_h, 0, font_regular);
        y += fld_h + px(10);

        let gap = px(10);
        let half_w = (content_w - gap) / 2;

        // Type & Method row
        mk(&cls_static, "Target Type:", SS_LEFT | SS_CENTERIMAGE, pad, y, half_w, lbl_h, 0, font_bold);
        mk(&cls_static, "Ping Method:", SS_LEFT | SS_CENTERIMAGE, pad + half_w + gap, y, half_w, lbl_h, 0, font_bold);
        y += lbl_h + px(2);
        mk(&cls_btn, "", WS_TABSTOP | BS_OWNERDRAW as u32, pad, y, half_w, fld_h, ID_BTN_KIND, font_bold);
        let btn_method = mk(&cls_btn, "", WS_TABSTOP | BS_OWNERDRAW as u32, pad + half_w + gap, y, half_w, fld_h, ID_BTN_METHOD, font_bold);
        y += fld_h + px(10);

        // Proxy Auth row
        mk(&cls_static, "Proxy User (optional):", SS_LEFT | SS_CENTERIMAGE, pad, y, half_w, lbl_h, 0, font_bold);
        mk(&cls_static, "Proxy Pass (optional):", SS_LEFT | SS_CENTERIMAGE, pad + half_w + gap, y, half_w, lbl_h, 0, font_bold);
        y += lbl_h + px(2);
        let edit_user = mk(&cls_edit, init_user, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, pad, y, half_w, fld_h, 0, font_regular);
        let edit_pass = mk(&cls_edit, init_pass, WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL, pad + half_w + gap, y, half_w, fld_h, 0, font_regular);
        y += fld_h + px(14);

        // Target Order row: Target Order:   [▲]  2 / 4  [▼]
        let ord_btn_w = px(28);
        let ord_lbl_w = px(54);
        let ord_gap = px(4);
        let ord_ctrl_w = ord_btn_w * 2 + ord_lbl_w + ord_gap * 2;
        let ord_x = pad + content_w - ord_ctrl_w;
        mk(&cls_static, "Target Order:", SS_LEFT | SS_CENTERIMAGE, pad, y, content_w - ord_ctrl_w - px(6), fld_h, 0, font_bold);
        let btn_up = mk(&cls_btn, "", WS_TABSTOP | BS_OWNERDRAW as u32, ord_x, y, ord_btn_w, fld_h, ID_BTN_MOVE_UP, font_bold);
        let lbl_order = mk(
            &cls_static,
            &format!("{} / {}", index + 1, total.max(1)),
            SS_CENTER | SS_CENTERIMAGE,
            ord_x + ord_btn_w + ord_gap,
            y,
            ord_lbl_w,
            fld_h,
            0,
            font_bold,
        );
        let btn_down = mk(
            &cls_btn,
            "",
            WS_TABSTOP | BS_OWNERDRAW as u32,
            ord_x + ord_btn_w + ord_gap + ord_lbl_w + ord_gap,
            y,
            ord_btn_w,
            fld_h,
            ID_BTN_MOVE_DOWN,
            font_bold,
        );
        y += fld_h + px(14);

        // Bottom buttons
        let b_h = px(26);
        mk(&cls_btn, "CANCEL", WS_TABSTOP | BS_OWNERDRAW as u32, pad, y, half_w, b_h, ID_BTN_CANCEL, font_bold);
        mk(&cls_btn, "APPLY", WS_TABSTOP | BS_OWNERDRAW as u32, pad + half_w + gap, y, half_w, b_h, ID_BTN_APPLY, font_bold);
        y += b_h + px(12);

        let mut r = RECT {
            left: 0,
            top: 0,
            right: client_w,
            bottom: y,
        };
        AdjustWindowRectEx(&mut r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU, 0, WS_EX_DLGMODALFRAME);
        let win_w = r.right - r.left;
        let win_h = r.bottom - r.top;

        let mut pr: RECT = std::mem::zeroed();
        GetWindowRect(parent, &mut pr);
        let mon = get_monitor_work_area(parent);
        let mut x = pr.left + ((pr.right - pr.left) - win_w) / 2;
        let mut top_y = pr.top + ((pr.bottom - pr.top) - win_h) / 2;
        if x < mon.left + 10 {
            x = mon.left + 10;
        } else if x + win_w > mon.right - 10 {
            x = mon.right - win_w - 10;
        }
        if top_y < mon.top + 10 {
            top_y = mon.top + 10;
        } else if top_y + win_h > mon.bottom - 10 {
            top_y = mon.bottom - win_h - 10;
        }
        SetWindowPos(hwnd, ptr::null_mut(), x, top_y, win_w, win_h, SWP_NOZORDER);

        let mut state = Box::new(TargetEditState {
            hwnd,
            parent,
            scale,
            kind: entry.kind,
            method: entry.method,
            index,
            orig_index: index,
            total: total.max(1),
            result: None,
            closed: false,
            font_bold,
            brush_bg,
            brush_edit,
            brush_edit_disabled,
            edit_alias,
            edit_interval,
            edit_host,
            edit_user,
            edit_pass,
            btn_method,
            lbl_order,
            btn_up,
            btn_down,
        });
        state.update_auth_enabled();

        let state_ptr = &mut *state as *mut TargetEditState;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        EnableWindow(parent, 0);
        ShowWindow(hwnd, SW_SHOW);
        UpdateWindow(hwnd);

        let mut msg: MSG = std::mem::zeroed();
        while !state.closed && GetMessageW(&mut msg, ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        DeleteObject(font_regular as _);
        DeleteObject(font_bold as _);
        DeleteObject(brush_bg as _);
        DeleteObject(brush_edit as _);
        DeleteObject(brush_edit_disabled as _);

        state.result
    }
}