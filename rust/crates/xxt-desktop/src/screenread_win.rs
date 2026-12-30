//! 屏幕读题 on Windows: the page in the window the user had in front (a browser) through UI
//! Automation. Edge, Chrome and Firefox expose the web page's accessibility tree, so options are
//! real radio buttons / check boxes that can be selected without moving the mouse. A window without
//! such a tree is read from its picture with Windows' own text recognition ([`words`]).
//!
//! Respects pages that refuse capture: a window with a display affinity (excluded from capture)
//! is reported as not readable and nothing is done to it.
//!
//! Keys and mouse clicks only go to that window: with another one in front or in the way, nothing
//! is typed or clicked.

use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use std::time::Duration;
use windows::core::BSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows_sys::Win32::Foundation::{CloseHandle, POINT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use xxt_core::screenread::{Action, Node, Screen, Snapshot};

type Hwnd = windows_sys::Win32::Foundation::HWND;

pub struct WinScreen {
    hwnd: isize,
    uia: IUIAutomation,
    elements: Vec<IUIAutomationElement>,
}

/// The window in front right now (before our own panel shows).
pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() as isize }
}

/// Which program a window belongs to, for gui.log: “msedge.exe Chrome_WidgetWin_1”.
pub fn describe(hwnd: isize) -> String {
    format!("{} {}", program(hwnd as Hwnd), class_name(hwnd as Hwnd))
}

fn class_name(h: Hwnd) -> String {
    let mut b = [0u16; 128];
    let n = unsafe { GetClassNameW(h, b.as_mut_ptr(), b.len() as i32) };
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}

/// The program a window belongs to, e.g. "msedge.exe".
pub fn program_of(hwnd: isize) -> String {
    program(hwnd as Hwnd).to_lowercase()
}

fn program(h: Hwnd) -> String {
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() {
            return String::new();
        }
        let mut b = [0u16; 512];
        let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        let path = String::from_utf16_lossy(&b[..if ok != 0 { n as usize } else { 0 }]);
        path.rsplit('\\').next().unwrap_or_default().to_string()
    }
}

