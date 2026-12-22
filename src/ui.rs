//! The panel's state, layout, drawing and input. Nothing here blocks: devices are read and changed on
//! a worker thread, and anything that moves the window is queued in `fx` for `main.rs`.
use crate::gfx::*;
use crate::glass::{Look, Panel, Rect};
use crate::model::{self, Answer, Device, Model, Operation, State, minutes};
use crate::strings::Language;
use crate::system::{self, WindowsDevices};
use std::cell::RefCell;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{HDC, InvalidateRect};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, PostMessageW, SetTimer};

pub const T_ANIM: usize = 1;
pub const T_REFRESH: usize = 2;
pub const T_HOVER: usize = 3;
pub const T_EXPIRY: usize = 4;

const W: f32 = 376.0;
const M: f32 = 12.0; // outer margin, and the padding inside a card
const GAP: f32 = 8.0;
const TOP: f32 = 60.0; // the first card
const ROW: f32 = 64.0;
const IN: f32 = W - 2.0 * M; // width of a card
const BLUE: [Rgba; 2] = [hex(0x5f9be8, 1.0), hex(0x245bac, 1.0)];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Theme { #[default] System, Light, Dark }
impl Theme {
    const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];
    fn from_preference(v: &str) -> Self { match v { "Light" => Self::Light, "Dark" => Self::Dark, _ => Self::System } }
    fn name(self) -> &'static str { ["System", "Light", "Dark"][self as usize] }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shortcut { #[default] Off, CtrlAltQ, CtrlShiftQ }
impl Shortcut {
    const ALL: [Self; 3] = [Self::Off, Self::CtrlAltQ, Self::CtrlShiftQ];
    fn from_preference(v: &str) -> Self { match v { "CtrlAltQ" => Self::CtrlAltQ, "CtrlShiftQ" => Self::CtrlShiftQ, _ => Self::Off } }
    fn name(self) -> &'static str { ["Off", "CtrlAltQ", "CtrlShiftQ"][self as usize] }
    fn label(self) -> &'static str { ["Off", "Ctrl+Alt+Q", "Ctrl+Shift+Q"][self as usize] }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page { Home, Timer(Device), Settings, About }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Toggle(Device), Privacy, Go(Page), Pin, Preset(u16), Adjust(i16), Start, End,
    Theme(Theme), Language(Language), Shortcut(Shortcut), Windows(Device), Github, Exit,
}
pub enum Fx { Hide, Place, Quit, Warn(String, String), Link(&'static str, &'static str) }

struct Pal { ink: Rgba, ink2: Rgba, line: Rgba, accent: Rgba, sel_a: Rgba, sel_b: Rgba, sel_edge: Rgba, sel_ink: Rgba, hover: Rgba, danger: Rgba, field: Rgba, look: Look, body: f32, solid: Option<u32>, dark: bool }

/// Quiet Copy's colours.
fn palette(theme: Theme) -> Pal {
    if system::high_contrast() {
        use windows::Win32::Graphics::Gdi::*;
        let c = |i| { let v = unsafe { GetSysColor(i) }; (v & 255) << 16 | (v & 0xff00) | v >> 16 & 255 };
        let (bg, fg, hl, ht, hot) = (c(COLOR_WINDOW), c(COLOR_WINDOWTEXT), c(COLOR_HIGHLIGHT), c(COLOR_HIGHLIGHTTEXT), c(COLOR_HOTLIGHT));
        let look = Look { wash: [0.0; 3], wash_top: 1.0, wash_low: 1.0, tint: [0.0; 3], gain: 0.0, rim: 0.0, shadow: 0.0, alpha: 1.0 };
        return Pal { ink: hex(fg, 1.0), ink2: hex(fg, 1.0), line: hex(fg, 1.0), accent: hex(hot, 1.0), sel_a: hex(hl, 1.0), sel_b: hex(hl, 1.0), sel_edge: hex(fg, 1.0), sel_ink: hex(ht, 1.0), hover: hex(fg, 0.2), danger: hex(fg, 1.0), field: hex(bg, 1.0), look, body: 1.0, solid: Some(bg), dark: false };
    }
    let dark = match theme { Theme::System => system::system_dark(), Theme::Light => false, Theme::Dark => true };
    let alpha = if system::theme_flag("EnableTransparency") { 0.86 } else { 1.0 };
    if dark {
        Pal { ink: hex(0xedf4ff, 1.0), ink2: hex(0xb8c8df, 1.0), line: hex(0x89abdf, 0.2), accent: hex(0x9cc3ff, 1.0), sel_a: hex(0x35558a, 1.0), sel_b: hex(0x263f64, 1.0), sel_edge: hex(0x5b7fb5, 1.0), sel_ink: hex(0xe3efff, 1.0), hover: hex(0x9cc3ff, 0.1), danger: hex(0xff9db2, 1.0), field: hex(0x0d1729, 0.55),
            look: Look { wash: [36.0, 20.0, 11.0], wash_top: 0.34, wash_low: 0.72, tint: [58.0, 38.0, 23.0], gain: 0.62, rim: 0.34, shadow: 0.34, alpha }, body: 0.92, solid: None, dark }
    } else {
        Pal { ink: hex(0x172742, 1.0), ink2: hex(0x485a72, 1.0), line: hex(0x9fb6d6, 0.42), accent: hex(0x2056a9, 1.0), sel_a: hex(0xffffff, 1.0), sel_b: hex(0xd8e8ff, 1.0), sel_edge: hex(0xa9c9f5, 1.0), sel_ink: hex(0x1b4a94, 1.0), hover: hex(0x3462c4, 0.08), danger: hex(0xa51f3b, 1.0), field: hex(0xffffff, 0.75),
            look: Look { wash: [255.0, 249.0, 243.0], wash_top: 0.2, wash_low: 0.62, tint: [255.0, 252.0, 249.0], gain: 1.0, rim: 0.95, shadow: 0.17, alpha }, body: 0.93, solid: None, dark }
    }
}

struct Hit { r: Rect, act: Act, name: String }
/// A problem, shown under the switches until the next change.
struct Notice { text: String, target: Option<Device> }

pub struct App {
    pub hwnd: HWND, pub gfx: Gfx, pub fx: Vec<Fx>, pub preview: bool, pub visible: bool, pub pinned: bool, pub page: Page, pub rest: Option<Instant>,
    pal: Pal, language: Language, theme: Theme, shortcut: Shortcut, model: Model, known: bool, pending: bool, busy: Vec<Device>, deferred: Option<Operation>, notice: Option<Notice>,
    amount: String, fresh: bool, away: Option<Instant>, mouse: (f32, f32), down: Option<Act>, sel: Option<Act>, hits: RefCell<Vec<Hit>>, knobs: [f32; 5], last: Option<Instant>, size: (f32, f32),
    tx: Sender<Answer>, rx: Receiver<Answer>,
}

fn icon(d: Device) -> char { ['\u{e701}', '\u{e714}', '\u{e720}', '\u{e7e8}'][d as usize] }

impl App {
    pub fn new(hwnd: HWND, preview: bool) -> windows::core::Result<App> {
        let saved = |n| if preview { String::new() } else { system::preference(n) };
        let (tx, rx) = channel();
        let theme = Theme::from_preference(&saved("Theme"));
        Ok(App {
            hwnd, gfx: Gfx::new()?, fx: vec![], preview, visible: false, pinned: false, page: Page::Home, rest: None, pal: palette(theme), language: Language::from_preference(&saved("Language")), theme,
            shortcut: Shortcut::from_preference(&saved("Shortcut")), model: Model::default(), known: false, pending: false, busy: vec![], deferred: None, notice: None, amount: "10".into(), fresh: true,
            away: None, mouse: (-1.0, -1.0), down: None, sel: None, hits: Default::default(), knobs: [0.0; 5], last: None, size: (W, 0.0), tx, rx,
        })
    }
    fn t(&self, s: &'static str) -> &'static str { self.language.text(s) }
    pub fn dirty(&self) { if self.visible { unsafe { let _ = InvalidateRect(Some(self.hwnd), None, false); } } }
    pub fn retheme(&mut self) { self.pal = palette(self.theme); dress(self.hwnd, self.pal.dark); self.dirty(); }

    // ------------------------------------------------------------ opening, closing, hovering

    pub fn opened(&mut self) {
        (self.visible, self.page, self.rest, self.away, self.sel, self.last) = (true, Page::Home, None, None, None, None);
        self.mouse = (-1.0, -1.0);
        self.knobs = self.targets();
        self.retheme();
        unsafe { SetTimer(Some(self.hwnd), T_REFRESH, 1800, None); }
        self.task(Operation::Read);
    }
    pub fn closed(&mut self) {
        (self.visible, self.pinned, self.rest, self.away, self.down) = (false, false, None, None, None);
        unsafe { for t in [T_REFRESH, T_ANIM] { let _ = KillTimer(Some(self.hwnd), t); } }
        self.gfx.release();
    }
    /// Some(true) opens the panel and Some(false) closes it.
    pub fn hover(&mut self, over_icon: bool, over_panel: bool) -> Option<bool> {
        if !self.visible {
            if over_icon { return self.rest.is_some_and(|r| r.elapsed().as_millis() >= 350).then_some(true); }
            self.rest = None;
            unsafe { let _ = KillTimer(Some(self.hwnd), T_HOVER); }
            return None;
        }
        if self.pinned || self.page != Page::Home || over_icon || over_panel { self.away = None; return None; }
        (self.away.get_or_insert_with(Instant::now).elapsed().as_millis() >= 450).then_some(false)
    }
    pub fn refresh(&mut self) { if self.visible && matches!(self.page, Page::Home | Page::Settings) { self.task(Operation::Read); } }
    fn go(&mut self, page: Page) {
        if let Page::Timer(d) = page {
            let left = self.model.timers[d as usize].map_or(10, |t| t.end.saturating_duration_since(Instant::now()).as_secs().div_ceil(60).clamp(1, 1440));
            (self.amount, self.fresh) = (left.to_string(), true);
        }
        (self.page, self.sel) = (page, None);
        self.fx.push(Fx::Place);
    }

    // ------------------------------------------------------------ devices

    /// Runs on a worker thread, because Windows may ask for approval first. One at a time; a change made
    /// during a background reading waits for it.
    fn task(&mut self, op: Operation) {
        let devices = match &op {
            Operation::Read => vec![],
            Operation::Toggle(d) | Operation::Temporary(d, _) => vec![*d],
            Operation::Privacy => vec![Device::Camera, Device::Microphone],
            Operation::Restore(v) | Operation::End(v, _) => v.clone(),
        };
        if op.changing() { if !self.busy.is_empty() { return; } self.busy = devices; self.dirty(); }
        if self.pending { if op.changing() { self.deferred = Some(op); } return; }
        let (tx, hwnd, preview) = (self.tx.clone(), self.hwnd.0 as usize, self.preview);
        if op.changing() { self.notice = None; self.fx.push(Fx::Place); }
        let run = std::thread::Builder::new().name("quiet-switch-device".into()).spawn(move || {
            let answer = if preview { model::execute(&mut Pretend, op) } else { model::execute(&mut WindowsDevices::new(true), op) };
            if tx.send(answer).is_ok() { unsafe { let _ = PostMessageW(Some(HWND(hwnd as *mut _)), crate::WM_REPLY, WPARAM(0), LPARAM(0)); } }
        });
        if run.is_ok() { self.pending = true; } else { self.busy.clear(); self.fx.push(Fx::Warn("Quiet Switch".into(), self.t("Windows reported an error").into())); }
    }
    pub fn reply(&mut self) {
        let Ok(a) = self.rx.try_recv() else { return };
        self.pending = false;
        if self.deferred.is_none() { self.busy.clear(); }
        self.model.apply(&a, Instant::now());
        // The first reading sets the switches; later changes slide.
        if !self.known { self.known = true; self.knobs = self.targets(); }
        if a.exit { self.fx.push(Fx::Quit); return; }
        if let Some((d, why)) = &a.error {
            let title = self.t("Could not change {0}").replace("{0}", self.t(d.label()));
            self.fx.push(Fx::Warn(title.clone(), self.reason(why)));
            self.tell(title, Some(*d));
        } else if let Some(n) = a.notice { crate::access::announce(self.hwnd, self.t(n));
        } else if let Some((d, _)) = a.changes.first() { let s = format!("{}: {}", self.t(d.label()), self.status(*d)); crate::access::announce(self.hwnd, &s); }
        self.dirty();
        if let Some(op) = self.deferred.take() { self.busy.clear(); self.task(op); }
        self.schedule();
    }
    /// The messages of `system.rs` and `model.rs` that have a translation.
    fn reason(&self, why: &str) -> String {
        ["Unavailable", "Administrator approval was canceled.", "Windows did not confirm the requested state."].into_iter().find(|s| *s == why).map_or(why.into(), |s| self.t(s).into())
    }
    fn tell(&mut self, text: String, target: Option<Device>) {
        crate::access::announce(self.hwnd, &text);
        self.notice = Some(Notice { text, target });
        self.fx.push(Fx::Place);
    }
    fn schedule(&self) {
        unsafe { let _ = KillTimer(Some(self.hwnd), T_EXPIRY); }
        if self.pending { return; }
        if let Some(end) = self.model.timers.iter().flatten().filter(|t| t.armed).map(|t| t.end).min() {
            let wait = end.saturating_duration_since(Instant::now()).as_millis().clamp(10, i32::MAX as u128) as u32;
            unsafe { SetTimer(Some(self.hwnd), T_EXPIRY, wait, None); }
        }
    }
    pub fn expire(&mut self) {
        unsafe { let _ = KillTimer(Some(self.hwnd), T_EXPIRY); }
        if self.pending { return; } // `reply` schedules it again
        let now = Instant::now();
        let over: Vec<_> = Device::MEDIA.into_iter().filter(|d| self.model.timers[*d as usize].is_some_and(|t| t.armed && t.end <= now)).collect();
        if over.is_empty() { self.schedule(); } else { self.task(Operation::End(over, false)); }
    }
    /// Active timers end first, so nothing stays on by accident.
    pub fn quit(&mut self) { if self.busy.is_empty() { self.task(Operation::End(self.model.timed_devices(), true)); } }

    fn private(&self) -> bool { self.model.states[1] == State::Off && self.model.states[2] == State::Off }
    fn undoable(&self) -> bool { self.model.restore.iter().any(|r| *r) }
    fn status(&self, d: Device) -> String {
        if self.busy.contains(&d) { return self.t("Changing…").into(); }
        if !self.known { return "…".into(); }
        let state = self.model.states[d as usize];
        match self.model.timers.get(d as usize).copied().flatten() {
            Some(t) if state == State::On => self.t("On until {0}").replace("{0}", &system::local_time(self.language, t.end.saturating_duration_since(Instant::now()))),
            _ => self.t(state.label()).into(),
        }
    }

    // ------------------------------------------------------------ preferences

    fn save(&mut self, key: &str, value: &str) -> bool {
        let ok = self.preview || system::save_preference(key, value).is_ok();
        if !ok { self.tell(self.t("Unable to save the preference.").into(), None); }
        ok
    }
    fn register(&self, s: Shortcut) -> bool {
        let mods = match s { _ if self.preview => return true, Shortcut::Off => return true, Shortcut::CtrlAltQ => MOD_CONTROL | MOD_ALT, Shortcut::CtrlShiftQ => MOD_CONTROL | MOD_SHIFT };
        unsafe { RegisterHotKey(Some(self.hwnd), crate::HOTKEY, mods | MOD_NOREPEAT, b'Q' as u32).is_ok() }
    }
    fn unregister(&self) { if !self.preview { unsafe { let _ = UnregisterHotKey(Some(self.hwnd), crate::HOTKEY); } } }
    pub fn bind(&mut self) { if !self.register(self.shortcut) { self.shortcut = Shortcut::Off; } }
    fn set_shortcut(&mut self, s: Shortcut) {
        if s == self.shortcut { return; }
        self.unregister();
        if !self.register(s) {
            self.fx.push(Fx::Warn("Quiet Switch".into(), self.t("Keyboard shortcut is already in use.").into()));
            self.tell(self.t("Keyboard shortcut is already in use.").into(), None);
        } else if self.save("Shortcut", s.name()) { self.shortcut = s; return; } else { self.unregister(); }
        self.bind();
    }

    // ------------------------------------------------------------ input

    fn run(&mut self, a: Act) {
        match a {
            Act::Toggle(d) => self.task(Operation::Toggle(d)),
            Act::Privacy if self.private() => { let v = Device::MEDIA.into_iter().filter(|d| self.model.restore[*d as usize]).collect(); self.task(Operation::Restore(v)); }
            Act::Privacy => self.task(Operation::Privacy),
            Act::Go(p) => self.go(p),
            Act::Pin => self.pinned = !self.pinned,
            Act::Preset(n) => (self.amount, self.fresh) = (n.to_string(), true),
            Act::Adjust(d) => { let n = (minutes(&self.amount).unwrap_or(1) as i16 + d).clamp(1, 1440); (self.amount, self.fresh) = (n.to_string(), true); }
            Act::Start => if let (Page::Timer(d), Some(n)) = (self.page, minutes(&self.amount)) { self.go(Page::Home); self.task(Operation::Temporary(d, n)); }
            Act::End => if let Page::Timer(d) = self.page { self.go(Page::Home); self.task(Operation::End(vec![d], false)); }
            Act::Theme(t) => if self.save("Theme", t.name()) { self.theme = t; self.retheme(); }
            Act::Language(l) => if self.save("Language", l.preference()) { self.language = l; self.notice = None; self.fx.push(Fx::Place); }
            Act::Shortcut(s) => self.set_shortcut(s),
            Act::Windows(d) => self.fx.push(Fx::Link(d.settings(), self.t("Windows could not open this settings page."))),
            Act::Github => self.fx.push(Fx::Link("https://github.com/y-alshafai/quiet-switch", self.t("Could not open GitHub."))),
            Act::Exit => self.quit(),
        }
        self.dirty();
    }
    fn hit(&self, x: f32, y: f32) -> Option<Act> { self.hits.borrow().iter().rev().find(|h| h.r.has(x, y)).map(|h| h.act) }
    pub fn moved(&mut self, x: f32, y: f32) { let old = self.hit(self.mouse.0, self.mouse.1); self.mouse = (x, y); if self.hit(x, y) != old { self.dirty(); } }
    pub fn press(&mut self, x: f32, y: f32) { self.down = self.hit(x, y); self.sel = None; self.dirty(); }
    pub fn lift(&mut self, x: f32, y: f32) { let d = self.down.take(); if let Some(a) = self.hit(x, y).filter(|a| d == Some(*a)) { self.run(a); } self.dirty(); }
    pub fn typed(&mut self, c: char) {
        if !matches!(self.page, Page::Timer(_)) { return; }
        if c == '\u{8}' { if self.fresh { self.amount.clear(); } else { self.amount.pop(); } self.fresh = false; }
        else if matches!(c, '0'..='9' | '٠'..='٩' | '۰'..='۹') {
            if std::mem::take(&mut self.fresh) { self.amount.clear(); }
            if self.amount.chars().count() < 4 { self.amount.push(c); }
        } else { return; }
        self.dirty();
    }
    pub fn key(&mut self, k: VIRTUAL_KEY) -> bool {
        let shift = unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0;
        let step = match k {
            VK_ESCAPE => { if self.page == Page::Home { self.fx.push(Fx::Hide); } else { self.go(self.parent()); } return true; }
            VK_RETURN | VK_SPACE => {
                if let Some(a) = self.sel { self.run(a); } else if k == VK_RETURN && matches!(self.page, Page::Timer(_)) { self.run(Act::Start); }
                return true;
            }
            VK_TAB if shift => -1,
            VK_UP => -1,
            VK_LEFT => if self.gfx.rtl { 1 } else { -1 },
            VK_RIGHT => if self.gfx.rtl { -1 } else { 1 },
            VK_TAB | VK_DOWN => 1,
            _ => return false,
        };
        let hits = self.hits.borrow();
        let n = hits.len() as i32;
        if n == 0 { return true; }
        let i = match self.sel.and_then(|s| hits.iter().position(|h| h.act == s)) { Some(i) => (i as i32 + step).rem_euclid(n), None if step < 0 => n - 1, None => 0 } as usize;
        let (act, name) = (hits[i].act, hits[i].name.clone());
        drop(hits);
        self.sel = Some(act);
        crate::access::announce(self.hwnd, &name);
        self.dirty();
        true
    }
    fn parent(&self) -> Page { if self.page == Page::About { Page::Settings } else { Page::Home } }

    // ------------------------------------------------------------ drawing

    pub fn scale(&mut self, s: f32) { if self.gfx.s != s { self.gfx.release(); self.gfx.s = s; } }
    /// The size of this page in layout units.
    pub fn measure(&mut self) -> (f32, f32) {
        self.gfx.rtl = self.language.rtl();
        let h = self.cards().last().map_or(TOP, |r| r.bottom()) + M;
        self.size = (W, h);
        self.size
    }
    fn about(&self) -> [&'static str; 3] {
        ["Quiet Switch controls Wi-Fi and device-wide camera and microphone access from the Windows notification area.",
         "Temporary access turns the selected control off at the end of its timer. Keep Quiet Switch running until then. Windows may ask for administrator approval when camera or microphone access changes.",
         "Everything stays on this PC. There is no account, telemetry or background service."].map(|s| self.t(s))
    }
    /// The glass cards of this page, top to bottom, 8 apart.
    fn cards(&self) -> Vec<Rect> {
        let mut hs = match self.page {
            Page::Home => vec![3.0 * ROW + 8.0, ROW + 8.0],
            Page::Timer(_) => vec![248.0, 60.0],
            Page::Settings => vec![ROW, 228.0, 108.0, 60.0],
            Page::About => { let text: f32 = self.about().iter().map(|s| self.para_h(s) + 10.0).sum(); vec![116.0, text + 14.0, 128.0, 60.0] }
        };
        if self.notice.is_some() && matches!(self.page, Page::Home | Page::Settings) { hs.push(44.0); }
        let mut y = TOP;
        hs.iter().map(|h| { let r = Rect::new(M, y, IN, *h); y += h + GAP; r }).collect()
    }
    fn para_h(&self, s: &str) -> f32 { self.gfx.layout(s, SMALL, IN - 2.0 * M, 400.0, Al::Justify, 0).map_or(0.0, |l| self.gfx.size(&l).1.ceil()) }
    fn para(&self, s: &str, y: f32, c: Rgba) -> f32 {
        let Some(l) = self.gfx.layout(s, SMALL, IN - 2.0 * M, 400.0, Al::Justify, 0) else { return 0.0 };
        self.gfx.draw(&l, 2.0 * M, y, c);
        self.gfx.size(&l).1.ceil()
    }
    /// Arabic mirrors every position; text turns by itself.
    fn m(&self, r: Rect) -> Rect { if self.gfx.rtl { Rect::new(W - r.right(), r.y, r.w, r.h) } else { r } }
    fn on(&self, r: Rect) -> bool { self.m(r).has(self.mouse.0, self.mouse.1) }
    /// Makes an area clickable and shows the keyboard focus on it.
    fn add(&self, r: Rect, q: f32, act: Act, name: impl Into<String>) {
        let r = self.m(r);
        if self.sel == Some(act) { self.gfx.stroke(r.inset(-2.0), q + 2.0, self.pal.accent, 2.0); }
        self.hits.borrow_mut().push(Hit { r, act, name: name.into() });
    }
    fn text(&self, s: &str, r: Rect, f: Font, c: Rgba, al: Al) {
        #[cfg(test)]
        if self.gfx.width(s, f) > r.w + 1.0 { tests::CUT.with_borrow_mut(|v| v.push(format!("{s:?} needs {} of {}", self.gfx.width(s, f), r.w))); }
        self.gfx.text(s, self.m(r), f, c, al);
    }
    fn glyph(&self, g: char, r: Rect, c: Rgba) { self.gfx.icon(g, self.m(r), c); }
    fn pill(&self, r: Rect, q: f32) {
        let r = self.m(r);
        self.gfx.fill(Rect::new(r.x, r.y + 1.5, r.w, r.h), q, [0.1, 0.22, 0.42, 0.13]);
        self.gfx.grad(r, q, self.pal.sel_a, self.pal.sel_b);
        self.gfx.stroke(r, q, self.pal.sel_edge, 1.0);
    }
    fn button(&self, r: Rect, g: char, active: bool, act: Act, name: &str) {
        let hot = self.on(r);
        if active { self.pill(r, 12.0); } else if hot { self.gfx.fill(self.m(r), 12.0, self.pal.hover); }
        self.glyph(g, r, if active || hot { self.pal.accent } else { self.pal.ink2 });
        self.add(r, 12.0, act, name);
    }
    /// A labelled button; `main` is the one blue button of a page.
    fn wide(&self, r: Rect, g: Option<char>, s: &str, main: bool, act: Option<Act>) {
        let (p, b) = (&self.pal, self.m(r));
        let ink = if main && act.is_some() { self.gfx.grad(b, 14.0, BLUE[0], BLUE[1]); [1.0; 4] } else { self.pill(r, 14.0); if act.is_some() { p.sel_ink } else { p.ink2 } };
        if act.is_some() && self.on(r) { self.gfx.fill(b, 14.0, if main { [1.0, 1.0, 1.0, 0.14] } else { p.hover }); }
        let tw = self.gfx.width(s, SMALL_B).min(r.w - 48.0);
        let x = r.x + (r.w - tw - if g.is_some() { 24.0 } else { 0.0 }) / 2.0;
        if let Some(g) = g { self.glyph(g, Rect::new(x, r.y, 16.0, r.h), ink); }
        self.text(s, Rect::new(x + if g.is_some() { 24.0 } else { 0.0 }, r.y, tw + 1.0, r.h), SMALL_B, ink, Al::Left);
        if let Some(a) = act { self.add(r, 14.0, a, s); }
    }
    fn segments<T: PartialEq + Copy>(&self, y: f32, title: &'static str, all: [T; 3], now: T, name: impl Fn(T) -> &'static str, act: impl Fn(T) -> Act) {
        let (p, x, w) = (&self.pal, 2.0 * M, IN - 2.0 * M);
        let title = self.t(title);
        self.text(&if self.gfx.rtl { title.into() } else { title.to_uppercase() }, Rect::new(x + 2.0, y, w, 20.0), CAPS, p.ink2, Al::Left);
        let bar = Rect::new(x, y + 24.0, w, 36.0);
        self.gfx.fill(self.m(bar), 12.0, p.field);
        self.gfx.stroke(self.m(bar), 12.0, p.line, 1.0);
        for (i, v) in all.into_iter().enumerate() {
            let r = Rect::new(x + 3.0 + i as f32 * (w - 6.0) / 3.0, y + 27.0, (w - 6.0) / 3.0, 30.0);
            let s = self.t(name(v));
            if v == now { self.pill(r, 9.0); } else if self.on(r) { self.gfx.fill(self.m(r), 9.0, p.hover); }
            self.text(s, r, SMALL_B, if v == now { p.sel_ink } else { p.ink2 }, Al::Center);
            self.add(r, 9.0, act(v), format!("{title}, {s}"));
        }
    }
    /// Off, on, and halfway for radios that disagree.
    fn switch(&self, r: Rect, k: f32, live: bool) {
        let (g, p, b) = (&self.gfx, &self.pal, self.m(r));
        let k = k.clamp(0.0, 1.0);
        let fade = if live { 1.0 } else { 0.45 };
        let a = |c: Rgba, f: f32| [c[0], c[1], c[2], c[3] * f];
        g.fill(b, 14.0, a(p.field, 1.0 - k));
        g.stroke(b, 14.0, a(p.ink2, (1.0 - k) * fade), 1.5);
        g.grad(b, 14.0, a(BLUE[0], k * fade), a(BLUE[1], k * fade));
        let d = 18.0 + 4.0 * k;
        let along = 5.0 + k * (r.w - 22.0 - 3.0 - 5.0);
        let x = if g.rtl { b.right() - along - d } else { b.x + along };
        let ink = std::array::from_fn(|i| p.ink2[i] + (1.0 - p.ink2[i]) * k);
        g.fill(Rect::new(x, b.mid() - d / 2.0, d, d), d / 2.0, a(ink, fade));
    }
    fn row(&self, y: f32, g: char, title: &str, status: &str, k: usize, live: bool, act: Act, tail: f32) {
        let p = &self.pal;
        let r = Rect::new(M + 4.0, y, IN - 8.0, ROW);
        if live && self.on(r) { self.gfx.fill(self.m(r.inset(2.0)), 14.0, p.hover); }
        let tile = Rect::new(2.0 * M, r.mid() - 20.0, 40.0, 40.0);
        let on = self.knobs[k];
        self.gfx.fill(self.m(tile), 12.0, p.field);
        self.gfx.stroke(self.m(tile), 12.0, p.line, 1.0);
        if on > 0.0 { let c = |c: Rgba| [c[0], c[1], c[2], on]; self.gfx.grad(self.m(tile), 12.0, c(BLUE[0]), c(BLUE[1])); }
        self.glyph(g, tile, std::array::from_fn(|i| p.ink2[i] + (1.0 - p.ink2[i]) * on));
        let (x, sx) = (tile.right() + 12.0, W - 2.0 * M - 48.0);
        let w = sx - tail - x - 8.0;
        self.text(title, Rect::new(x, r.mid() - 20.0, w, 21.0), BOLD, p.ink, Al::Left);
        self.text(status, Rect::new(x, r.mid() + 1.0, w, 18.0), SMALL, p.ink2, Al::Left);
        self.switch(Rect::new(sx, r.mid() - 14.0, 48.0, 28.0), on, live);
        if live { self.add(r.inset(2.0), 14.0, act, format!("{title}, {status}")); }
    }
    fn targets(&self) -> [f32; 5] {
        let s = |d: usize| match self.model.states[d] { State::On => 1.0, State::Mixed => 0.5, _ => 0.0 };
        [s(0), s(1), s(2), s(3), if self.private() { 1.0 } else { 0.0 }]
    }
    /// Moves the switches towards their state; the timer runs only while one is moving.
    fn animate(&mut self) {
        let to = self.targets();
        let dt = self.last.replace(Instant::now()).map_or(0.016, |t| t.elapsed().as_secs_f32()).min(0.05);
        let still = !system::motion();
        let mut moving = false;
        for (k, t) in self.knobs.iter_mut().zip(to) {
            *k += (t - *k) * if still { 1.0 } else { 1.0 - (-dt * 16.0).exp() };
            if (t - *k).abs() < 0.01 { *k = t; } else { moving = true; }
        }
        unsafe { if moving { SetTimer(Some(self.hwnd), T_ANIM, 15, None); } else { let _ = KillTimer(Some(self.hwnd), T_ANIM); self.last = None; } }
    }

    pub fn paint(&mut self, dc: HDC) {
        self.animate();
        let cards = self.cards();
        let panels: Vec<Panel> = cards.iter().map(|r| Panel { r: *r, radius: 20.0, body: self.pal.body }).collect();
        let s = self.gfx.s;
        let px = ((self.size.0 * s).round() as usize, (self.size.1 * s).round() as usize);
        if self.gfx.begin(px.0, px.1, &self.pal.look, &panels, self.pal.solid).is_err() { return; }
        self.hits.borrow_mut().clear();
        if self.pal.solid.is_some() { for r in &cards { self.gfx.stroke(*r, 20.0, self.pal.line, 1.0); } }
        self.draw_head();
        match self.page {
            Page::Home => self.draw_home(&cards),
            Page::Timer(d) => self.draw_timer(d, &cards),
            Page::Settings => self.draw_settings(&cards),
            Page::About => self.draw_about(&cards),
        }
        if let (Some(n), Page::Home | Page::Settings) = (&self.notice, self.page) {
            let r = cards[cards.len() - 1];
            if n.target.is_some() && self.on(r) { self.gfx.fill(self.m(r.inset(4.0)), 16.0, self.pal.hover); }
            self.glyph('\u{e7ba}', Rect::new(r.x + 12.0, r.y, 20.0, r.h), self.pal.danger);
            self.text(&n.text, Rect::new(r.x + 42.0, r.y, r.w - 78.0, r.h), SMALL_B, self.pal.ink, Al::Left);
            if let Some(d) = n.target {
                self.glyph(if self.gfx.rtl { '\u{e76b}' } else { '\u{e76c}' }, Rect::new(r.right() - 32.0, r.y, 20.0, r.h), self.pal.ink2);
                self.add(r.inset(4.0), 16.0, Act::Windows(d), format!("{}, {}", n.text, self.t("Open Windows Settings")));
            }
        }
        let _ = self.gfx.end(dc);
    }
    fn mark(&self, r: Rect) {
        let (r, k) = (self.m(r), r.w / 240.0);
        self.gfx.fill(r, 60.0 * k, hex(0x2f6fdf, 1.0));
        self.gfx.fill(Rect::new(r.x + 36.0 * k, r.y + 68.0 * k, 168.0 * k, 104.0 * k), 52.0 * k, [1.0; 4]);
        self.gfx.fill(Rect::new(r.x + 116.0 * k, r.y + 84.0 * k, 72.0 * k, 72.0 * k), 36.0 * k, hex(0x2f6fdf, 1.0));
    }
    fn draw_head(&self) {
        let title = |s: &str, x: f32, w: f32| self.text(s, Rect::new(x, 14.0, w, 36.0), TITLE, self.pal.ink, Al::Left);
        if self.page == Page::Home {
            self.mark(Rect::new(2.0 * M, 14.0, 36.0, 36.0)); // over the tiles, and the name over the titles
            title("Quiet Switch", 76.0, 190.0);
            self.button(Rect::new(W - M - 80.0, 14.0, 36.0, 36.0), if self.pinned { '\u{e77a}' } else { '\u{e718}' }, self.pinned, Act::Pin, self.t(if self.pinned { "Unpin panel" } else { "Pin panel open" }));
            self.button(Rect::new(W - M - 36.0, 14.0, 36.0, 36.0), '\u{e713}', false, Act::Go(Page::Settings), self.t("Settings"));
        } else {
            self.button(Rect::new(M, 14.0, 36.0, 36.0), if self.gfx.rtl { '\u{e72a}' } else { '\u{e72b}' }, false, Act::Go(self.parent()), self.t("Back"));
            title(match self.page { Page::Timer(d) => self.t(d.label()), Page::About => self.t("About"), _ => self.t("Settings") }, 60.0, W - 60.0 - M);
        }
    }
    fn draw_home(&self, c: &[Rect]) {
        let idle = self.busy.is_empty() && self.known;
        for (i, d) in Device::MEDIA.into_iter().enumerate() {
            let y = c[0].y + 4.0 + i as f32 * ROW;
            let timed = self.model.timers[i].is_some();
            if i > 0 { self.gfx.fill(self.m(Rect::new(76.0, y - 0.5, W - 76.0 - 2.0 * M, 1.0)), 0.0, self.pal.line); }
            let title = self.t(d.label());
            self.row(y, icon(d), title, &self.status(d), i, idle && self.model.states[i].toggle().is_some(), Act::Toggle(d), 44.0);
            if idle && (timed || matches!(self.model.states[i], State::On | State::Off)) {
                self.button(Rect::new(W - 2.0 * M - 48.0 - 44.0, y + 14.0, 36.0, 36.0), '\u{e916}', timed, Act::Go(Page::Timer(d)), &format!("{}, {title}", self.t("Temporary access")));
            }
        }
        let on = self.private();
        let note = if self.busy.len() == 2 { "Changing…" } else if on { "Camera and microphone are off" } else { "Turns off camera and microphone" };
        self.row(c[1].y + 4.0, '\u{ea18}', self.t("Privacy mode"), self.t(note), 4, idle && (!on || self.undoable()), Act::Privacy, 0.0);
    }
    fn draw_timer(&self, d: Device, c: &[Rect]) {
        let (p, r) = (&self.pal, c[0]);
        // One sentence to a line.
        for (i, s) in self.t("Access turns off when the timer ends. Keep Quiet Switch running.").split_inclusive('.').enumerate() {
            self.text(s.trim(), Rect::new(2.0 * M, r.y + 10.0 + i as f32 * 18.0, IN - 2.0 * M, 18.0), SMALL, p.ink2, Al::Left);
        }
        let f = Rect::new(W / 2.0 - 72.0, r.y + 58.0, 144.0, 76.0);
        let ok = minutes(&self.amount);
        self.gfx.fill(f, 16.0, p.field);
        self.gfx.stroke(f, 16.0, if ok.is_some() { p.accent } else { p.danger }, 1.5);
        self.text(&self.amount, Rect::new(f.x, f.y + 2.0, f.w, 52.0), HUGE, p.ink, Al::Center);
        if self.amount.is_empty() { self.gfx.fill(Rect::new(f.x + f.w / 2.0 - 1.0, f.y + 14.0, 2.0, 32.0), 1.0, p.accent); }
        self.text(self.t("Minutes"), Rect::new(f.x, f.y + 52.0, f.w, 18.0), SMALL, p.ink2, Al::Center);
        for (x, s, d, name) in [(48.0, '\u{e738}', -1, "Decrease minutes"), (W - 48.0 - 44.0, '\u{e710}', 1, "Increase minutes")] {
            let b = Rect::new(x, f.mid() - 22.0, 44.0, 44.0);
            self.pill(b, 22.0);
            if self.on(b) { self.gfx.fill(self.m(b), 22.0, p.hover); }
            self.glyph(s, b, p.sel_ink);
            self.add(b, 22.0, Act::Adjust(d), self.t(name));
        }
        let w = (IN - 2.0 * M - 24.0) / 4.0;
        for (i, n) in [5, 10, 20, 30].into_iter().enumerate() {
            let b = Rect::new(2.0 * M + i as f32 * (w + 8.0), f.bottom() + 20.0, w, 36.0);
            if ok == Some(n) { self.pill(b, 12.0); } else { self.gfx.fill(self.m(b), 12.0, p.field); self.gfx.stroke(self.m(b), 12.0, p.line, 1.0); if self.on(b) { self.gfx.fill(self.m(b), 12.0, p.hover); } }
            self.text(&n.to_string(), b, SMALL_B, if ok == Some(n) { p.sel_ink } else { p.ink2 }, Al::Center);
            self.add(b, 12.0, Act::Preset(n), self.t("{0} minutes").replace("{0}", &n.to_string()));
        }
        let end = match ok { Some(n) => self.t("Ends around {0}").replace("{0}", &system::local_time(self.language, Duration::from_secs(n as u64 * 60))), None => self.t("Enter a duration from 1 to 1440 minutes.").into() };
        self.text(&end, Rect::new(2.0 * M, r.bottom() - 46.0, IN - 2.0 * M, 36.0), BODY, if ok.is_some() { p.ink } else { p.danger }, Al::Center);
        let (b, active) = (c[1].inset(8.0), self.model.timers[d as usize].is_some());
        let go = ok.is_some().then_some(Act::Start).filter(|_| self.busy.is_empty());
        if active {
            let w = (b.w - 8.0) / 2.0;
            self.wide(Rect::new(b.x, b.y, w, b.h), None, self.t("End now"), false, Some(Act::End).filter(|_| self.busy.is_empty()));
            self.wide(Rect::new(b.x + w + 8.0, b.y, w, b.h), None, self.t("Update timer"), true, go);
        } else { self.wide(b, None, self.t("Start timer"), true, go); }
    }
    fn draw_settings(&self, c: &[Rect]) {
        let s = Device::Startup;
        self.row(c[0].y, icon(s), self.t(s.label()), &self.status(s), 3, self.busy.is_empty() && self.known, Act::Toggle(s), 0.0);
        let y = c[1].y + M;
        self.segments(y, "Theme", Theme::ALL, self.theme, Theme::name, Act::Theme);
        self.segments(y + 72.0, "Language", [Language::English, Language::French, Language::Arabic], self.language, |l| ["English", "Français", "العربية"][l as usize], Act::Language);
        self.segments(y + 144.0, "Keyboard shortcut", Shortcut::ALL, self.shortcut, Shortcut::label, Act::Shortcut);
        let title = self.t("Windows settings");
        self.text(&if self.gfx.rtl { title.into() } else { title.to_uppercase() }, Rect::new(2.0 * M + 2.0, c[2].y + M, IN - 2.0 * M, 20.0), CAPS, self.pal.ink2, Al::Left);
        let w = (IN - 2.0 * M - 16.0) / 3.0;
        for (i, d) in Device::MEDIA.into_iter().enumerate() {
            let b = Rect::new(2.0 * M + i as f32 * (w + 8.0), c[2].y + 36.0, w, 60.0);
            let s = self.t(["Wi-Fi", "Camera", "Microphone"][i]);
            self.pill(b, 14.0);
            if self.on(b) { self.gfx.fill(self.m(b), 14.0, self.pal.hover); }
            self.glyph(icon(d), Rect::new(b.x, b.y + 8.0, b.w, 24.0), self.pal.sel_ink);
            self.text(s, Rect::new(b.x, b.y + 34.0, b.w, 18.0), SMALL_B, self.pal.sel_ink, Al::Center);
            self.add(b, 14.0, Act::Windows(d), format!("{title}, {s}"));
        }
        let b = c[3].inset(8.0);
        let w = (b.w - 8.0) / 2.0;
        self.wide(Rect::new(b.x, b.y, w, b.h), Some('\u{e946}'), self.t("About"), false, Some(Act::Go(Page::About)));
        self.wide(Rect::new(b.x + w + 8.0, b.y, w, b.h), Some('\u{e7e8}'), self.t("Exit"), false, Some(Act::Exit).filter(|_| self.busy.is_empty()));
    }
    fn draw_about(&self, c: &[Rect]) {
        let p = &self.pal;
        self.mark(Rect::new(W / 2.0 - 24.0, c[0].y + 14.0, 48.0, 48.0));
        self.text("Quiet Switch", Rect::new(c[0].x, c[0].y + 66.0, IN, 24.0), TITLE, p.ink, Al::Center);
        self.text(self.t("Version 1.0"), Rect::new(c[0].x, c[0].y + 90.0, IN, 18.0), SMALL, p.ink2, Al::Center);
        let mut y = c[1].y + M;
        for s in self.about() { y += self.para(s, y, p.ink) + 10.0; }
        for (i, (g, s)) in [('\u{e77b}', "Built by Yamen Alshafai"), ('\u{e943}', "Written in Rust"), ('\u{e950}', "100% native ARM64"), ('\u{e8a7}', "Open source, MIT License")].into_iter().enumerate() {
            let r = Rect::new(2.0 * M, c[2].y + 8.0 + i as f32 * 28.0, IN - 2.0 * M, 28.0);
            self.glyph(g, Rect::new(r.x, r.y, 20.0, r.h), p.accent);
            self.text(self.t(s), Rect::new(r.x + 32.0, r.y, r.w - 32.0, r.h), SMALL_B, p.ink, Al::Left);
        }
        self.wide(c[3].inset(8.0), Some('\u{e71b}'), self.t("Quiet Switch on GitHub"), true, Some(Act::Github));
    }
}

/// Invented devices for the test panel, so that trying a switch changes nothing in Windows.
struct Pretend;
static PRETEND: std::sync::Mutex<[State; 4]> = std::sync::Mutex::new([State::On, State::On, State::On, State::Off]);
impl model::Devices for Pretend {
    fn read(&mut self, d: Device) -> State { PRETEND.lock().unwrap()[d as usize] }
    fn set(&mut self, d: Device, on: bool) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(250));
        if std::env::var("QUIET_SWITCH_FAIL").is_ok_and(|f| f == d.label()) { return Err("Administrator approval was canceled.".into()); }
        PRETEND.lock().unwrap()[d as usize] = State::from_enabled(on);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC};
    thread_local! { pub static CUT: RefCell<Vec<String>> = RefCell::default(); }

    /// Paints every page in every language and state: nothing is cut off, everything clickable is inside
    /// the panel, equal things have equal sizes, and Arabic is the exact mirror image.
    #[test]
    fn every_page_fits_and_lines_up() {
        let mut a = App::new(HWND::default(), true).unwrap();
        a.known = true;
        a.pal.solid = Some(0xffffff); // the glass itself is not measured here
        let dc = unsafe { CreateCompatibleDC(None) };
        let pages = [Page::Home, Page::Timer(Device::Camera), Page::Timer(Device::Microphone), Page::Settings, Page::About];
        for state in [State::On, State::Off, State::Mixed, State::Unavailable] {
            for timed in [false, true] {
                a.model.states = [state; 4];
                a.model.timers = [timed.then(|| model::Timer { end: Instant::now() + Duration::from_secs(86_000), armed: true }); 3];
                for page in pages {
                    let mut plain: Vec<Rect> = vec![];
                    for l in [Language::English, Language::French, Language::Arabic] {
                        for note in ["", "Could not change {0}", "Privacy mode undone", "Keyboard shortcut is already in use."] {
                            (a.page, a.language) = (page, l);
                            a.notice = (!note.is_empty()).then(|| Notice { text: l.text(note).replace("{0}", l.text("Microphone access")), target: Some(Device::Camera) });
                            a.measure();
                            a.paint(dc);
                            let cut = CUT.take();
                            assert!(cut.is_empty(), "{page:?} {l:?} {state:?}: {cut:?}");
                            let cards = a.cards();
                            assert!(cards.windows(2).all(|c| (c[1].y - c[0].bottom() - GAP).abs() < 0.01));
                            assert!(cards.iter().all(|c| c.x == M && c.right() == W - M));
                            assert_eq!(cards.last().unwrap().bottom() + M, a.size.1);
                            let hits: Vec<Rect> = a.hits.borrow().iter().map(|h| h.r).collect();
                            assert!(hits.len() >= 2, "nothing was drawn");
                            for r in &hits { assert!(r.x >= M && r.right() <= W - M && r.y >= M && r.bottom() <= a.size.1 - M, "{page:?} {r:?}"); assert!(r.h >= 30.0 && r.w >= 36.0); }
                            assert!(a.hits.borrow().iter().all(|h| !h.name.is_empty()));
                            if page != Page::About && note.is_empty() {
                                if l == Language::English { plain = hits; } else if l == Language::Arabic {
                                    assert_eq!(plain.len(), hits.len());
                                    for (e, r) in plain.iter().zip(&hits) { assert!((W - e.right() - r.x).abs() < 0.01 && e.y == r.y && e.w == r.w); }
                                }
                            }
                        }
                    }
                }
            }
        }
        unsafe { let _ = DeleteDC(dc); }
    }

    #[test]
    fn typing_minutes() {
        let mut a = App::new(HWND::default(), true).unwrap();
        a.page = Page::Timer(Device::Wifi);
        for c in "45x".chars() { a.typed(c); }
        assert_eq!(a.amount, "45"); // the first digit replaces the suggestion
        a.run(Act::Adjust(1));
        assert_eq!(a.amount, "46");
        for c in "99999".chars() { a.typed(c); }
        assert_eq!((a.amount.as_str(), minutes(&a.amount)), ("9999", None));
        a.run(Act::Start);
        assert!(matches!(a.page, Page::Timer(_)), "an impossible time does not start");
        a.typed('\u{8}');
        assert_eq!(a.amount, "999");
        a.run(Act::Preset(30));
        a.run(Act::Adjust(-1));
        assert_eq!(a.amount, "29");
    }
}
