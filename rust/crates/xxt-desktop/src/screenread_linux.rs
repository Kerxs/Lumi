//! 屏幕读题 on Linux: the page through AT-SPI (the accessibility bus over D-Bus), the hotkey,
//! the screenshot and the fallback click through X11 (XWayland; native Wayland has none of
//! these, there only the tray entry and AT-SPI work).
//!
//! Browsers expose a page as a tree of accessibles; static text is not a child of its own but
//! part of the parent's Text interface, with U+FFFC where each child sits. The walk below
//! splits that text so the core sees text and controls in page order, as on Windows.

use parking_lot::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use xxt_core::screenread::{Action, Node, Screen, Snapshot};
use zbus::blocking::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

const ACCESSIBLE: &str = "org.a11y.atspi.Accessible";
const MAX_NODES: usize = 6000;
// AT-SPI StateType bits
const STATE_ACTIVE: u32 = 1;
const STATE_CHECKED: u32 = 4;
const STATE_FOCUSED: u32 = 12;
const STATE_SENSITIVE: u32 = 24;
const STATE_SHOWING: u32 = 25;

/// The page read last time: 重新读取 from the panel (then the panel is the active window).
static LAST: Mutex<Option<(String, OwnedObjectPath)>> = Mutex::new(None);

type Obj = (String, OwnedObjectPath);

pub struct AtspiScreen {
    bus: Connection,
    doc: Obj,
    elements: Vec<Obj>,
    area: [f64; 4],
}

fn not_on() -> String {
    "读不到页面：请在系统设置的辅助功能（无障碍）里打开辅助技术，重新打开浏览器后再试".into()
}

impl AtspiScreen {
    pub fn new() -> Result<Self, String> {
        let session = Connection::session().map_err(|_| not_on())?;
        let addr: String = session
            .call_method(Some("org.a11y.Bus"), "/org/a11y/bus", Some("org.a11y.Bus"), "GetAddress", &())
            .and_then(|m| m.body().deserialize::<String>())
            .map_err(|_| not_on())?;
        let bus = zbus::blocking::connection::Builder::address(addr.as_str())
            .and_then(|b| b.build())
            .map_err(|_| not_on())?;
        let mut s = AtspiScreen {
            bus,
            doc: (String::new(), OwnedObjectPath::default()),
            elements: Vec::new(),
            area: [0.0; 4],
        };
        s.doc = s.find_document()?;
        *LAST.lock() = Some(s.doc.clone());
        Ok(s)
    }

    fn call<B, R>(&self, o: &Obj, iface: &str, method: &str, body: &B) -> zbus::Result<R>
    where
        B: serde::Serialize + zbus::zvariant::DynamicType,
        R: for<'d> serde::Deserialize<'d> + zbus::zvariant::Type,
    {
        self.bus
            .call_method(Some(o.0.as_str()), o.1.as_str(), Some(iface), method, body)?
            .body()
            .deserialize::<R>()
    }

    fn prop(&self, o: &Obj, iface: &str, name: &str) -> Option<OwnedValue> {
        self.call::<_, OwnedValue>(o, "org.freedesktop.DBus.Properties", "Get", &(iface, name))
            .ok()
    }

    fn children(&self, o: &Obj) -> Vec<Obj> {
        self.call::<_, Vec<(String, OwnedObjectPath)>>(o, ACCESSIBLE, "GetChildren", &())
            .unwrap_or_default()
    }

    fn role(&self, o: &Obj) -> String {
        self.call::<_, String>(o, ACCESSIBLE, "GetRoleName", &()).unwrap_or_default()
    }

    fn states(&self, o: &Obj) -> u64 {
        let v = self.call::<_, Vec<u32>>(o, ACCESSIBLE, "GetState", &()).unwrap_or_default();
        v.first().copied().unwrap_or(0) as u64 | (v.get(1).copied().unwrap_or(0) as u64) << 32
    }