fn sleep(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

fn key(vk: u16, up: bool) -> INPUT {
    let mut i: INPUT = unsafe { zeroed() };
    i.r#type = INPUT_KEYBOARD;
    i.Anonymous.ki.wVk = vk;
    i.Anonymous.ki.dwFlags = if up { KEYEVENTF_KEYUP } else { 0 };
    i
}

fn send(inputs: &[INPUT]) -> bool {
    unsafe { SendInput(inputs.len() as u32, inputs.as_ptr(), size_of::<INPUT>() as i32) == inputs.len() as u32 }
}

fn text_of(v: windows::core::Result<BSTR>) -> String {
    v.map(|b| b.to_string()).unwrap_or_default()
}

fn rect_of(r: windows::core::Result<windows::Win32::Foundation::RECT>) -> [f64; 4] {
    let r = r.unwrap_or_default();
    [r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64]
}

fn centre(r: [f64; 4]) -> Option<(f64, f64)> {
    (r[2] > 0.0 && r[3] > 0.0).then_some((r[0] + r[2] / 2.0, r[1] + r[3] / 2.0))
}

fn holds(outer: [f64; 4], inner: [f64; 4]) -> bool {
    inner[0] >= outer[0] - 2.0
        && inner[1] >= outer[1] - 2.0
        && inner[0] + inner[2] <= outer[0] + outer[2] + 2.0
        && inner[1] + inner[3] <= outer[1] + outer[3] + 2.0
}

impl WinScreen {
    /// Call on the thread that will use it (COM, multithreaded apartment).
    pub fn new(hwnd: isize) -> Result<Self, String> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let uia: IUIAutomation =
                CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(|e| format!("UI Automation 不可用：{e}"))?;
            Ok(WinScreen {
                hwnd,
                uia,
                elements: vec![],
            })
        }
    }

    fn sys_hwnd(&self) -> Hwnd {
        self.hwnd as _
    }

    fn rect(&self) -> [f64; 4] {
        unsafe {
            let mut r = zeroed();
            GetWindowRect(self.sys_hwnd(), &mut r);
            [r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64]
        }
    }

    fn excluded(&self) -> bool {
        unsafe {
            let mut affinity = 0u32;
            GetWindowDisplayAffinity(self.sys_hwnd(), &mut affinity) != 0 && affinity != 0
        }
    }

    /// A window that shows web pages: without a document its page is still being put together.
    fn is_browser(&self) -> bool {
        let class = class_name(self.sys_hwnd());
        class.starts_with("Chrome_WidgetWin") || class.starts_with("Mozilla")
    }

    /// The web page in the window (not the browser's tabs and address bar), when there is one. A
    /// browser's side bar is a page too: the largest counts.
    fn document(&self, window: &IUIAutomationElement) -> Option<IUIAutomationElement> {
        unsafe {
            let is_doc = self
                .uia
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))
                .ok()?;
            let size = |e: &IUIAutomationElement| {
                let r = rect_of(e.CurrentBoundingRectangle());
                r[2] * r[3]
            };
            let first = window.FindFirst(TreeScope_Descendants, &is_doc).ok()?;
            let whole = self.rect();
            if size(&first) >= whole[2] * whole[3] * 0.4 {
                return Some(first);
            }
            let all = window.FindAll(TreeScope_Descendants, &is_doc).ok()?;
            (0..all.Length().unwrap_or(0))
                .filter_map(|i| all.GetElement(i).ok())
                .max_by(|a, b| size(a).total_cmp(&size(b)))
                .or(Some(first))
        }
    }

    fn read(&mut self) -> Result<Snapshot, String> {
        unsafe {
            if IsWindow(self.sys_hwnd()) == 0 {
                return Err("题目所在的窗口已经关闭".into());
            }
            let window = self
                .uia
                .ElementFromHandle(HWND(self.hwnd as _))
                .map_err(|e| format!("读不到这个窗口：{e}"))?;
            let page = self.document(&window);
            let building = page.is_none() && self.is_browser();
            let root = page.unwrap_or(window);
            let cr = self.uia.CreateCacheRequest().map_err(|e| e.to_string())?;
            for p in [
                UIA_ControlTypePropertyId,
                UIA_NamePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_IsKeyboardFocusablePropertyId,
                UIA_IsTextEditPatternAvailablePropertyId,
                UIA_ToggleToggleStatePropertyId,
                UIA_SelectionItemIsSelectedPropertyId,
                UIA_ValueValuePropertyId,
                UIA_ValueIsReadOnlyPropertyId,
            ] {
                let _ = cr.AddProperty(p);
            }
            for p in [UIA_TogglePatternId, UIA_SelectionItemPatternId, UIA_ValuePatternId] {
                let _ = cr.AddPattern(p);
            }
            let all = self.uia.CreateTrueCondition().map_err(|e| e.to_string())?;
            let found = root
                .FindAllBuildCache(TreeScope_Descendants, &all, &cr)
                .map_err(|e| e.to_string())?;
            self.elements.clear();
            let mut nodes: Vec<Node> = Vec::new();
            // the field whose own text comes next in the list
            let mut field: Option<usize> = None;
            for i in 0..found.Length().unwrap_or(0) {
                let Ok(el) = found.GetElement(i) else { continue };
                let ct = el.CachedControlType().unwrap_or_default();
                let text = text_of(el.CachedName());
                let rect = rect_of(el.CachedBoundingRectangle());
                if let Some(f) = field {
                    if holds(nodes[f].rect, rect) {
                        if ct == UIA_TextControlTypeId {
                            let v = nodes[f].value.get_or_insert_default();
                            if !v.contains(text.trim()) {
                                v.push_str(&text);
                            }
                        }
                        continue;
                    }
                    field = None;
                }
                let value = || el.GetCachedPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId);
                // an editor: a part of the page that can be written into, which is no control
                let editable = || {
                    ct != UIA_DocumentControlTypeId
                        && ct != UIA_TextControlTypeId
                        && el.CachedIsKeyboardFocusable().is_ok_and(|b| b.as_bool())
                        && el
                            .GetCachedPropertyValue(UIA_IsTextEditPatternAvailablePropertyId)
                            .is_ok_and(|v| bool::try_from(&v).unwrap_or(false))
                };
                let mut node = Node {
                    id: self.elements.len().to_string(),
                    text,
                    rect,
                    enabled: el.CachedIsEnabled().map(|b| b.as_bool()).ok(),
                    ..Default::default()
                };
                node.role = if ct == UIA_RadioButtonControlTypeId {
                    node.checked = el
                        .GetCachedPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId)
                        .and_then(|p| p.CachedIsSelected())
                        .map(|b| b.as_bool())
                        .ok();
                    "radio"
                } else if ct == UIA_CheckBoxControlTypeId {
                    node.checked = el
                        .GetCachedPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
                        .and_then(|p| p.CachedToggleState())
                        .map(|s| s == ToggleState_On)
                        .ok();
                    "checkbox"
                } else if ct == UIA_EditControlTypeId || editable() {
                    let v = value();
                    if v.as_ref().is_ok_and(|p| p.CachedIsReadOnly().is_ok_and(|b| b.as_bool())) {
                        "other"
                    } else {
                        node.value = Some(v.map(|p| text_of(p.CachedValue())).unwrap_or_default());
                        field = Some(nodes.len());
                        "edit"
                    }
                } else if ct == UIA_ButtonControlTypeId {
                    "button"
                } else if ct == UIA_HyperlinkControlTypeId {
                    "link"
                } else if ct == UIA_TextControlTypeId {
                    "text"
                } else if ct == UIA_ImageControlTypeId {
                    "image"
                } else {
                    "other"
                }
                .to_string();
                self.elements.push(el);
                nodes.push(node);
            }
            Ok(Snapshot {
                nodes,
                area: self.rect(),
                secure: false,
                building,
            })
        }
    }

    fn element(&self, id: &str) -> Result<IUIAutomationElement, String> {
        id.parse::<usize>()
            .ok()
            .and_then(|i| self.elements.get(i))
            .cloned()
            .ok_or_else(|| "页面已经变了，请重新读取".to_string())
    }

    /// Bring the page's window to the front; keys go nowhere else.
    fn to_front(&self) -> Result<(), String> {
        unsafe {
            for _ in 0..5 {
                if GetForegroundWindow() == self.sys_hwnd() {
                    return Ok(());
                }
                SetForegroundWindow(self.sys_hwnd());
                sleep(40);
            }
        }
        Err("题目窗口不在最前面，没有点也没有输入".into())
    }

    /// A click like the user's, at a place in the page's window. The mouse goes back afterwards.
    fn click_point(&self, x: f64, y: f64) -> Result<(), String> {
        self.to_front()?;
        unsafe {
            let at = POINT {
                x: x.round() as i32,
                y: y.round() as i32,
            };
            let mut mouse = zeroed();
            GetCursorPos(&mut mouse);
            // our own panel may lie over the page: out of the way for the click
            let mut hidden = Vec::new();
            loop {
                let over = GetAncestor(WindowFromPoint(at), GA_ROOT);
                if over == self.sys_hwnd() {
                    break;
                }
                let mut pid = 0;
                GetWindowThreadProcessId(over, &mut pid);
                if pid != GetCurrentProcessId() || hidden.len() > 3 {
                    hidden.iter().for_each(|&w| {
                        ShowWindow(w, SW_SHOWNA);
                    });
                    return Err("题目被别的窗口挡住了".into());
                }
                ShowWindow(over, SW_HIDE);
                hidden.push(over);
            }
            let moved = SetCursorPos(at.x, at.y) != 0;
            let mut click: [INPUT; 2] = zeroed();
            for (i, flag) in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].into_iter().enumerate() {
                click[i].r#type = INPUT_MOUSE;
                click[i].Anonymous.mi.dwFlags = flag;
            }
            let sent = moved && send(&click);
            // the page has to take the click before the mouse is somewhere else
            sleep(60);
            SetCursorPos(mouse.x, mouse.y);
            hidden.iter().for_each(|&w| {
                ShowWindow(w, SW_SHOWNA);
            });
            if !sent {
                return Err("模拟点击被系统拦截".into());
            }
        }
        Ok(())
    }

    /// Type over everything in the field that has the cursor.
    fn type_text(&self, text: &str) -> Result<(), String> {
        self.to_front()?;
        let mut inputs = vec![
            key(VK_CONTROL, false),
            key(b'A' as u16, false),
            key(b'A' as u16, true),
            key(VK_CONTROL, true),
        ];
        inputs.extend([key(VK_DELETE, false), key(VK_DELETE, true)]);
        for u in text.replace('\r', "").encode_utf16() {
            if u == b'\n' as u16 {
                // a new line, where Enter alone could hand the page in
                inputs.extend([
                    key(VK_SHIFT, false),
                    key(VK_RETURN, false),
                    key(VK_RETURN, true),
                    key(VK_SHIFT, true),
                ]);
                continue;
            }
            for up in [false, true] {
                let mut i = key(0, up);
                i.Anonymous.ki.wScan = u;
                i.Anonymous.ki.dwFlags = KEYEVENTF_UNICODE | if up { KEYEVENTF_KEYUP } else { 0 };
                inputs.push(i);
            }
        }
        if !send(&inputs) {
            return Err("输入文字被系统拦截".into());
        }
        Ok(())
    }

    /// Scroll an element into view when it is outside, and say where it is.
    fn shown(el: &IUIAutomationElement) -> [f64; 4] {
        unsafe {
            if el.CurrentIsOffscreen().is_ok_and(|b| b.as_bool()) {
                if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationScrollItemPattern>(UIA_ScrollItemPatternId) {
                    let _ = p.ScrollIntoView();
                    sleep(80);
                }
            }
            rect_of(el.CurrentBoundingRectangle())
        }
    }

    /// The element's own action. False: it has none (the words inside a button that is only a block).
    fn press(&self, el: &IUIAutomationElement) -> bool {
        unsafe {
            if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
                if p.Select().is_ok() {
                    return true;
                }
            }
            if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                if p.Toggle().is_ok() {
                    return true;
                }
            }
            // a block around the words takes the click; not one as large as the page
            let whole = self.rect();
            let walker = self.uia.RawViewWalker().ok();
            let mut at = Some(el.clone());
            for _ in 0..5 {
                let Some(e) = at else { break };
                let r = rect_of(e.CurrentBoundingRectangle());
                if r[2] * r[3] > whole[2] * whole[3] * 0.4 {
                    break;
                }
                if let Ok(p) = e.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                    if p.Invoke().is_ok() {
                        return true;
                    }
                }
                at = walker.as_ref().and_then(|w| w.GetParentElement(&e).ok());
            }
        }
        false
    }

    /// The cursor is in this field (and the field is in the window in front).
    fn has_cursor(&self, el: &IUIAutomationElement) -> bool {
        (0..8).any(|_| {
            sleep(25);
            unsafe {
                el.CurrentHasKeyboardFocus().is_ok_and(|b| b.as_bool())
                    || self
                        .uia
                        .GetFocusedElement()
                        .and_then(|f| self.uia.CompareElements(&f, el))
                        .is_ok_and(|b| b.as_bool())
            }
        })
    }

    fn write(&self, el: &IUIAutomationElement, text: &str) -> Result<(), String> {
        unsafe {
            if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                if p.SetValue(&BSTR::from(text)).is_ok() {
                    return Ok(());
                }
            }
            // an editor takes keys only
            self.to_front()?;
            let _ = el.SetFocus();
        }
        if !self.has_cursor(el) {
            let (x, y) = centre(Self::shown(el)).ok_or("这个输入框不在屏幕上")?;
            self.click_point(x, y)?;
            if !self.has_cursor(el) {
                return Err("光标放不进这个输入框，没有输入".into());
            }
        }
        self.type_text(text)
    }

    /// The window a third as large, for the glass of the panel over it: RGB rows, its size, where the window is
    /// on the screen, and how bright it is (0 to 1). None for a window that forbids pictures.
    pub fn small_picture(&self) -> Option<(u32, u32, Vec<u8>, [f64; 4], f32)> {
        const STEP: i32 = 3;
        let p = self.grab(1)?;
        let (w, h) = (p.w / STEP, p.h / STEP);
        let mut rgb = Vec::with_capacity((w * h * 3) as usize);
        let mut light = 0.0f64;
        for y in 0..h {
            for x in 0..w {
                let c = p.at(x * STEP + 1, y * STEP + 1);
                light += 0.2126 * f64::from(c[0]) + 0.7152 * f64::from(c[1]) + 0.0722 * f64::from(c[2]);
                rgb.extend_from_slice(&c);
            }
        }
        let light = light / f64::from((w * h).max(1)) / 255.0;
        (w > 0 && h > 0).then(|| (w as u32, h as u32, rgb, self.rect(), light as f32))
    }

    /// The window's own picture (what lies over it is not in it), `zoom` times as large: BGRA rows.
    fn grab(&self, zoom: i32) -> Option<Picture> {
        let [_, _, w, h] = self.rect().map(|v| v as i32);
        if w <= 0 || h <= 0 || self.excluded() || unsafe { IsIconic(self.sys_hwnd()) } != 0 {
            return None;
        }
        let (zw, zh) = (w * zoom, h * zoom);
        let mut px = vec![0u8; zw as usize * zh as usize * 4];
        unsafe {
            const PW_RENDERFULLCONTENT: u32 = 2;
            let sdc = GetDC(null_mut());
            let (dc, bmp) = (CreateCompatibleDC(sdc), CreateCompatibleBitmap(sdc, w, h));
            let old = SelectObject(dc, bmp as _);
            PrintWindow(self.sys_hwnd(), dc, PW_RENDERFULLCONTENT);
            let (dc2, bmp2) = (CreateCompatibleDC(sdc), CreateCompatibleBitmap(sdc, zw, zh));
            let old2 = SelectObject(dc2, bmp2 as _);
            SetStretchBltMode(dc2, HALFTONE);
            StretchBlt(dc2, 0, 0, zw, zh, dc, 0, 0, w, h, SRCCOPY);
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = zw;
            info.bmiHeader.biHeight = -zh;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            GetDIBits(dc2, bmp2, 0, zh as u32, px.as_mut_ptr() as _, &mut info, DIB_RGB_COLORS);
            SelectObject(dc, old);
            SelectObject(dc2, old2);
            DeleteObject(bmp as _);
            DeleteObject(bmp2 as _);
            DeleteDC(dc);
            DeleteDC(dc2);
            ReleaseDC(null_mut(), sdc);
        }
        px.iter().any(|&b| b != 0).then_some(Picture { w: zw, h: zh, px })
    }
}

