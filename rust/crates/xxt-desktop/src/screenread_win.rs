//! 屏幕读题 on Windows: the page in the window the user had in front (a browser) through UI
//! Automation. Edge, Chrome and Firefox expose the web page's accessibility tree, so options are
//! real radio buttons / check boxes that can be selected without moving the mouse.
//!
//! Respects pages that refuse capture: a window with a display affinity (excluded from capture)
//! is reported as not readable and nothing is done to it.

use std::mem::zeroed;
use windows::core::BSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowDisplayAffinity, GetWindowRect, IsWindow, SetCursorPos, SetForegroundWindow,
};
use xxt_core::screenread::{Action, Node, Screen, Snapshot};

pub struct WinScreen {
    hwnd: isize,
    uia: IUIAutomation,
    elements: Vec<IUIAutomationElement>,
}

/// The window in front right now (before our own panel shows).
pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() as isize }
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

    fn sys_hwnd(&self) -> windows_sys::Win32::Foundation::HWND {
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

    fn read(&mut self) -> Result<Snapshot, String> {
        unsafe {
            if IsWindow(self.sys_hwnd()) == 0 {
                return Err("题目所在的窗口已经关闭".into());
            }
            let window = self
                .uia
                .ElementFromHandle(HWND(self.hwnd as _))
                .map_err(|e| format!("读不到这个窗口：{e}"))?;
            // Only the web page, not the browser's tabs and address bar.
            let doc_cond = self
                .uia
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_DocumentControlTypeId.0))
                .map_err(|e| e.to_string())?;
            let root = window.FindFirst(TreeScope_Descendants, &doc_cond).unwrap_or(window);
            let cr = self.uia.CreateCacheRequest().map_err(|e| e.to_string())?;
            for p in [
                UIA_ControlTypePropertyId,
                UIA_NamePropertyId,
                UIA_BoundingRectanglePropertyId,
                UIA_IsEnabledPropertyId,
                UIA_ToggleToggleStatePropertyId,
                UIA_SelectionItemIsSelectedPropertyId,
                UIA_ValueValuePropertyId,
                UIA_IsOffscreenPropertyId,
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
            let len = found.Length().unwrap_or(0);
            self.elements.clear();
            let mut nodes = Vec::new();
            for i in 0..len {
                let Ok(el) = found.GetElement(i) else { continue };
                let ct = el.CachedControlType().unwrap_or_default();
                let name = el.CachedName().map(|b: BSTR| b.to_string()).unwrap_or_default();
                let r = el.CachedBoundingRectangle().unwrap_or_default();
                let rect = [r.left as f64, r.top as f64, (r.right - r.left) as f64, (r.bottom - r.top) as f64];
                let enabled = el.CachedIsEnabled().map(|b| b.as_bool()).ok();
                let mut node = Node {
                    id: String::new(),
                    role: String::new(),
                    text: name,
                    rect,
                    checked: None,
                    value: None,
                    enabled,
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
                } else if ct == UIA_EditControlTypeId {
                    node.value = el
                        .GetCachedPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                        .and_then(|p| p.CachedValue())
                        .map(|b| b.to_string())
                        .ok();
                    "edit"
                } else if ct == UIA_ButtonControlTypeId {
                    "button"
                } else if ct == UIA_HyperlinkControlTypeId {
                    "link"
                } else if ct == UIA_TextControlTypeId {
                    "text"
                } else if ct == UIA_ImageControlTypeId {
                    "image"
                } else if ct == UIA_DocumentControlTypeId && el.GetCachedPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId).is_ok()
                {
                    // A rich text box (an editor in an iframe) shows up as a nested document.
                    "edit"
                } else {
                    "other"
                }
                .to_string();
                node.id = self.elements.len().to_string();
                self.elements.push(el);
                nodes.push(node);
            }
            Ok(Snapshot {
                nodes,
                area: self.rect(),
                secure: false,
            })
        }
    }

    fn element(&self, id: &str) -> Result<&IUIAutomationElement, String> {
        id.parse::<usize>()
            .ok()
            .and_then(|i| self.elements.get(i))
            .ok_or_else(|| "页面已经变了，请重新读取".to_string())
    }

    fn click_point(&self, x: f64, y: f64) -> Result<(), String> {
        unsafe {
            SetForegroundWindow(self.sys_hwnd());
            std::thread::sleep(std::time::Duration::from_millis(120));
            if SetCursorPos(x.round() as i32, y.round() as i32) == 0 {
                return Err("移动鼠标失败".into());
            }
            let mut inputs: [INPUT; 2] = zeroed();
            for (i, flag) in [MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP].into_iter().enumerate() {
                inputs[i].r#type = INPUT_MOUSE;
                inputs[i].Anonymous.mi.dwFlags = flag;
            }
            if SendInput(2, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) != 2 {
                return Err("模拟点击被系统拦截".into());
            }
        }
        Ok(())
    }

    fn type_text(&self, text: &str) -> Result<(), String> {
        unsafe {
            let mut inputs: Vec<INPUT> = Vec::new();
            for u in text.encode_utf16() {
                for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                    let mut i: INPUT = zeroed();
                    i.r#type = INPUT_KEYBOARD;
                    i.Anonymous.ki.wScan = u;
                    i.Anonymous.ki.dwFlags = flags;
                    inputs.push(i);
                }
            }
            let n = inputs.len() as u32;
            if SendInput(n, inputs.as_ptr(), std::mem::size_of::<INPUT>() as i32) != n {
                return Err("输入文字被系统拦截".into());
            }
        }
        Ok(())
    }

    fn center(el: &IUIAutomationElement) -> Option<(f64, f64)> {
        let r = unsafe { el.CachedBoundingRectangle().ok()? };
        (r.right > r.left).then(|| ((r.left + r.right) as f64 / 2.0, (r.top + r.bottom) as f64 / 2.0))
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
        let mut s = self.read()?;
        // Chromium builds the page's tree the first time someone asks: give it a moment.
        if s.nodes.len() < 5 {
            std::thread::sleep(std::time::Duration::from_millis(800));
            s = self.read()?;
        }
        Ok(s)
    }

    fn act(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::ClickAt { x, y } => self.click_point(*x, *y),
            Action::Click { node } => {
                let el = self.element(node)?.clone();
                unsafe {
                    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
                        if p.Select().is_ok() {
                            return Ok(());
                        }
                    }
                    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
                        if p.Toggle().is_ok() {
                            return Ok(());
                        }
                    }
                    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
                        if p.Invoke().is_ok() {
                            return Ok(());
                        }
                    }
                    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(UIA_LegacyIAccessiblePatternId) {
                        if p.DoDefaultAction().is_ok() {
                            return Ok(());
                        }
                    }
                }
                let (x, y) = Self::center(&el).ok_or("这个选项不在屏幕上")?;
                self.click_point(x, y)
            }
            Action::SetText { node, text } => {
                let el = self.element(node)?.clone();
                unsafe {
                    if let Ok(p) = el.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId) {
                        if p.SetValue(&BSTR::from(text.as_str())).is_ok() {
                            return Ok(());
                        }
                    }
                    let _ = el.SetFocus();
                }
                if let Some((x, y)) = Self::center(&el) {
                    self.click_point(x, y)?;
                    std::thread::sleep(std::time::Duration::from_millis(150));
                }
                self.type_text(text)
            }
        }
    }

    fn screenshot(&mut self) -> Option<String> {
        let [x, y, w, h] = self.rect().map(|v| v as i32);
        if w <= 0 || h <= 0 || self.excluded() {
            return None;
        }
        let mut px = vec![0u8; (w * h * 4) as usize];
        unsafe {
            let sdc = GetDC(std::ptr::null_mut());
            let dc = CreateCompatibleDC(sdc);
            let bmp = CreateCompatibleBitmap(sdc, w, h);
            let old = SelectObject(dc, bmp as _);
            BitBlt(dc, 0, 0, w, h, sdc, x, y, SRCCOPY);
            let mut info: BITMAPINFO = zeroed();
            info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = w;
            info.bmiHeader.biHeight = -h;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            GetDIBits(dc, bmp, 0, h as u32, px.as_mut_ptr() as _, &mut info, DIB_RGB_COLORS);
            SelectObject(dc, old);
            DeleteObject(bmp as _);
            DeleteDC(dc);
            ReleaseDC(std::ptr::null_mut(), sdc);
        }
        for p in px.chunks_mut(4) {
            p.swap(0, 2);
            p[3] = 255;
        }
        crate::screenread::png_data_url(w as u32, h as u32, &px)
    }
}

// The element array is only used from the thread that made it.
unsafe impl Send for WinScreen {}
