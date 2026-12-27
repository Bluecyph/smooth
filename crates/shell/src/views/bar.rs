//! The bar: the islands and the pill at rest.
use crate::communications::{shortcuts, Client, Target};
use crate::state::*;
use crate::ui::*;
use smooth_compose::glass::Rim;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, AppIndicator, BorderStrength, Count, Detail, DiskShows, GlowColor, IdleDisplay, Island, MinimalStyle, PillBorder};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::{Sky, Weather};
use smooth_core::i18n::{capital, long_date, plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const SLOT: f32 = 42.0;
pub const APP_PAD: f32 = 5.0;
pub const COMPACT: f32 = 44.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Shared by the live stroke, the style picker and offscreen previews.
pub fn pill_rim(c: &Palette, style: PillBorder, strength: BorderStrength) -> Option<Rim> {
    let white = Color::WHITE;
    let mut rim = match style {
        PillBorder::Off => return None,
        PillBorder::Classic => Rim::classic(c),
        // Two opposite catches of light, fading away across the middle.
        PillBorder::Gleam => Rim { from: white.alpha(if c.dark { 0.76 } else { 0.94 }), to: c.accent.alpha(if c.dark { 0.05 } else { 0.18 }), diagonal: true, mirror: true },
        // A continuous pale upper edge with a softer coloured underside.
        PillBorder::Pearl => Rim { from: white.alpha(if c.dark { 0.54 } else { 0.98 }), to: c.accent.mix(c.text, 0.42).alpha(if c.dark { 0.24 } else { 0.27 }), diagonal: false, mirror: false },
        PillBorder::Accent => Rim { from: c.accent.mix(white, if c.dark { 0.22 } else { 0.10 }).alpha(0.95), to: c.accent.alpha(0.43), diagonal: true, mirror: false },
    };
    let weight = match strength {
        BorderStrength::Subtle => 0.52,
        BorderStrength::Normal => 1.0,
        BorderStrength::Bright => 1.7,
    };
    rim.from.a = (rim.from.a * weight).min(1.0);
    rim.to.a = (rim.to.a * weight).min(1.0);
    Some(rim)
}

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

/// Only a live notification needs extra space above the resting row.
pub fn height(st: &State, i: Island) -> f32 {
    if i == Island::Pill && st.pill() == Pill::Toast {
        62.0
    } else {
        H
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h: height(st, i) };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), f.h)
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i, ctx.monitor) {
        let mut a = ui.p.area();
        let song = i == Island::Pill && st.pill_on(ctx.monitor) == Pill::Media && a.w > COMPACT + 1.0;
        let controls = song && st.controls_on(ctx.monitor).is_some();
        if controls {
            // Keep the cover as a distinct Home button. Bare space between
            // controls can still be used to drag the pill.
            a.w = 40.0;
        }
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        if song {
            // Avoid lighting up the entire pill just before the buttons appear.
            s.glow = None;
        }
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        if i == Island::ShowDesktop || controls {
            s.tip = Some(s.label.clone());
        }
    }
    let a = ui.p.area();
    if a.w <= COMPACT + 1.0 {
        match i {
            Island::Pill if st.pill() == Pill::Idle && st.cfg.bar.idle_display == IdleDisplay::Minimal => return minimal(ui, a),
            Island::Pill => return ui.p.icon(g::BELL, a, 18.0, c.accent),
            Island::Status => {
                let (mic, cam) = st.activity_icons();
                let mut r = a.inset(3.0, 0.0);
                if !mic && !cam {
                    ui.p.icon(net_glyph(st), r, 17.0, c.text);
                }
                if mic {
                    let w = if cam { r.w * 0.5 } else { r.w };
                    ui.p.icon(g::MIC, r.cut_left(w), 14.0, mic_color(ui));
                }
                if cam {
                    ui.p.icon(g::CAMERA, r, 15.0, c.good);
                }
                let s = ui.spot(a, tr("Quick settings"), a.h / 2.0, Act::Toggle(What::Quick(Quick::Main)));
                s.alt = Act::Open(What::Menu(Menu::Bar));
                if mic || cam {
                    s.detail = [mic.then(|| tr("Microphone in use")), cam.then(|| tr("Camera in use"))].into_iter().flatten().collect::<Vec<_>>().join(", ");
                    s.tip = Some(s.detail.clone());
                }
                return;
            }
            Island::Privacy => {
                // A single shortcut fits in full. On a narrow screen keep
                // every control reachable from one Quick settings button.
                if call_width(st, false) <= 32.0 {
                    draw_calls(ui, a.center(32.0, 32.0), false);
                } else {
                    ui.p.icon(g::HEADPHONES, a, 17.0, c.accent);
                    let s = ui.spot(a, tr("Call controls"), a.h / 2.0, Act::Toggle(What::Quick(Quick::Main)));
                    s.tip = Some(tr("Call controls").into());
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                }
                return;
            }
            _ => {}
        }
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Pill if st.pill() == Pill::Idle => match idle_weather(st) {
            Some(w) => format!("{}, {}, {}", super::widgets::sky_name(w.sky), degrees(st, w.temp), forecast_line(st, w)),
            None if st.cfg.bar.idle_display != IdleDisplay::Minimal => capital(&long_date(st.today())),
            None => String::new(),
        },
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island, monitor: isize) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill_on(monitor) {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => None, // Each visible account has its own hover and accessibility target.
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray | Island::Privacy => None,
    }
}