impl Screen for WinScreen {
    fn snapshot(&mut self) -> Result<Snapshot, String> {
        if self.excluded() {
            return Ok(Snapshot {
                secure: true,
                ..Default::default()
            });
        }
        self.read()
    }

    fn act(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::ClickAt { x, y } => self.click_point(*x, *y),
            Action::Click { node } => {
                let el = self.element(node)?;
                if self.press(&el) {
                    return Ok(());
                }
                let (x, y) = centre(Self::shown(&el)).ok_or("这个选项不在屏幕上")?;
                self.click_point(x, y)
            }
            Action::SetText { node, text } => self.write(&self.element(node)?, text),
            Action::TypeAt { x, y, text } => {
                self.click_point(*x, *y)?;
                sleep(120);
                self.type_text(text)
            }
        }
    }

    fn place(&mut self, node: &str) -> Option<[f64; 4]> {
        self.element(node)
            .ok()
            .map(|el| Self::shown(&el))
            .filter(|r| r[2] > 0.0 && r[3] > 0.0)
    }

    fn words(&mut self) -> Option<Snapshot> {
        // letters under some 20 pixels are not read well
        let dpi = unsafe { GetDpiForWindow(self.sys_hwnd()) }.max(96);
        let zoom = if dpi < 130 { 2 } else { 1 };
        let area = self.rect();
        let nodes = words::read(&self.grab(zoom)?, area, zoom as f64, (dpi as f64 / 96.0) * zoom as f64)?;
        Some(Snapshot {
            nodes,
            area,
            ..Default::default()
        })
    }

    fn screenshot(&mut self) -> Option<String> {
        let p = self.grab(1)?;
        // a large window's picture takes long to send and to look at, and shows no more
        let step = (p.w.max(p.h) as f64 / 1600.0).ceil().max(1.0) as i32;
        let (w, h) = (p.w / step, p.h / step);
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let [r, g, b] = p.mean(x * step, y * step, step, step);
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        crate::screenread::png_data_url(w as u32, h as u32, &rgba)
    }

    fn tint(&mut self, areas: &[[f64; 4]]) -> Option<Vec<Vec<u8>>> {
        let [left, top, w, h] = self.rect();
        let p = self.grab(1)?;
        areas
            .iter()
            .map(|a| {
                let (x0, y0) = ((a[0] - left).max(0.0) as i32, (a[1] - top).max(0.0) as i32);
                let (x1, y1) = ((a[0] + a[2] - left).min(w) as i32, (a[1] + a[3] - top).min(h) as i32);
                // outside the window: nothing to see
                if x1 - x0 < 8 || y1 - y0 < 8 {
                    return None;
                }
                let px: Vec<u8> = (y0..y1)
                    .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                    .flat_map(|(x, y)| {
                        let [r, g, b] = p.at(x, y);
                        [r, g, b, 255]
                    })
                    .collect();
                Some(crate::screenread::cells((x1 - x0) as usize, (y1 - y0) as usize, &px))
            })
            .collect()
    }
}