    fn name(&self, o: &Obj) -> String {
        self.prop(o, ACCESSIBLE, "Name")
            .and_then(|v| String::try_from(v).ok())
            .unwrap_or_default()
    }

    fn text(&self, o: &Obj) -> Option<String> {
        self.call::<_, String>(o, "org.a11y.atspi.Text", "GetText", &(0i32, -1i32)).ok()
    }

    fn extents(&self, o: &Obj) -> [f64; 4] {
        // coord type 0: screen
        self.call::<_, (i32, i32, i32, i32)>(o, "org.a11y.atspi.Component", "GetExtents", &(0u32,))
            .map(|(x, y, w, h)| [x as f64, y as f64, w as f64, h as f64])
            .unwrap_or_default()
    }

    fn pid_of(&self, bus_name: &str) -> Option<u32> {
        self.bus
            .call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "GetConnectionUnixProcessID",
                &(bus_name,),
            )
            .ok()?
            .body()
            .deserialize::<u32>()
            .ok()
    }

    /// The web page in the active window; the page read last time when that window is ours.
    fn find_document(&self) -> Result<Obj, String> {
        let root: Obj = (
            "org.a11y.atspi.Registry".into(),
            OwnedObjectPath::try_from("/org/a11y/atspi/accessible/root").map_err(|e| e.to_string())?,
        );
        let apps = self.children(&root);
        if apps.is_empty() {
            return Err(not_on());
        }
        let me = std::process::id();
        let mut active = None;
        let mut others = Vec::new();
        'apps: for app in &apps {
            let ours = self.pid_of(&app.0) == Some(me);
            for win in self.children(app) {
                if self.states(&win) & (1 << STATE_ACTIVE) != 0 {
                    active = Some((ours, win));
                    break 'apps;
                }
                if !ours {
                    others.push(win);
                }
            }
        }
        match active {
            // 重新读取 from the panel: the page read last time
            Some((true, _)) => LAST.lock().clone().ok_or_else(|| "先切到题目页面，再读题".to_string()),
            Some((false, win)) => self
                .document_in(win)
                .ok_or_else(|| "当前窗口里没有网页。请在浏览器里打开题目页面再读题".to_string()),
            // no window manager marks a window active (rare): the one page that is open
            None => others
                .into_iter()
                .find_map(|w| self.document_in(w))
                .ok_or_else(|| "先切到题目页面，再读题".to_string()),
        }
    }

    /// The outer page in a window (breadth first: not an ad frame inside it).
    fn document_in(&self, win: Obj) -> Option<Obj> {
        let mut queue = std::collections::VecDeque::from([win]);
        let mut seen = 0;
        while let Some(o) = queue.pop_front() {
            seen += 1;
            if seen > 3000 {
                break;
            }
            let role = self.role(&o);
            if role == "document web" || role == "document frame" {
                return Some(o);
            }
            queue.extend(self.children(&o));
        }
        None
    }

    fn walk(&mut self, o: &Obj, nodes: &mut Vec<Node>, depth: usize) {
        if depth > 80 || nodes.len() >= MAX_NODES {
            return;
        }
        let role_name = self.role(o);
        let states = self.states(o);
        // hidden parts of the page (other pages of a paged exam, closed dialogs)
        if depth > 0 && states & (1 << STATE_SHOWING) == 0 {
            return;
        }
        let role = match role_name.as_str() {
            "radio button" | "radio menu item" => "radio",
            "check box" | "check menu item" => "checkbox",
            "entry" | "spin button" => "edit",
            "push button" | "toggle button" => "button",
            "link" => "link",
            "image" => "image",
            _ => "",
        };
        if !role.is_empty() {
            let mut node = Node {
                id: self.elements.len().to_string(),
                role: role.into(),
                text: self.name(o),
                rect: self.extents(o),
                checked: None,
                value: None,
                enabled: Some(states & (1 << STATE_SENSITIVE) != 0),
            };
            match role {
                "radio" | "checkbox" => node.checked = Some(states & (1 << STATE_CHECKED) != 0),
                "edit" => node.value = self.text(o),
                _ => {}
            }
            if node.text.is_empty() && role != "edit" {
                node.text = self.text(o).unwrap_or_default().replace('\u{FFFC}', " ").trim().to_string();
            }
            self.elements.push(o.clone());
            nodes.push(node);
            // a button's or a radio's label is in its name; its children repeat it
            if role != "link" {
                return;
            }
        }
        let children = self.children(o);
        let text = if role.is_empty() { self.text(o) } else { None };
        match text {
            Some(t) if !t.is_empty() => {
                let rect = self.extents(o);
                let mut kids = children.iter();
                for (i, piece) in t.split('\u{FFFC}').enumerate() {
                    if i > 0 {
                        if let Some(k) = kids.next() {
                            self.walk(k, nodes, depth + 1);
                        }
                    }
                    let piece = piece.trim();
                    if !piece.is_empty() && nodes.len() < MAX_NODES {
                        nodes.push(Node {
                            id: String::new(),
                            role: "text".into(),
                            text: piece.into(),
                            rect,
                            ..Default::default()
                        });
                    }
                }
                for k in kids {
                    self.walk(k, nodes, depth + 1);
                }
            }
            _ => {
                if role.is_empty() && children.is_empty() {
                    let name = self.name(o);
                    if !name.trim().is_empty() {
                        nodes.push(Node {
                            id: String::new(),
                            role: "text".into(),
                            text: name.trim().into(),
                            rect: self.extents(o),
                            ..Default::default()
                        });
                    }
                }
                for k in &children {
                    self.walk(k, nodes, depth + 1);
                }
            }
        }
    }

    fn element(&self, id: &str) -> Result<Obj, String> {
        id.parse::<usize>()
            .ok()
            .and_then(|i| self.elements.get(i).cloned())
            .ok_or_else(|| "页面已经变了，请重新读取".to_string())
    }

    fn click_element(&self, o: &Obj) -> Result<(), String> {
        if self
            .call::<_, bool>(o, "org.a11y.atspi.Action", "DoAction", &(0i32,))
            .unwrap_or(false)
        {
            return Ok(());
        }
        let [x, y, w, h] = self.extents(o);
        if w <= 0.0 || h <= 0.0 {
            return Err("这个选项点不到".into());
        }
        x11::click(x + w / 2.0, y + h / 2.0)
    }

    fn focused(&self, o: &Obj) -> bool {
        for _ in 0..10 {
            std::thread::sleep(std::time::Duration::from_millis(50));
            if self.states(o) & (1 << STATE_FOCUSED) != 0 && !x11::own_window_has_keyboard() {
                return true;
            }
        }
        false
    }

    /// Chrome and the browsers made from it have no EditableText interface: put the cursor in the
    /// field and type. Nothing is typed unless the field itself has the keyboard.
    fn type_into(&self, o: &Obj, text: &str) -> Result<(), String> {
        let _ = self.call::<_, bool>(o, "org.a11y.atspi.Component", "GrabFocus", &());
        if !self.focused(o) {
            // the browser's window is not in front (重新读取 from the panel)
            let [x, y, w, h] = self.extents(o);
            if w > 0.0 && h > 0.0 {
                x11::click(x + w / 2.0, y + h / 2.0)?;
            }
            if !self.focused(o) {
                return Err("这个输入框写不进去".into());
            }
        }
        x11::replace_text(text)
    }
}