/// One ring per account assigned to the bar. Its size stays put across
/// readings and resets, even when the busiest limit changes.
fn ai_limits(f: &mut Flow, st: &State) {
    use super::widgets::{provider_icon, reset_time, window_name};
    use smooth_core::config::Seat;
    let (cfg, c, now) = (&st.cfg.ai, f.c, utc(st));
    let seats = smooth_core::usage::seats(cfg, &st.accounts);
    let mut plans = st.accounts.iter().zip(seats).filter(|x| x.1 == Seat::Bar).filter_map(|(p, _)| Some((p, p.main(cfg.number, now)?))).peekable();
    let action = || Act::Toggle(What::Widget(Island::Ai));
    if plans.peek().is_none() {
        f.gap(10.0);
        f.icon(g::BOLT, 14.0, c.dim);
        f.gap(7.0);
        f.text(tr("AI limits"), 12.5, 400, c.dim);
        f.gap(14.0);
        if let Some(ui) = &mut f.ui {
            ui.spot(ui.p.area(), tr("AI limits"), f.h / 2.0, action()).alt = Act::Open(What::Menu(Menu::Bar));
        }
        return;
    }
    let compact = cfg.detail == Detail::Rings;
    let gap = if compact { 3.0 } else { 6.0 };
    let end = if compact { 6.0 } else { 14.0 };
    while let Some((p, w)) = plans.next() {
        let start = f.x;
        let used = w.used / 100.0;
        let shown = cfg.shown(used);
        f.gap(if start == 0.0 { 6.0 } else { gap });
        f.add(28.0, |ui, r| {
            ui.p.ring(r.cx(), r.cy(), 12.75, 2.5, shown, load_color(&c, used), load_track(&c, used));
            provider_icon(ui, p, r.center(16.0, 16.0));
        });
        if !compact {
            f.gap(7.0);
            if cfg.detail == Detail::Names {
                f.text(&p.name, 12.5, 400, c.dim);
                f.gap(5.0);
            }
            f.sized(&percent(shown), "100%", 13.0, 600, c.text);
        }
        f.gap(if plans.peek().is_some() { gap } else { end });
        if let Some(ui) = &mut f.ui {
            let name = if p.name == p.maker || p.maker.is_empty() { p.name.clone() } else { format!("{} ({})", p.name, p.maker) };
            let s = ui.spot(rect(start, 0.0, f.x - start, f.h), &name, f.h / 2.0, action());
            s.alt = Act::Open(What::Menu(Menu::Bar));
            s.detail = format!("{} · {}", window_name(&w), limit(cfg, w.used));
            let reset = reset_time(&w, now);
            if !reset.is_empty() {
                s.detail += " · ";
                s.detail += &reset;
            }
            s.tip = Some(format!("{name} · {}", s.detail));
        }
    }
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => tr("{} used").replace("{}", &p),
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

const VOICE_WIDTH: f32 = 96.0;

/// Shared with Quick settings, including when only a compact status button fits.
fn voice_controls(ui: &mut Ui, mut r: Rect, call: smooth_platform::voice::Discord) {
    use smooth_platform::voice::Button;
    let (st, c) = (ui.st, ui.c);
    ui.p.fill(r, 14.0, c.accent.alpha(0.13));
    let logo = r.cut_left(32.0);
    let id = st.owner.get(&call.window).map(String::as_str).unwrap_or("com.squirrel.Discord.Discord");
    if let Some(icon) = st.icon(id) {
        ui.p.image_fit(&icon, logo.center(18.0, 18.0), 1.0);
    } else {
        ui.center("D", logo, 13.0, 600, c.text);
    }
    let spot = ui.spot(logo, "Discord", 12.0, Act::ShowDiscord);
    spot.tip = Some(tr("Discord voice chat").into());
    spot.alt = Act::Open(What::Quick(Quick::Inputs));
    for (button, glyph) in [(Button::Mic, g::MIC), (Button::Deafen, g::HEADPHONES)] {
        let b = r.cut_left(32.0);
        let on = call.on(button);
        let name = match (button, on) {
            (Button::Mic, false) => tr("Mute in Discord"),
            (Button::Mic, true) => tr("Unmute in Discord"),
            (Button::Deafen, false) => tr("Deafen in Discord"),
            (Button::Deafen, true) => tr("Undeafen in Discord"),
        };
        if on {
            ui.p.fill(b.inset(1.0, 1.0), 12.0, c.bad.alpha(0.16));
        }
        ui.p.icon(glyph, b, 15.0, if on { c.bad } else { c.text });
        if on {
            let (x, y) = (b.cx(), b.cy());
            ui.p.line((x - 7.5, y - 7.5), (x + 7.5, y + 7.5), 1.8, c.bad);
        }
        let s = ui.spot(b, name, 12.0, Act::Voice(call, button));
        s.role = Role::Toggle(on);
        s.tip = Some(name.into());
        s.alt = Act::Open(What::Quick(Quick::Inputs));
    }
}

fn client_button(ui: &mut Ui, r: Rect, client: Client, target: Target, quick: bool) {
    let st = ui.st;
    let (key, tip) = match target {
        Target::Tray(i) => {
            let tip = if client == Client::Fluxer { tr("Fluxer menu · Mute and deafen in voice chat").into() } else { format!("{} · {}", client.name(), tr("Menu")) };
            (Some(format!("tray:{i}")), tip)
        }
        Target::Window(h, _) => {
            let key = st.owner.get(&h).cloned().or_else(|| st.wins.iter().find(|w| w.hwnd == h && !w.exe.is_empty()).map(|w| w.exe.clone()));
            (key, format!("{} · {}", client.name(), tr("Open")))
        }
    };
    let icon = r.center(18.0, 18.0);
    if let Some(image) = key.and_then(|k| st.icon(&k)) {
        ui.p.image_fit(&image, icon, 1.0);
    } else {
        let label = match client {
            Client::Teams => "T",
            Client::TeamSpeak => "TS",
            Client::Zoom => "Z",
            Client::Webex => "W",
            Client::Fluxer => "F",
        };
        ui.center(label, r, 12.0, 600, ui.c.text);
    }
    let act = Act::Communication(client, target, quick);
    let s = ui.spot(r, &tip, 12.0, act.clone());
    s.alt = act;
    s.tip = Some(tip);
}

pub(super) fn call_width(st: &State, quick: bool) -> f32 {
    let count = shortcuts(st, quick).count();
    let discord = st.cfg.bar.call_controls && st.discord.is_some();
    let gap = if discord && count > 0 { 4.0 } else { 0.0 };
    gap + count as f32 * 32.0 + if discord { VOICE_WIDTH } else { 0.0 }
}

pub(super) fn draw_calls(ui: &mut Ui, mut r: Rect, quick: bool) {
    let st = ui.st;
    if let Some(call) = st.discord.filter(|_| st.cfg.bar.call_controls) {
        voice_controls(ui, r.cut_left(VOICE_WIDTH), call);
        if r.w > 0.0 {
            r.cut_left(4.0);
        }
    }
    for (client, target) in shortcuts(st, quick) {
        client_button(ui, r.cut_left(32.0), client, target, quick);
    }
}

fn mic_color(ui: &Ui) -> Color {
    if !ui.st.cfg.bar.show_mic_activity {
        ui.c.dim
    } else if ui.st.sound.inputs.iter().any(|i| i.active && i.muted) {
        ui.c.bad
    } else if ui.st.mic_active() {
        ui.c.warn
    } else {
        ui.c.dim
    }
}

pub(super) fn inputs_button(ui: &mut Ui, r: Rect, act: Act) {
    let st = ui.st;
    let name = tr("Windows microphones");
    ui.p.icon(g::MIC, r, 14.0, mic_color(ui));
    if !st.cfg.bar.show_mic_activity {
        // Leave manual device settings available without an activity readout.
        ui.spot(r, name, 12.0, act).tip = Some(name.into());
        return;
    }
    let mut apps = st.sound.inputs.iter().filter(|i| i.active).flat_map(|i| &i.apps).chain(&st.in_use.microphone).map(|a| st.app_name(a)).collect::<Vec<_>>();
    apps.sort();
    apps.dedup();
    let description = if apps.is_empty() { name.to_string() } else { format!("{name} · {}", apps.join(", ")) };
    let s = ui.spot(r, name, 12.0, act);
    s.detail = description.clone();
    s.tip = Some(description);
}

fn camera_button(ui: &mut Ui, r: Rect) {
    let apps = ui.st.in_use.camera.iter().map(|id| ui.st.app_name(id)).collect::<Vec<_>>().join(", ");
    ui.p.icon(g::CAMERA, r, 15.0, ui.c.good);
    let spot = ui.spot(r, tr("Camera in use"), 12.0, Act::Url("ms-settings:privacy-webcam".into()));
    spot.tip = Some(format!("{} · {apps} · {}", tr("Camera in use"), tr("Camera privacy settings")));
    spot.detail = apps;
}

fn activity(f: &mut Flow, st: &State) {
    let (mic, camera) = st.activity_icons();
    if mic {
        f.add(26.0, |ui, r| inputs_button(ui, r.center(26.0, 32.0), Act::Toggle(What::Quick(Quick::Inputs))));
    }
    if camera {
        f.add(26.0, |ui, r| camera_button(ui, r.center(26.0, 32.0)));
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.monitor),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::Ai => return ai_limits(f, st),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Privacy => {
            let w = call_width(st, false);
            if w > 0.0 {
                f.add(w + 12.0, |ui, r| draw_calls(ui, r.center(w, 32.0), false));
            }
            return;
        }
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            // Keep the forecast accessible when the pill has other content, without
            // showing a second temperature next to the idle readout.
            if let Some(w) = st.weather.as_ref().filter(|_| st.cfg.bar.idle_display != IdleDisplay::Weather || st.pill() != Pill::Idle) {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            activity(f, st);
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

#[derive(Default)]
struct Indicator {
    backdrop: Option<AppBackdrop>,
    mark: Option<(Rect, Color)>,
}

fn indicator_color(style: AppIndicator, mode: GlowColor, c: &Palette, sample: impl FnOnce() -> Option<Color>) -> Color {
    // Read the current palette on each repaint so a theme change reaches
    // all open apps immediately, without scanning or retinting their icons.
    if style == AppIndicator::Dots || (style == AppIndicator::Glow && mode == GlowColor::BarAccent) {
        return c.accent;
    }
    sample().map_or(c.accent, |mut color| {
        // Invert before adjusting brightness for the glass, so the glow
        // contrasts with both the icon and the bar on either theme.
        if style == AppIndicator::Glow && mode == GlowColor::Inverted {
            color = Color { r: 1.0 - color.r, g: 1.0 - color.g, b: 1.0 - color.b, a: 1.0 };
        }
        let (h, s, l) = color.hsl();
        if s < 0.06 {
            return if style == AppIndicator::Glow { Color::from_hsl(0.0, 0.0, if c.dark { l.max(0.48) } else { l.min(0.52) }) } else { c.accent };
        }
        Color::from_hsl(h, s.max(0.72), if c.dark { l.clamp(0.57, 0.68) } else { 0.42 })
    })
}

/// Use the window list for this monitor. A pin alone never lights up.
fn indicator(style: AppIndicator, c: &Palette, slot: Rect, ink: Color, windows: usize, active: bool, alert: bool) -> Indicator {
    if windows == 0 {
        return Indicator::default();
    }
    let backdrop = match style {
        AppIndicator::Glow => Some(AppBackdrop::Glow(ink.alpha(if active { 1.0 } else { 0.72 }))),
        AppIndicator::Tile => Some(AppBackdrop::Tile(ink, active)),
        _ => None,
    };
    let mark = if style == AppIndicator::Dots || style == AppIndicator::Line || active || alert || windows > 1 {
        let w = match (style, active, windows > 1) {
            (AppIndicator::Line, true, _) => 25.0,
            (AppIndicator::Line, _, true) => 18.0,
            (AppIndicator::Line, ..) => 12.0,
            (_, true, _) => 16.0,
            (_, _, true) => 9.0,
            _ if alert => 7.0,
            _ => 4.0,
        };
        let color = match (alert, style, active) {
            (true, ..) => c.warn,
            (_, AppIndicator::Dots, true) => c.accent,
            (_, AppIndicator::Dots, false) => c.faint,
            (_, _, true) => ink.mix(c.text, 0.25),
            _ => ink,
        };
        let h = if style == AppIndicator::Dots { 3.4 } else { 2.6 };
        Some((rect(slot.cx() - w / 2.0, slot.bottom() - h - 1.5, w, h), color))
    } else {
        None
    };
    Indicator { backdrop, mark }
}

pub(super) fn indicator_sample(ui: &Ui, slot: Rect) {
    let style = ui.st.cfg.bar.app_indicator;
    let icon = slot.center(20.0, 20.0).offset(0.0, -1.0);
    let example = smooth_core::color::rgb(0xf4b340);
    let ink = indicator_color(style, ui.st.cfg.bar.glow_color, &ui.c, || Some(example));
    let sample = indicator(style, &ui.c, slot, ink, 1, false, false);
    if let Some(back) = sample.backdrop {
        back.paint(ui.p, back.bounds(icon));
    }
    ui.p.fill(icon, 5.0, example);
    ui.p.icon(g::FOLDER, icon, 13.0, Color::BLACK.alpha(0.82));
    if let Some((r, col)) = sample.mark {
        ui.p.fill(r, r.h / 2.0, col);
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(APP_PAD);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, backdrop: None, magnify: true });
        let start = if st.cfg.general.win_key { Act::Toggle(What::Start) } else { Act::Shortcut(smooth_platform::keys::WindowsShortcut::Start) };
        let s = ui.spot(a, tr("Start"), 11.0, start);
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    let gap = st.pin_gap_on(ctx.monitor).map(|i| i.min(n));
    for i in 0..=n {
        if gap == Some(i) && ctx.compact_gap {
            f.add(0.0, |ui, r| ui.p.fill(r.center(3.0, 22.0), 1.5, c.accent));
        } else if gap == Some(i) {
            f.add(SLOT, |ui, r| {
                let tile = r.center(34.0, 32.0);
                ui.p.fill(tile, 10.0, c.accent.alpha(0.17));
                ui.p.stroke(tile, 10.0, 1.0, c.accent.alpha(0.72));
                ui.p.icon(g::ADD, tile, 17.0, c.accent);
            });
        }
        let Some(t) = tasks[..n].get(i) else { break };
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            let style = st.cfg.bar.app_indicator;
            let ink = indicator_color(style, st.cfg.bar.glow_color, &c, || match &draw {
                Drawn::Icon(bitmap, _) if !t.windows.is_empty() => bitmap.icon_tint(),
                _ => None,
            });
            let light = indicator(style, &c, r, ink, t.windows.len(), on, alert);
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, backdrop: light.backdrop, magnify: true });
            if let Some((r, col)) = light.mark {
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r, draw: Drawn::Dot(col), backdrop: None, magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(APP_PAD);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
fn idle_weather(st: &State) -> Option<&Weather> {
    st.weather.as_ref().filter(|_| st.cfg.bar.idle_display == IdleDisplay::Weather)
}

fn forecast_line(st: &State, weather: &Weather) -> String {
    match weather.days.iter().find(|(date, ..)| *date == st.today()) {
        Some((_, low, high, _)) => format!("↑ {}    ↓ {}", degrees(st, *high), degrees(st, *low)),
        None => format!("{} {}", tr("Feels like"), degrees(st, weather.feels)),
    }
}

pub fn animated_idle(st: &State) -> bool {
    st.cfg.bar.idle_display == IdleDisplay::Minimal && st.cfg.bar.minimal_style == MinimalStyle::Animated && st.pill() == Pill::Idle
}

fn stars(r: Rect, c: &Palette, icon_size: f32) -> [Sprite; 3] {
    // Scale the entire 27-unit group, including the distances between stars.
    let k = (icon_size * 0.70).min(18.0) / 27.0;
    let star = |index, x: f32, y: f32, w: f32, h: f32, col| Sprite {
        key: format!("sparkle:{index}"),
        r: r.center(w * k, h * k).offset((x + 0.5) * k, y * k),
        draw: Drawn::Sparkle(col, index),
        backdrop: None,
        magnify: false,
    };
    [star(0, -4.0, 1.0, 20.0, 24.0, c.accent), star(1, 7.5, -7.0, 11.0, 12.0, c.accent.mix(c.text, 0.55)), star(2, 9.0, 6.0, 8.0, 9.0, c.accent)]
}

fn minimal(ui: &mut Ui, r: Rect) {
    match ui.st.cfg.bar.minimal_style {
        MinimalStyle::Line => ui.p.fill(r.center(22.0, 3.0), 1.5, ui.c.accent),
        MinimalStyle::Animated => ui.out.sprites.extend(stars(r, &ui.c, ui.st.cfg.bar.icon_size)),
    }
}

/// Keep the title and detail on the same baselines as the pill changes content.
fn two_lines(r: Rect) -> (Rect, Rect) {
    let mut pair = r.center(r.w, 36.0);
    (pair.cut_top(19.0), pair)
}

fn idle(f: &mut Flow, st: &State) {
    let c = f.c;
    if st.cfg.bar.idle_display == IdleDisplay::Minimal {
        f.add(64.0, minimal);
        return;
    }
    // The date and weather occupy the same space so loading the forecast
    // does not jostle the neighbouring islands.
    f.add(188.0, |ui, r| {
        let Some(w) = idle_weather(st) else {
            let date = capital(&long_date(st.today()));
            let width = (ui.p.measure(&date, 13.0, 600) + 2.0).min(r.w - 24.0);
            if width + 26.0 <= r.w - 24.0 {
                let mut area = r.center(width + 26.0, r.h);
                ui.p.icon(g::CALENDAR, area.cut_left(18.0), 16.0, c.accent);
                area.cut_left(8.0);
                ui.text(&date, area, 13.0, 600, c.text);
            } else {
                ui.center(&date, r.inset(10.0, 0.0), 12.5, 600, c.text);
            }
            return;
        };
        let mut area = r.inset(10.0, 0.0);
        let button = area.cut_left(68.0);
        let temp = degrees(st, w.temp);
        let spot = ui.spot(button.center(button.w, 34.0), tr("Weather"), 16.0, Act::Toggle(What::Weather));
        spot.alt = Act::Open(What::Menu(Menu::Bar));
        spot.detail = format!("{} · {}", temp, super::widgets::sky_name(w.sky));
        spot.tip = Some(tr("Weather").into());
        let mut contents = button;
        ui.center(sky_glyph(w.sky, w.day), contents.cut_left(27.0), 19.0, 400, c.text);
        ui.center(&temp, contents, if temp.chars().count() > 3 { 14.0 } else { 17.0 }, 600, c.text);
        area.cut_left(4.0);
        ui.p.fill(area.cut_left(1.0).inset(0.0, 10.0), 0.5, c.line);
        area.cut_left(10.0);
        let (sky, forecast) = two_lines(area);
        ui.text(super::widgets::sky_name(w.sky), sky, 13.0, 600, c.text);
        ui.text(&forecast_line(st, w), forecast, 12.0, 400, c.dim);
    });
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (H - SHOT_H) / 2.0, w, SHOT_H))
}

pub fn music(ui: &mut Ui, area: Rect, controls: bool) {
    let st = ui.st;
    let Some(t) = &st.track else { return };
    if controls {
        if let Some(player) = st.pill_player() {
            playback(ui, area, player, t);
        }
        return;
    }
    let r = rect(area.x + 8.0, area.y, area.w - 22.0, area.h);
    let (title, artist) = two_lines(r);
    let title = if t.artist.is_empty() { r } else { title };
    let style = Ui::style(13.0, 600, ui.c.text, Align::Left);
    if st.cfg.look.marquee && st.look.animations && ui.p.measure(&t.title, 13.0, 600) > r.w {
        ui.out.marquee = Some((title, t.title.clone(), style));
    } else {
        ui.p.text(&t.title, title, style);
    }
    if !t.artist.is_empty() {
        ui.text(&t.artist, artist, 11.5, 400, ui.c.dim);
    }
}

/// Inline controls use the same Windows session and verified Spotify heart as
/// the app preview. The cover and live waveform stay in their original places.
fn playback(ui: &mut Ui, area: Rect, player: &smooth_platform::media::Player, t: &smooth_platform::media::Track) {
    use smooth_platform::media::{Button, Cmd};
    use smooth_platform::spotify::Song;
    let spotify = Song::is_desktop(t);
    let step = (area.w / 3.0).min(46.0);
    let mut row = area.center(step * 3.0, 32.0);
    let middle = if player.playing { (Button::Pause, g::PAUSE, tr("Pause")) } else { (Button::Play, g::PLAY, tr("Play")) };
    for (enabled, (button, glyph, label)) in [(player.can_prev, (Button::Previous, g::PREV, tr("Previous"))), (player.can_play_pause, middle), (player.can_next, (Button::Next, g::NEXT, tr("Next")))] {
        if spotify && button == Button::Previous {
            continue;
        }
        let r = row.cut_left(step).center(step.min(34.0), 32.0);
        let size = if matches!(button, Button::Play | Button::Pause) { 16.0 } else { 14.0 };
        ui.p.icon(glyph, r, size, if enabled { ui.c.text } else { ui.c.faint });
        if !enabled {
            continue;
        }
        // Release compares the label too. A skip or player switch during a
        // press must not send the click to the song that replaced it.
        let name = format!("{label} · {} · {}", t.title, t.artist);
        let s = ui.spot(r, &name, 16.0, Act::Media(Cmd::Preview(player.key, button)));
        s.tip = Some(label.into());
    }
    if spotify {
        let r = row.center(step.min(34.0), 32.0);
        if let Some(song) = Song::from_track(t) {
            super::home::like_button(ui, r, song, true);
        } else {
            // Keep the layout still while Spotify fills in the new track's artist.
            ui.p.icon(g::HEART, r, 17.0, ui.c.faint);
        }
    }
}

fn pill(f: &mut Flow, st: &State, monitor: isize) {
    let c = f.c;
    match st.pill_on(monitor) {
        Pill::Idle => idle(f, st),
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                let (name, status) = two_lines(r);
                ui.text(&title, name, 13.0, 600, c.text);
                ui.text(doing(a.phase), status, 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            const WAVE_WIDTH: f32 = 26.0;
            const END_PAD: f32 = 16.0;
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 9.0, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(2.0);
            let hover = st.controls_on(monitor);
            let width = if let Some(hover) = hover {
                hover.width - f.x - WAVE_WIDTH - END_PAD
            } else {
                let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
                // The same footprint for the song and all three buttons.
                let min = if st.cfg.home.media && smooth_platform::spotify::Song::is_desktop(t) { 94.0 } else { 62.0 };
                w.clamp(min, 210.0) + 22.0
            };
            f.add(width, |ui, r| ui.out.music = Some((r, hover.is_some())));
            f.add(WAVE_WIDTH, |ui, r| ui.out.wave = Some((r.center(WAVE_WIDTH, 20.0), music_color(st))));
            f.gap(END_PAD);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let title = if n.title.is_empty() { &n.app } else { &n.title };
            let body = n.body.lines().collect::<Vec<_>>().join(" · ");
            let detail = if body.is_empty() && title != &n.app { &n.app } else { &body };
            let w = f.sh.measure(title, 13.5, 600, None).0.max(f.sh.measure(detail, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                let mut pair = r.center(r.w, 40.0);
                ui.text(title, if detail.is_empty() { r } else { pair.cut_top(20.0) }, 13.5, 600, c.text);
                ui.text(detail, pair, 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                let (first, second) = two_lines(r);
                ui.text(title, first, 13.0, 600, c.text);
                ui.text(sub, second, 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::config::Units;

    #[test]
    fn fluxer_requires_the_native_tray_owner_and_matches_only_its_own_capture() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.tip = "Fluxer".into();
        icon.program = "FakeFluxer.exe".into();
        icon.image = Some(std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![0; 4] }));
        st.tray.push(icon);
        assert_eq!(Client::Fluxer.shortcut(&st, true), None);
        st.tray[0].program = "Fluxer.exe".into();
        assert_eq!(Client::Fluxer.shortcut(&st, true), Some(Target::Tray(0)));
        st.in_use.microphone.push("recorder.exe".into());
        assert_eq!(Client::Fluxer.shortcut(&st, false), None);
        st.in_use.microphone.push(r"C:\Apps\FLUXER.exe".into());
        assert_eq!(Client::Fluxer.shortcut(&st, false), Some(Target::Tray(0)));
        assert_eq!(call_width(&st, false), 32.0);
        st.cfg.bar.call_controls = false;
        assert_eq!(Client::Fluxer.shortcut(&st, true), None);
    }

    #[test]
    fn call_controls_are_stable_and_mic_use_alone_does_not_mean_discord() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let status = |st: &State| size(st, &sh, ctx, Island::Status);
        let idle = status(&st);
        let privacy = |st: &State| size(st, &sh, ctx, Island::Privacy);
        assert_eq!(privacy(&st), (0.0, H));
        st.sound.inputs.push(smooth_platform::audio::Input { active: true, ..Default::default() });
        assert!(st.mic_active());
        assert_eq!(privacy(&st), (0.0, H));
        assert_eq!(status(&st), (idle.0 + 26.0, H));
        st.discord = Some(smooth_platform::voice::Discord { window: 1, pid: 1, muted: false, deafened: false });
        let call = privacy(&st);
        assert_eq!(call, (VOICE_WIDTH + 12.0, H));
        st.discord.as_mut().unwrap().muted = true;
        st.discord.as_mut().unwrap().deafened = true;
        assert_eq!(privacy(&st), call);
        st.sound.inputs[0].active = false;
        assert_eq!(privacy(&st), call);
        assert_eq!(status(&st), idle);
        st.in_use.camera.push("Camera".into());
        assert_eq!(st.activity_icons(), (false, true));
        assert_eq!(status(&st), (idle.0 + 26.0, H));
        st.sound.inputs[0].active = true;
        assert_eq!(st.activity_icons(), (true, true));
        assert_eq!(status(&st), (idle.0 + 52.0, H));
        st.cfg.bar.show_camera_activity = false;
        assert_eq!(st.activity_icons(), (true, false));
        st.cfg.bar.show_mic_activity = false;
        assert_eq!(status(&st), idle);
        assert_eq!(privacy(&st), call);
        st.cfg.bar.call_controls = false;
        st.cfg.bar.show_camera_activity = true;
        assert_eq!(privacy(&st), (0.0, H));
        assert_eq!(st.activity_icons(), (false, true));
        assert_eq!(status(&st), (idle.0 + 26.0, H));
    }

    #[test]
    fn only_a_live_notification_is_taller_than_the_row() {
        use std::time::{Duration, Instant};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let check = |st: &State, expected| {
            assert_eq!(st.pill(), expected);
            for &i in Island::ALL {
                let h = if i == Island::Pill && expected == Pill::Toast { 62.0 } else { H };
                assert_eq!(size(st, &sh, ctx, i).1, h, "{i:?}");
            }
        };
        let until = Instant::now() + Duration::from_secs(60);
        check(&st, Pill::Idle);
        st.timer = Some(Timer { total: 60, ends: until, paused: None, focus: true });
        check(&st, Pill::Timer);
        let note = smooth_platform::notify::Note { id: 1, app: "Mail".into(), aumid: String::new(), title: "Sender".into(), body: "A long message\r\n".repeat(10), at: 0, face: None, link: None };
        st.toast = Some(Toast { note, until, to: To::Sender });
        check(&st, Pill::Toast);
        st.volume_until = Some(until);
        check(&st, Pill::Volume);
        st.volume_until = None;
        st.timer = None;
        st.toast.as_mut().unwrap().until = Instant::now();
        check(&st, Pill::Idle);
    }

    #[test]
    fn pill_text_has_equal_vertical_margins_and_separate_lines() {
        let area = rect(12.0, 8.0, 168.0, H);
        let (first, second) = two_lines(area);
        assert!(first.y > area.y && first.bottom() <= second.y && second.bottom() < area.bottom());
        assert_eq!(first.y - area.y, area.bottom() - second.bottom());
    }

    #[test]
    fn indicators_distinguish_pins_running_apps_and_attention() {
        let slot = rect(5.0, 0.0, SLOT, H);
        for dark in [true, false] {
            let c = Palette::new(dark, smooth_core::color::rgb(0x5080ff), 0.6);
            for &style in AppIndicator::ALL {
                let state = |n, active, alert| indicator(style, &c, slot, c.accent, n, active, alert);
                let pin = state(0, false, true);
                assert!(pin.mark.is_none() && pin.backdrop.is_none());
                let running = state(1, false, false);
                assert!(running.mark.is_some() || running.backdrop.is_some());
                let focused = state(1, true, false).mark.unwrap();
                let group = state(2, false, false).mark.unwrap();
                assert!(focused.0.w > group.0.w);
                assert_eq!(state(1, false, true).mark.unwrap().1, c.warn);
                assert_eq!(focused.0.cx(), slot.cx());
                assert!(focused.0.bottom() < slot.bottom());
                assert_eq!(running.backdrop.is_some(), matches!(style, AppIndicator::Glow | AppIndicator::Tile));
            }
        }
    }

    #[test]
    fn line_never_paints_a_backdrop() {
        let slot = rect(5.0, 0.0, SLOT, H);
        for dark in [true, false] {
            let c = Palette::new(dark, smooth_core::color::rgb(0x5080ff), 0.6);
            for windows in 0..=2 {
                for active in [false, true] {
                    for alert in [false, true] {
                        let line = indicator(AppIndicator::Line, &c, slot, c.accent, windows, active, alert);
                        assert!(line.backdrop.is_none());
                        assert_eq!(line.mark.is_some(), windows > 0);
                    }
                }
            }
        }
    }

    #[test]
    fn bar_glow_follows_the_palette_without_sampling_the_icon() {
        use smooth_core::color::rgb;
        for dark in [false, true] {
            for accent in [rgb(0xe47550), rgb(0x6291ff)] {
                let c = Palette::new(dark, accent, 0.6);
                let ink = indicator_color(AppIndicator::Glow, GlowColor::BarAccent, &c, || panic!("unexpected icon access"));
                assert_eq!(ink, c.accent);
                let icon = indicator_color(AppIndicator::Glow, GlowColor::Icon, &c, || Some(rgb(0x24c378)));
                assert!(icon.g > icon.r && icon.g > icon.b);
            }
        }
    }

    #[test]
    fn glow_inverts_the_icon_hue_and_keeps_the_other_styles_unchanged() {
        use smooth_core::color::rgb;
        let c = Palette::new(true, rgb(0x5080ff), 0.6);
        let glow = |tint, active| {
            let ink = indicator_color(AppIndicator::Glow, GlowColor::Inverted, &c, || tint);
            let back = indicator(AppIndicator::Glow, &c, rect(0.0, 0.0, SLOT, H), ink, 1, active, false).backdrop;
            let Some(AppBackdrop::Glow(color)) = back else { panic!("missing glow") };
            color
        };
        let cyan = glow(Some(rgb(0xff1410)), false);
        assert!(cyan.r < cyan.b && cyan.r < cyan.g);
        assert!(cyan.a < glow(Some(rgb(0xff1410)), true).a);
        let blue = rgb(0x167aff);
        let orange = glow(Some(blue), false);
        assert!(orange.r > orange.g && orange.g > orange.b);
        assert!(((orange.hsl().0 - blue.hsl().0).abs() - 180.0).abs() < 0.01);
        let neutral = glow(Some(Color::BLACK), true);
        assert_eq!(neutral, Color::WHITE);
        assert!(glow(Some(Color::WHITE), true).luminance() < neutral.luminance());
        let ink = indicator_color(AppIndicator::Line, GlowColor::Inverted, &c, || Some(blue));
        let (_, line) = indicator(AppIndicator::Line, &c, rect(0.0, 0.0, SLOT, H), ink, 1, false, false).mark.unwrap();
        assert!(line.b > line.r);
        assert_eq!(glow(None, true), c.accent);
    }

    #[test]
    fn border_presets_keep_the_original_rim_and_scale_in_both_themes() {
        for dark in [true, false] {
            let c = Palette::new(dark, smooth_core::color::rgb(0x5080ff), 0.6);
            assert_eq!(pill_rim(&c, PillBorder::Classic, BorderStrength::Normal), Some(Rim::classic(&c)));
            assert!(pill_rim(&c, PillBorder::Gleam, BorderStrength::Normal).unwrap().mirror);
            assert!(!pill_rim(&c, PillBorder::Pearl, BorderStrength::Normal).unwrap().mirror);
            for &kind in PillBorder::ALL {
                let edge = |v| pill_rim(&c, kind, v);
                if kind == PillBorder::Off {
                    assert!(BorderStrength::ALL.iter().all(|v| edge(*v).is_none()));
                    continue;
                }
                let [soft, normal, bright] = [BorderStrength::Subtle, BorderStrength::Normal, BorderStrength::Bright].map(|v| edge(v).unwrap());
                assert!(soft.from.a < normal.from.a && normal.from.a < bright.from.a);
                assert!(soft.to.a < normal.to.a && normal.to.a < bright.to.a);
                assert!(bright.from.a <= 1.0 && bright.to.a <= 1.0);
            }
        }
    }

    #[test]
    fn minimal_styles_keep_the_home_button_and_yield_to_activity() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        st.cfg.bar.idle_display = IdleDisplay::Minimal;
        for &style in MinimalStyle::ALL {
            st.cfg.bar.minimal_style = style;
            assert_eq!(size(&st, &sh, ctx, Island::Pill), (64.0, H));
            assert!(matches!(whole(&st, Island::Pill, ctx.monitor), Some((_, Act::Toggle(What::Home)))));
            assert_eq!(animated_idle(&st), style == MinimalStyle::Animated);
        }
        st.cfg.bar.minimal_style = MinimalStyle::Animated;
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(3));
        assert!(!animated_idle(&st));
        st.volume_until = None;
        assert!(animated_idle(&st));
        for mode in [IdleDisplay::Weather, IdleDisplay::Date] {
            st.cfg.bar.idle_display = mode;
            assert!(!animated_idle(&st));
        }
    }

    #[test]
    fn the_whole_idle_symbol_stays_smaller_than_an_app_icon() {
        use smooth_core::config::Bar;
        let c = Palette::new(true, smooth_core::color::rgb(0x5080ff), 0.6);
        let r = rect(0.0, 0.0, 64.0, H);
        for size in [Bar::ICON_SIZE_MIN, 20.0, 26.0, Bar::ICON_SIZE_MAX] {
            let limit = (size * 0.70).min(18.0) + 0.01;
            for s in stars(r, &c, size) {
                assert!(s.r.x >= r.cx() - limit / 2.0 && s.r.right() <= r.cx() + limit / 2.0);
                assert!(s.r.y >= r.cy() - limit / 2.0 && s.r.bottom() <= r.cy() + limit / 2.0);
                assert!(!s.magnify);
            }
        }
    }

    #[test]
    fn sparkles_fit_compact_layouts_and_loop_without_a_jump() {
        let c = Palette::new(true, smooth_core::color::rgb(0x5080ff), 0.6);
        let mut previous = 0.0;
        for s in stars(rect(0.0, 0.0, COMPACT, H), &c, 26.0) {
            assert!(s.r.x > 0.0 && s.r.y > 0.0 && s.r.right() < COMPACT && s.r.bottom() < H);
            let Drawn::Sparkle(_, order) = s.draw else { panic!() };
            let frames = smooth_compose::parts::sparkle_frames(order);
            assert_eq!(frames[0], (0.0, 1.0, 1.0));
            assert_eq!(frames[4], (1.0, 1.0, 1.0));
            assert!(frames.windows(2).all(|pair| pair[0].0 < pair[1].0));
            assert!(frames[2].0 > previous && frames[2].1 < 1.0 && frames[2].2 > 0.0);
            previous = frames[2].0;
        }
    }

    #[test]
    fn idle_forecast_respects_units_and_uses_todays_range_only() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.now = Date::new(2026, 12, 26).at(12 * 60);
        let day = st.today();
        assert_eq!(st.pill(), Pill::Idle);
        assert!(idle_weather(&st).is_none());
        assert_eq!(detail(&st, Island::Pill), capital(&long_date(day)));
        st.weather = Some(Weather {
            temp: 10.0,
            feels: 5.0,
            sky: Sky::Cloudy,
            day: true,
            wind: 4.0,
            humidity: 60.0,
            hours: vec![],
            days: vec![(day.add(-1), 2.0, 5.0, Sky::Clear), (day, -5.0, 15.0, Sky::Cloudy)],
        });
        assert_eq!(forecast_line(&st, idle_weather(&st).unwrap()), "↑ 15°    ↓ -5°");
        st.cfg.weather.units = Units::Fahrenheit;
        assert_eq!(forecast_line(&st, idle_weather(&st).unwrap()), "↑ 59°    ↓ 23°");
        st.now = day.add(1).at(1);
        assert_eq!(forecast_line(&st, idle_weather(&st).unwrap()), format!("{} 41°", tr("Feels like")));
        st.cfg.bar.idle_display = IdleDisplay::Date;
        assert!(idle_weather(&st).is_none());
        assert_eq!(detail(&st, Island::Pill), capital(&long_date(st.today())));
        st.cfg.bar.idle_display = IdleDisplay::Minimal;
        assert!(detail(&st, Island::Pill).is_empty());
    }

    #[test]
    fn idle_weather_updates_in_place_and_yields_to_volume() {
        use crate::views::{topic, topics};
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let sh = smooth_compose::Gfx::fonts().unwrap();
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let fallback = size(&st, &sh, ctx, Island::Pill);
        st.weather = Some(Weather { temp: -12.0, feels: -14.0, sky: Sky::Snow, day: false, wind: 4.0, humidity: 60.0, hours: vec![], days: vec![] });
        assert_eq!(size(&st, &sh, ctx, Island::Pill), fallback);
        for view in [What::Island(Island::Pill), What::Home] {
            assert_ne!(topics(&view) & topic::WEATHER, 0);
        }
        let idle_status = size(&st, &sh, ctx, Island::Status);
        st.volume_until = Some(std::time::Instant::now() + std::time::Duration::from_secs(5));
        assert_eq!(st.pill(), Pill::Volume);
        assert!(size(&st, &sh, ctx, Island::Status).0 > idle_status.0);
        st.volume_until = None;
        assert_eq!(st.pill(), Pill::Idle);
        assert_eq!(size(&st, &sh, ctx, Island::Status), idle_status);
    }

    #[test]
    fn device_and_call_targets_are_separate_even_with_concurrent_apps() {
        use smooth_platform::{voice, wins};
        use windows::Win32::System::WinRT::*;
        let _guard = crate::GRAPHICS_TEST.lock().unwrap();
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let show = |st: &State, which, compact| {
            let w = if compact { COMPACT } else { size(st, &gfx.shared, ctx, which).0 };
            let mut spots = vec![];
            gfx.offscreen(w as u32, H as u32, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui, which);
                spots = ui.out.spots;
            })
            .unwrap();
            assert!(spots.iter().all(|s| s.r.x >= 0.0 && s.r.right() <= w));
            assert!(spots.windows(2).all(|a| a[0].r.right() <= a[1].r.x));
            spots
        };
        st.in_use.microphone.extend(["ms-teams.exe".into(), "Teamspeak.exe".into()]);
        st.in_use.camera.push("Camera.exe".into());
        st.discord = Some(voice::Discord { window: 1, pid: 1, muted: false, deafened: true });
        for (hwnd, exe) in [(2, "ms-teams.exe"), (3, "TeamSpeak.exe")] {
            st.wins.push(wins::Win { hwnd, pid: 42, exe: exe.into(), aumid: String::new(), title: String::new(), minimized: true, monitor: 0 });
        }
        let devices = show(&st, Island::Status, false);
        assert!(matches!(devices[0].act, Act::Toggle(What::Quick(Quick::Inputs))));
        assert!(matches!(&devices[1].act, Act::Url(u) if u == "ms-settings:privacy-webcam"));
        assert!(matches!(devices[2].act, Act::Toggle(What::Quick(Quick::Main))));
        let controls = show(&st, Island::Privacy, false);
        assert_eq!(controls.len(), 5);
        assert!(matches!(controls[0].act, Act::ShowDiscord));
        assert!(matches!(controls[1].act, Act::Voice(_, voice::Button::Mic)));
        assert!(matches!(controls[2].act, Act::Voice(_, voice::Button::Deafen)));
        assert!(matches!(controls[3].act, Act::Communication(Client::Teams, Target::Window(2, 42), false)));
        assert!(matches!(controls[4].act, Act::Communication(Client::TeamSpeak, Target::Window(3, 42), false)));
        assert!(matches!(show(&st, Island::Privacy, true)[0].act, Act::Toggle(What::Quick(Quick::Main))));
        assert!(show(&st, Island::Status, true)[0].detail.contains(tr("Camera in use")));
        st.cfg.bar.show_camera_activity = false;
        st.cfg.bar.show_mic_activity = false;
        assert_eq!(show(&st, Island::Privacy, false).len(), 5);
        assert_eq!(show(&st, Island::Status, false).len(), devices.len() - 2);
        assert!(show(&st, Island::Status, true)[0].detail.is_empty());
    }

    #[test]
    fn ai_rings_have_separate_hover_targets_and_respect_account_and_limit_choices() {
        use smooth_core::config::{Number, Seat};
        use smooth_core::usage::{Plan, Window};
        use windows::Win32::System::WinRT::*;
        let _guard = crate::GRAPHICS_TEST.lock().unwrap();
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { compact_gap: false, apps: 0, monitor: 0, w: 1920.0, h: 1080.0 };
        let show = |st: &State| {
            let (w, h) = size(st, &gfx.shared, ctx, Island::Ai);
            assert_eq!(h, H);
            let mut spots = vec![];
            gfx.offscreen(w as u32, h as u32, 1.0, |p| {
                let mut ui = Ui::new(p, st, ctx);
                draw(&mut ui, Island::Ai);
                spots = ui.out.spots;
            })
            .unwrap();
            assert!(spots.iter().all(|s| matches!(s.act, Act::Toggle(What::Widget(Island::Ai))) && matches!(s.alt, Act::Open(What::Menu(Menu::Bar)))));
            assert!(spots.windows(2).all(|a| a[0].r.right() == a[1].r.x));
            assert_eq!(spots.last().unwrap().r.right(), w);
            spots
        };
        assert_eq!(show(&st)[0].label, tr("AI limits"));
        let win = |used, length, resets_at| Window { label: String::new(), used, resets_at, length };
        for name in ["Claude", "Codex", "ChatGPT", "Custom"] {
            let windows = vec![win(24.0, 18000, 0), win(63.0, 604800, utc(&st) + 7200)];
            st.accounts.push(Plan { id: name.into(), name: name.into(), maker: name.into(), windows, ..Default::default() });
        }
        st.apps.push(smooth_platform::apps::App { id: "local-app".into(), name: "Codex".into(), ..Default::default() });
        let shown = show(&st);
        assert_eq!(shown.len(), 3);
        assert!(st.wanted.borrow().contains("local-app"));
        assert!(shown[0].tip.as_ref().unwrap().starts_with("Claude · Week · 37% left · resets in "));
        assert_eq!(shown[1].label, "Codex");
        assert_eq!(shown[2].label, "ChatGPT");
        st.cfg.ai.accounts.insert("Custom".into(), Seat::Bar);
        assert_eq!(show(&st).len(), 4);
        st.cfg.ai.accounts.insert("Claude".into(), Seat::Hidden);
        st.cfg.ai.accounts.insert("ChatGPT".into(), Seat::Panel);
        st.cfg.ai.number = Number::Session;
        st.cfg.ai.count = Count::Used;
        let shown = show(&st);
        assert_eq!(shown.len(), 2);
        assert_eq!(shown[0].tip.as_deref(), Some("Codex · Session · 24% used"));
        assert_eq!(shown[1].label, "Custom");
        st.accounts[1].windows[0].resets_at = 1;
        assert_eq!(show(&st)[0].detail, "Session · 0% used · just reset");
        for detail in [Detail::Numbers, Detail::Names] {
            st.cfg.ai.detail = detail;
            assert_eq!(show(&st).len(), 2);
        }
    }

    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop, 0), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}