// The element array is only used from the thread that made it.
unsafe impl Send for WinScreen {}

/// BGRA rows.
struct Picture {
    w: i32,
    h: i32,
    px: Vec<u8>,
}

impl Picture {
    fn at(&self, x: i32, y: i32) -> [u8; 3] {
        let i = (y as usize * self.w as usize + x as usize) * 4;
        [self.px[i + 2], self.px[i + 1], self.px[i]]
    }
    /// The mean colour of a block inside the picture.
    fn mean(&self, x: i32, y: i32, w: i32, h: i32) -> [u8; 3] {
        let mut sum = [0u32; 3];
        for yy in y..(y + h).min(self.h) {
            for xx in x..(x + w).min(self.w) {
                for (s, c) in sum.iter_mut().zip(self.at(xx, yy)) {
                    *s += c as u32;
                }
            }
        }
        sum.map(|s| (s / (w * h).max(1) as u32) as u8)
    }
}

/// The words of a picture, with Windows' own recognition (Windows.Media.Ocr: on this computer, a
/// tenth of a second for a window), and the empty fields.
mod words {
    use super::Picture;
    use windows::core::HSTRING;
    use windows::Globalization::Language;
    use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    use xxt_core::screenread::Node;

    struct Line {
        text: String,
        rect: [i32; 4],
    }