impl Screen for AtspiScreen {
    fn snapshot(&mut self) -> Result<Snapshot, String> {
        self.elements.clear();
        let mut nodes = Vec::new();
        let doc = self.doc.clone();
        self.area = self.extents(&doc);
        self.walk(&doc, &mut nodes, 0);
        if nodes.len() < 5 {
            // the page may still be building its tree right after the browser saw an AT
            std::thread::sleep(std::time::Duration::from_millis(800));
            nodes.clear();
            self.elements.clear();
            self.walk(&doc, &mut nodes, 0);
        }
        Ok(Snapshot {
            nodes,
            area: self.area,
            secure: false,
        })
    }

    fn act(&mut self, action: &Action) -> Result<(), String> {
        match action {
            Action::Click { node } => {
                let o = self.element(node)?;
                self.click_element(&o)
            }
            Action::SetText { node, text } => {
                let o = self.element(node)?;
                let ok = self
                    .call::<_, bool>(&o, "org.a11y.atspi.EditableText", "SetTextContents", &(text.as_str(),))
                    .unwrap_or(false);
                if ok {
                    Ok(())
                } else {
                    self.type_into(&o, text)
                }
            }
            Action::ClickAt { x, y } => x11::click(*x, *y),
        }
    }

    fn screenshot(&mut self) -> Option<String> {
        let [x, y, w, h] = self.area;
        x11::grab(x as i16, y as i16, w as u16, h as u16).and_then(|(w, h, rgba)| crate::screenread::png_data_url(w, h, &rgba))
    }
}