    /// `zoom`: how much larger than the window the picture is; `unit`: its pixels for one of the
    /// page's. None: this Windows has no Chinese recognition.
    pub fn read(p: &Picture, area: [f64; 4], zoom: f64, unit: f64) -> Option<Vec<Node>> {
        let engine = ["zh-Hans-CN", "zh-CN", "zh-Hant-TW"].iter().find_map(|tag| {
            let l = Language::CreateLanguage(&HSTRING::from(*tag)).ok()?;
            OcrEngine::TryCreateFromLanguage(&l).ok()
        })?;
        let mut lines = lines(&engine, &p.px, p.w, p.h).ok()?;
        // it does not see white words on a coloured button: those once more as black on white
        let size = |l: &Line| l.text.chars().filter(|c| c.is_alphanumeric()).count();
        for l in self::lines(&engine, &inked(p, unit), p.w, p.h).unwrap_or_default() {
            // the first look may have taken one stroke of such a word for a letter
            let there: usize = lines.iter().filter(|k| touch(k.rect, l.rect)).map(size).sum();
            if size(&l) > 2 * there {
                lines.retain(|k| !touch(k.rect, l.rect));
                lines.push(l);
            }
        }
        lines.extend(short_ones(&engine, p, &lines, unit));
        let fields = fields(p, &lines, unit);
        let mut all: Vec<(Line, &str)> = lines.into_iter().map(|l| (l, "text")).collect();
        all.extend(fields.into_iter().map(|rect| {
            let text = String::new();
            (Line { text, rect }, "edit")
        }));
        // reading order: by lines, then from the left
        all.sort_by_key(|(l, _)| (l.rect[1] + l.rect[3] / 2, l.rect[0]));
        let mut rows: Vec<Vec<(Line, &str)>> = Vec::new();
        for (l, role) in all {
            let middle = l.rect[1] + l.rect[3] / 2;
            match rows.last_mut().filter(|r| {
                let f = r[0].0.rect;
                middle < f[1] + f[3] && r[0].0.rect[3] < 3 * l.rect[3]
            }) {
                Some(r) => r.push((l, role)),
                None => rows.push(vec![(l, role)]),
            }
        }
        let place = |r: [i32; 4]| {
            let [x, y, w, h] = r.map(|v| v as f64 / zoom);
            [area[0] + x, area[1] + y, w, h]
        };
        Some(
            rows.into_iter()
                .flat_map(|mut r| {
                    r.sort_by_key(|(l, _)| l.rect[0]);
                    r
                })
                .map(|(l, role)| Node {
                    role: role.into(),
                    rect: place(l.rect),
                    text: l.text,
                    ..Default::default()
                })
                .collect(),
        )
    }

    fn touch(a: [i32; 4], b: [i32; 4]) -> bool {
        a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
    }

    fn lines(engine: &OcrEngine, px: &[u8], w: i32, h: i32) -> windows::core::Result<Vec<Line>> {
        let buf = DataWriter::new()?;
        buf.WriteBytes(px)?;
        let bmp = SoftwareBitmap::CreateCopyFromBuffer(&buf.DetachBuffer()?, BitmapPixelFormat::Bgra8, w, h)?;
        let found = engine.RecognizeAsync(&bmp)?.join()?;
        let mut out = Vec::new();
        for l in found.Lines()? {
            let mut line = Line {
                text: String::new(),
                rect: [i32::MAX, i32::MAX, 0, 0],
            };
            let (mut right, mut bottom) = (0, 0);
            for word in l.Words()? {
                let (t, r) = (word.Text()?.to_string_lossy(), word.BoundingRect()?);
                // Chinese comes character by character, numbers in pieces; words have a space between
                let latin = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric());
                let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
                let (end, start) = (line.text.chars().last(), t.chars().next());
                let apart = r.X as i32 - right > r.Height as i32 / 4 && !(digit(end) && digit(start));
                if apart && latin(end) && latin(start) {
                    line.text.push(' ');
                }
                line.text.push_str(&t);
                line.rect = [line.rect[0].min(r.X as i32), line.rect[1].min(r.Y as i32), 0, 0];
                (right, bottom) = (right.max((r.X + r.Width) as i32), bottom.max((r.Y + r.Height) as i32));
            }
            (line.rect[2], line.rect[3]) = (right - line.rect[0], bottom - line.rect[1]);
            // the one word of an exam it takes for another
            line.text = line.text.replace("壇空", "填空");
            if !line.text.is_empty() {
                out.push(line);
            }
        }
        Ok(out)
    }

    /// Only what is white between colours (the words of a button), as black on white.
    fn inked(p: &Picture, unit: f64) -> Vec<u8> {
        let mut out = vec![255u8; p.px.len()];
        let widest = (27.0 * unit) as usize;
        for (row, out) in p.px.chunks_exact(p.w as usize * 4).zip(out.chunks_exact_mut(p.w as usize * 4)) {
            // light pixels since the last coloured one
            let mut from = None;
            for (x, c) in row.as_chunks::<4>().0.iter().enumerate() {
                let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
                if hi - lo > 40 {
                    if let Some(f) = from.filter(|f| x - f <= widest) {
                        out[f * 4..x * 4].fill(0);
                    }
                    from = Some(x + 1);
                } else if lo <= 200 {
                    from = None;
                }
            }
        }
        out.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        out
    }

    /// Lines of one or two characters (“B 错”) are left out by the recognition when they stand alone.
    /// What has ink but no words is cut out, set twice side by side, and looked at once more.
    fn short_ones(engine: &OcrEngine, p: &Picture, lines: &[Line], unit: f64) -> Vec<Line> {
        const PAD: i32 = 30;
        let px = |v: f64| (v * unit) as i32;
        let pieces: Vec<[i32; 4]> = unread(p, lines, unit).into_iter().take(12).collect();
        let Some(widest) = pieces.iter().map(|r| r[2]).max() else {
            return vec![];
        };
        let (w, h) = (
            2 * (widest + px(20.0)) + 2 * PAD,
            pieces.iter().map(|r| r[3] + PAD).sum::<i32>() + PAD,
        );
        let mut sheet = vec![255u8; (w * h * 4) as usize];
        let mut y0 = PAD;
        let mut tops = Vec::new();
        for r in &pieces {
            for twice in 0..2 {
                let x0 = PAD + twice * (r[2] + px(20.0));
                for y in 0..r[3] {
                    let from = (((r[1] + y) * p.w + r[0]) * 4) as usize;
                    let to = (((y0 + y) * w + x0) * 4) as usize;
                    let n = (r[2] * 4) as usize;
                    sheet[to..to + n].copy_from_slice(&p.px[from..from + n]);
                }
            }
            tops.push(y0);
            y0 += r[3] + PAD;
        }
        let mut out = Vec::new();
        for l in self::lines(engine, &sheet, w, h).unwrap_or_default() {
            let Some(i) = tops.iter().rposition(|t| *t <= l.rect[1] + l.rect[3] / 2) else {
                continue;
            };
            let r = pieces[i];
            let x = l.rect[0] - PAD;
            // only the first of the two; one line may hold both
            if x >= r[2] {
                continue;
            }
            let both = l.rect[2] > r[2];
            let chars: Vec<char> = l.text.chars().filter(|c| !c.is_whitespace()).collect();
            let half: String = chars[..if both { chars.len().div_ceil(2) } else { chars.len() }].iter().collect();
            out.push(Line {
                text: half,
                rect: [r[0] + x, r[1] + l.rect[1] - tops[i], l.rect[2].min(r[2] - x), l.rect[3]],
            });
        }
        out
    }

    /// Pieces the height of a line that have ink and no words, in line with words that were read.
    fn unread(p: &Picture, lines: &[Line], unit: f64) -> Vec<[i32; 4]> {
        const CELL: i32 = 6;
        let px = |v: f64| (v * unit) as i32;
        let light = |c: [u8; 3]| (c[0] as i32 * 77 + c[1] as i32 * 150 + c[2] as i32 * 29) >> 8;
        let (cols, rows) = (p.w / CELL, p.h / CELL);
        let mut ink: Vec<bool> = Vec::with_capacity((cols * rows) as usize);
        for r in 0..rows {
            for c in 0..cols {
                let (mut lo, mut hi) = (255, 0);
                for y in r * CELL..(r + 1) * CELL {
                    for x in c * CELL..(c + 1) * CELL {
                        let l = light(p.at(x, y));
                        (lo, hi) = (lo.min(l), hi.max(l));
                    }
                }
                ink.push(hi - lo > 40);
            }
        }
        // groups of cells that touch, a character's width apart in a line
        let reach = (px(25.0) / CELL).max(2);
        let mut out: Vec<[i32; 4]> = Vec::new();
        let mut seen = vec![false; ink.len()];
        for start in 0..ink.len() {
            if !ink[start] || seen[start] {
                continue;
            }
            let (mut x0, mut y0, mut x1, mut y1) = (cols, rows, 0, 0);
            let mut todo = vec![start as i32];
            seen[start] = true;
            while let Some(i) = todo.pop() {
                let (c, r) = (i % cols, i / cols);
                (x0, y0, x1, y1) = (x0.min(c), y0.min(r), x1.max(c), y1.max(r));
                for (dc, dr) in (-reach..=reach)
                    .map(|d| (d, 0))
                    .chain([(0, -1), (0, 1), (1, 1), (-1, 1), (1, -1), (-1, -1)])
                {
                    let (cc, rr) = (c + dc, r + dr);
                    let j = (rr * cols + cc) as usize;
                    if (0..cols).contains(&cc) && (0..rows).contains(&rr) && ink[j] && !seen[j] {
                        seen[j] = true;
                        todo.push(j as i32);
                    }
                }
            }
            let r = [x0 * CELL, y0 * CELL, (x1 - x0 + 1) * CELL, (y1 - y0 + 1) * CELL];
            let line = (px(8.0)..=px(38.0)).contains(&r[3]) && (px(6.0)..=px(180.0)).contains(&r[2]);
            let in_line = lines.iter().any(|l| (l.rect[0] - r[0]).abs() <= px(28.0));
            if line && in_line && !lines.iter().any(|l| touch(l.rect, r)) {
                out.push(r);
            }
        }
        out
    }

    /// The empty fields: frames of thin lines with one colour inside and no words. Only what has all
    /// four sides counts; a click next to a field would do nothing or something else.
    fn fields(p: &Picture, lines: &[Line], unit: f64) -> Vec<[i32; 4]> {
        let px = |v: f64| (v * unit) as i32;
        let (min_w, min_h, max_h) = (px(60.0), px(18.0), px(400.0).min(p.h / 2));
        let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 6);
        // the runs of each row that differ from the row below them
        let mut edges: Vec<(i32, i32, i32)> = Vec::new();
        for y in 1..p.h - 1 {
            let mut from = None;
            for x in 0..=p.w {
                let edge = x < p.w && !near(p.at(x, y), p.at(x, y + 1));
                match (edge, from) {
                    (true, None) => from = Some(x),
                    (false, Some(f)) => {
                        if x - f >= min_w {
                            edges.push((y, f, x));
                        }
                        from = None;
                    }
                    _ => {}
                }
            }
        }
        let mut out: Vec<[i32; 4]> = Vec::new();
        for &(top, x0, x1) in &edges {
            // inside starts below the upper line, and is one colour down to the lower line
            let inside = p.at((x0 + x1) / 2, top + 1);
            let Some(&(bottom, _, _)) = edges
                .iter()
                .find(|e| e.0 >= top + min_h && e.0 <= top + max_h && (e.1 - x0).abs() <= 12 && (e.2 - x1).abs() <= 12)
            else {
                continue;
            };
            let (y0, y1) = (top + 1, bottom);
            let empty = (y0..=y1)
                .step_by(2)
                .all(|y| (x0 + 14..x1 - 14).step_by(3).all(|x| near(p.at(x, y), inside)));
            let side = |x: i32, dir: i32| {
                (0..16).any(|d| {
                    let x = x + d * dir;
                    x >= 0
                        && x < p.w
                        && (y0 + (y1 - y0) / 4..y1 - (y1 - y0) / 4)
                            .step_by(3)
                            .all(|y| !near(p.at(x, y), inside))
                })
            };
            let r = [x0, y0, x1 - x0, y1 - y0 + 1];
            let known = out.iter().any(|o| touch(*o, r)) || lines.iter().any(|l| touch(l.rect, r));
            if empty && !known && side(x0 + 8, -1) && side(x1 - 8, 1) {
                out.push(r);
            }
        }
        out
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        fn page(w: i32, h: i32) -> Picture {
            Picture {
                w,
                h,
                px: vec![255; (w * h * 4) as usize],
            }
        }
        fn fill(p: &mut Picture, r: [i32; 4], c: [u8; 3]) {
            for y in r[1]..r[1] + r[3] {
                for x in r[0]..r[0] + r[2] {
                    let i = ((y * p.w + x) * 4) as usize;
                    p.px[i..i + 4].copy_from_slice(&[c[2], c[1], c[0], 255]);
                }
            }
        }

        #[test]
        fn empty_frames_are_fields_and_others_are_not() {
            let mut p = page(900, 700);
            let frame = |p: &mut Picture, r: [i32; 4], line: [u8; 3], inside: [u8; 3]| {
                fill(p, r, line);
                fill(p, [r[0] + 1, r[1] + 1, r[2] - 2, r[3] - 2], inside);
            };
            frame(&mut p, [100, 100, 500, 40], [221; 3], [255; 3]);
            frame(&mut p, [100, 200, 500, 120], [204; 3], [250; 3]);
            // a button is filled; a frame with words in it holds something already
            fill(&mut p, [100, 400, 200, 40], [58, 139, 255]);
            frame(&mut p, [100, 500, 500, 40], [221; 3], [255; 3]);
            // a line across the page has no sides
            fill(&mut p, [0, 600, 900, 1], [221; 3]);
            let words = [
                Line {
                    text: "下一题".into(),
                    rect: [160, 410, 60, 20],
                },
                Line {
                    text: "北京".into(),
                    rect: [110, 510, 40, 20],
                },
            ];
            let got = fields(&p, &words, 1.0);
            assert_eq!(got.len(), 2, "{got:?}");
            assert!(
                got[0][1] >= 100 && got[0][1] < 105 && got[1][1] >= 200 && got[1][3] > 100,
                "{got:?}"
            );
        }

        #[test]
        fn ink_without_words_is_found() {
            let mut p = page(900, 300);
            // “A 对” was read, “B 错” below it was not; a long rule is no line of words
            for x in [40, 80] {
                fill(&mut p, [x, 100, 18, 18], [30; 3]);
                fill(&mut p, [x, 180, 18, 18], [30; 3]);
            }
            fill(&mut p, [0, 250, 900, 2], [30; 3]);
            let words = [Line {
                text: "A对".into(),
                rect: [40, 100, 58, 18],
            }];
            let got = unread(&p, &words, 1.0);
            assert_eq!(got.len(), 1, "{got:?}");
            assert!(got[0][1] > 170 && got[0][1] <= 180 && got[0][2] >= 56, "{got:?}");
        }

        #[test]
        fn white_words_on_a_colour_become_black_on_white() {
            let mut p = page(60, 3);
            fill(&mut p, [10, 0, 30, 3], [58, 139, 255]);
            fill(&mut p, [20, 0, 4, 3], [255; 3]);
            fill(&mut p, [50, 0, 4, 3], [20; 3]);
            let row: Vec<u8> = inked(&p, 1.0).iter().step_by(4).copied().take(60).collect();
            let black: Vec<usize> = (0..60).filter(|&x| row[x] == 0).collect();
            assert_eq!(black, vec![20, 21, 22, 23], "the page's own white and dark words are left out");
        }
    }
}