// ------------------------------------------------------------------ X11 (XWayland too)

mod x11 {
    use std::time::Duration;
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, ImageFormat};
    use x11rb::protocol::xtest::ConnectionExt as _;
    use x11rb::rust_connection::RustConnection;

    pub fn click(x: f64, y: f64) -> Result<(), String> {
        let err = |_| "这台电脑上不能模拟点击（需要 X11 / XWayland）".to_string();
        let (c, screen) = x11rb::connect(None).map_err(err)?;
        let root = c.setup().roots[screen].root;
        // xtest: 6 motion, 4 press, 5 release
        c.xtest_fake_input(6, 0, 0, root, x.round() as i16, y.round() as i16, 0)
            .map_err(|_| "模拟点击失败".to_string())?;
        c.xtest_fake_input(4, 1, 0, root, 0, 0, 0).map_err(|_| "模拟点击失败".to_string())?;
        c.xtest_fake_input(5, 1, 0, root, 0, 0, 0).map_err(|_| "模拟点击失败".to_string())?;
        c.flush().map_err(|_| "模拟点击失败".to_string())?;
        Ok(())
    }

    /// Is the keyboard in one of Lumi's own windows (the panel), or can that not be told?
    pub fn own_window_has_keyboard() -> bool {
        let ask = || -> Option<bool> {
            let (c, _) = x11rb::connect(None).ok()?;
            let pid = c.intern_atom(false, b"_NET_WM_PID").ok()?.reply().ok()?.atom;
            let mut w = c.get_input_focus().ok()?.reply().ok()?.focus;
            // the focus may sit in a child of the window that names its process
            while w > 1 {
                let p = c.get_property(false, w, pid, AtomEnum::CARDINAL, 0, 1).ok()?.reply().ok()?;
                if let Some(id) = p.value32().and_then(|mut v| v.next()) {
                    return Some(id == std::process::id());
                }
                w = c.query_tree(w).ok()?.reply().ok()?.parent;
            }
            Some(false)
        };
        ask().unwrap_or(true)
    }

    /// The X keysym of a character.
    pub fn keysym(ch: char) -> u32 {
        match ch as u32 {
            cp @ (0x20..=0x7e | 0xa0..=0xff) => cp,
            cp => 0x0100_0000 | cp,
        }
    }

    /// Select everything in the field with the keyboard and type `text` over it. Characters the
    /// keyboard lacks (Chinese) get keys that are unused now, for as long as the typing takes.
    pub fn replace_text(text: &str) -> Result<(), String> {
        const CONTROL: u32 = 0xffe3;
        const BACKSPACE: u32 = 0xff08;
        let run = || -> Result<bool, Box<dyn std::error::Error>> {
            let (c, screen) = x11rb::connect(None)?;
            let root = c.setup().roots[screen].root;
            let (min, max) = (c.setup().min_keycode, c.setup().max_keycode);
            let map = c.get_keyboard_mapping(min, max - min + 1)?.reply()?;
            let per = map.keysyms_per_keycode as usize;
            if per == 0 {
                return Ok(false);
            }
            let keys: Vec<&[u32]> = map.keysyms.chunks(per).collect();
            let code_of = |sym: u32| keys.iter().position(|k| k.first() == Some(&sym)).map(|i| min + i as u8);
            let (Some(control), Some(a), Some(back)) = (code_of(CONTROL), code_of(u32::from(b'a')), code_of(BACKSPACE)) else {
                return Ok(false);
            };
            let free: Vec<u8> = (0..keys.len())
                .filter(|&i| keys[i].iter().all(|&s| s == 0))
                .map(|i| min + i as u8)
                .collect();
            let tap = |code: u8| -> Result<(), Box<dyn std::error::Error>> {
                key(&c, root, code, true)?;
                key(&c, root, code, false)
            };
            key(&c, root, control, true)?;
            let selected = tap(a);
            key(&c, root, control, false)?;
            selected?;
            tap(back)?;
            if text.is_empty() {
                return Ok(true);
            }
            if free.is_empty() {
                return Ok(false);
            }
            let chars: Vec<char> = text.chars().filter(|ch| !ch.is_control()).collect();
            for part in chars.chunks(free.len()) {
                let mut used: Vec<char> = Vec::new();
                for &ch in part {
                    if !used.contains(&ch) {
                        used.push(ch);
                    }
                }
                for (&ch, &code) in used.iter().zip(&free) {
                    c.change_keyboard_mapping(1, code, per as u8, &vec![keysym(ch); per])?;
                }
                c.get_input_focus()?.reply()?;
                // the browser reads the changed keyboard when it hears of it
                std::thread::sleep(Duration::from_millis(200));
                let typed = part.iter().try_for_each(|ch| match used.iter().position(|u| u == ch) {
                    Some(i) => tap(free[i]),
                    None => Ok(()),
                });
                std::thread::sleep(Duration::from_millis(200));
                for &code in &free[..used.len()] {
                    c.change_keyboard_mapping(1, code, per as u8, &vec![0; per])?;
                }
                c.get_input_focus()?.reply()?;
                typed?;
            }
            Ok(true)
        };
        match run() {
            Ok(true) => Ok(()),
            _ => Err("这个输入框写不进去".into()),
        }
    }

    fn key(c: &RustConnection, root: u32, code: u8, down: bool) -> Result<(), Box<dyn std::error::Error>> {
        // xtest: 2 key press, 3 key release
        c.xtest_fake_input(if down { 2 } else { 3 }, code, 0, root, 0, 0, 0)?;
        c.flush()?;
        std::thread::sleep(Duration::from_millis(12));
        Ok(())
    }

    /// RGBA pixels of a screen area (24 / 32-bit visuals).
    pub fn grab(x: i16, y: i16, w: u16, h: u16) -> Option<(u32, u32, Vec<u8>)> {
        if w == 0 || h == 0 {
            return None;
        }
        let (c, screen) = x11rb::connect(None).ok()?;
        let root = c.setup().roots[screen].root;
        let img = c.get_image(ImageFormat::Z_PIXMAP, root, x, y, w, h, !0).ok()?.reply().ok()?;
        if img.depth < 24 || img.data.len() < w as usize * h as usize * 4 {
            return None;
        }
        let mut rgba = Vec::with_capacity(img.data.len());
        for px in img.data.as_chunks::<4>().0 {
            rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
        Some((w as u32, h as u32, rgba))
    }
}

// ------------------------------------------------------------------ hotkey

static GENERATION: AtomicU64 = AtomicU64::new(0);

/// The hotkey grabbed now, and the connection that holds the grab.
struct Held {
    keys: (u32, u32),
    c: std::sync::Arc<x11rb::rust_connection::RustConnection>,
    root: u32,
}

static HELD: parking_lot::Mutex<Option<Held>> = parking_lot::Mutex::new(None);

/// Grab the hotkey on the X11 root window. `keys` is (modifiers, key) from `parse_hotkey`:
/// Alt 1, Ctrl 2, Shift 4, Win 8; the key is an ASCII letter / digit or 0x70.. for F1..F12.
pub fn set_hotkey(keys: Option<(u32, u32)>) -> Result<(), String> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, GrabMode, ModMask};
    use x11rb::protocol::Event;

    let mut held = HELD.lock();
    // saving the settings registers again: the same key stays as it is
    if held.as_ref().is_some_and(|h| Some(h.keys) == keys) {
        return Ok(());
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    // The old grab goes now, not when its thread next looks (up to 60 ms later): grabbing the same
    // key again before that fails as if another program had it (CI, two registrations at start-up).
    if let Some(old) = held.take() {
        let _ = old.c.ungrab_key(x11rb::protocol::xproto::Grab::ANY, old.root, ModMask::ANY);
        let _ = old.c.get_input_focus().map(|r| r.reply());
    }
    let Some((mods, key)) = keys else { return Ok(()) };
    let keysym = match key {
        0x41..=0x5a => key + 0x20, // XK_a..XK_z
        0x30..=0x39 => key,
        0x70..=0x7b => 0xffbe + (key - 0x70), // XK_F1..
        _ => return Err("不支持这个按键".into()),
    };
    let mut mask = ModMask::from(0u16);
    if mods & 1 != 0 {
        mask |= ModMask::M1;
    }
    if mods & 2 != 0 {
        mask |= ModMask::CONTROL;
    }
    if mods & 4 != 0 {
        mask |= ModMask::SHIFT;
    }
    if mods & 8 != 0 {
        mask |= ModMask::M4;
    }
    let (c, screen) = x11rb::connect(None).map_err(|_| "这台电脑上没有全局快捷键（原生 Wayland），请用托盘菜单".to_string())?;
    let c = std::sync::Arc::new(c);
    let root = c.setup().roots[screen].root;
    let setup = c.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let map = c
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let per = map.keysyms_per_keycode as usize;
    let code = map
        .keysyms
        .chunks(per.max(1))
        .position(|syms| syms.contains(&keysym))
        .map(|i| min + i as u8)
        .ok_or("键盘上找不到这个键")?;
    // the same key with Caps Lock / Num Lock on
    for extra in [
        0u16,
        u16::from(ModMask::LOCK),
        u16::from(ModMask::M2),
        u16::from(ModMask::LOCK | ModMask::M2),
    ] {
        let m = ModMask::from(u16::from(mask) | extra);
        let r = c
            .grab_key(true, root, m, code, GrabMode::ASYNC, GrabMode::ASYNC)
            .map_err(|e| e.to_string())?;
        if r.check().is_err() {
            let _ = c.ungrab_key(x11rb::protocol::xproto::Grab::ANY, root, ModMask::ANY);
            return Err("快捷键已被别的程序占用，请换一个".into());
        }
    }
    *held = Some(Held {
        keys: (mods, key),
        c: c.clone(),
        root,
    });
    std::thread::spawn(move || {
        while GENERATION.load(Ordering::SeqCst) == generation {
            match c.poll_for_event() {
                Ok(Some(Event::KeyPress(_))) => crate::app::ui(crate::screenread::start),
                Ok(Some(_)) => {}
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(60)),
                Err(_) => return,
            }
        }
        // a newer hotkey replaced this one: the grabs go away with the connection
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn characters_have_their_keysyms() {
        assert_eq!(super::x11::keysym('A'), 0x41);
        assert_eq!(super::x11::keysym('é'), 0xe9);
        assert_eq!(super::x11::keysym('北'), 0x0100_5317);
    }
}
