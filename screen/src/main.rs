//! OpenU60 touchscreen UI for the ZTE U60 Pro.
//!
//!   openu60-screen watch   stays in the background next to the stock UI; three quick presses
//!                          of the power key (or a request from the phone app) open our UI.
//!   openu60-screen run     takes the screen now and gives it back to the stock UI on exit
//!
//! The stock UI is only stopped through its init script (never disabled: it is part of the
//! boot sync barrier) and always restarted afterwards.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use openu60_screen::gfx::{palette, Align, Canvas, FontId, Fonts, Rgba};
use openu60_screen::i18n::{self, tr, tr_args, Lang};
use openu60_screen::model::Status;
use openu60_screen::pages::{Action, Hits};
use openu60_screen::settings::{self, Settings, HOME};
use openu60_screen::t9::{T9Field, T9Mode, T9State};
use openu60_screen::ui::navigation::{Detail, Intent};
use openu60_screen::ui::theme;
use openu60_screen::{actions, data, display, input, pages, ui, wallpaper};
use tiny_skia::{Pixmap, PixmapPaint, Transform};

const STOCK_INIT: &str = "/etc/init.d/zte_topsw_devui";
const WATCH_LOCK: &str = "/tmp/openu60-screen-watch.lock";
/// Created by zte-agent when the phone app asks to open the screen.
const OPEN_REQUEST: &str = "/tmp/openu60-screen-open";
/// Three short presses of the power key, each within this gap of the previous one, switch
/// between the stock UI and ours. A single press sleeps/wakes our screen once it is clear no
/// second press follows; a hold of `MENU_MS` opens the power menu.
const PRESS_GAP_MS: u128 = 600;
const SHORT_PRESS_MS: u64 = 800;
const MENU_MS: u64 = 2000;

/// Counts quick power-key presses.
struct Presses {
    times: Vec<Instant>,
}

impl Presses {
    /// Records a short press; true when it completes a triple press.
    fn push(&mut self) -> bool {
        let now = Instant::now();
        if self.times.last().map(|t| now.duration_since(*t).as_millis() > PRESS_GAP_MS).unwrap_or(false) {
            self.times.clear();
        }
        self.times.push(now);
        if self.times.len() >= 3 {
            self.times.clear();
            return true;
        }
        false
    }

    fn has_pending(&self) -> bool {
        !self.times.is_empty()
    }

    /// A lone press whose follow-up window has passed (taken once).
    fn settled_single(&mut self) -> bool {
        match self.times.last() {
            Some(t) if t.elapsed().as_millis() > PRESS_GAP_MS => {
                let single = self.times.len() == 1;
                self.times.clear();
                single
            }
            _ => false,
        }
    }
}
const ANIM_MS: f32 = 220.0;

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn log(msg: impl AsRef<str>) {
    eprintln!("[screen] {}", msg.as_ref());
}

fn stock_pid() -> Option<i32> {
    let out = Command::new("pidof").arg("zte_topsw_devui").output().ok()?;
    String::from_utf8_lossy(&out.stdout).split_whitespace().next()?.parse().ok()
}

/// Stops the stock UI quickly: procd is told to stop the service (so it will not respawn it)
/// and the process, which takes ~6 s to exit by itself, is then killed.
fn stop_stock() -> bool {
    let pid = stock_pid();
    let child = Command::new(STOCK_INIT).arg("stop").spawn();
    // Give procd a moment to mark the service stopped (so it does not respawn), then end the
    // process instead of waiting out its slow shutdown.
    std::thread::sleep(Duration::from_millis(120));
    for _ in 0..60 {
        let alive = pid.map(|p| std::path::Path::new(&format!("/proc/{p}")).exists()).unwrap_or(false);
        if !alive {
            break;
        }
        if let Some(p) = pid {
            unsafe { libc::kill(p, libc::SIGKILL); }
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    if let Ok(mut c) = child {
        std::thread::spawn(move || { let _ = c.wait(); });
    }
    stock_pid().is_none() || pid.is_none()
}

fn start_stock() {
    if stock_pid().is_none() {
        let _ = Command::new(STOCK_INIT).arg("start").status();
    }
}

fn uptime_secs() -> f64 {
    std::fs::read_to_string("/proc/uptime").ok().and_then(|s| s.split_whitespace().next()?.parse().ok()).unwrap_or(0.0)
}

// ---------- watch mode ----------

fn watch() {
    let lock = std::fs::OpenOptions::new().create(true).write(true).open(WATCH_LOCK).expect("lock file");
    use std::os::unix::io::AsRawFd;
    if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        log("another watcher is running");
        return;
    }
    let (tx, rx) = mpsc::channel();
    {
        let tx = tx.clone();
        std::thread::spawn(move || input::power(tx));
    }
    // The phone app's "open on the router screen" request arrives as a file.
    std::thread::spawn(move || loop {
        if std::path::Path::new(OPEN_REQUEST).exists() {
            let _ = std::fs::remove_file(OPEN_REQUEST);
            let _ = tx.send(input::Event::Power(u64::MAX));
        }
        std::thread::sleep(Duration::from_millis(700));
    });
    log("watching the power key (press three times to open)");
    let exe = std::env::current_exe().unwrap_or_else(|_| format!("{HOME}/openu60-screen").into());
    let mut failures: Vec<Instant> = Vec::new();
    let mut presses = Presses { times: Vec::new() };
    loop {
        let Ok(input::Event::Power(ms)) = rx.recv() else { continue };
        if std::path::Path::new(&format!("{HOME}/disabled")).exists() {
            continue;
        }
        // u64::MAX marks a request from the app; otherwise wait for the third quick press.
        let open = ms == u64::MAX || (ms < SHORT_PRESS_MS && presses.push());
        if !open || uptime_secs() < 60.0 || stock_pid().is_none() {
            continue;
        }
        failures.retain(|t| t.elapsed() < Duration::from_secs(120));
        if failures.len() >= 2 {
            log("crashed twice recently; staying on the stock UI");
            continue;
        }
        log("opening OpenU60 screen");
        let started = Instant::now();
        let status = Command::new(&exe).arg("run").status();
        let ok = matches!(&status, Ok(s) if s.success());
        if !ok && started.elapsed() < Duration::from_secs(30) {
            failures.push(Instant::now());
        }
        log(format!("screen exited ({status:?}); back to the stock UI"));
        start_stock();
        while rx.try_recv().is_ok() {}
        let _ = std::fs::remove_file(OPEN_REQUEST);
    }
}

// ---------- run mode ----------

#[derive(Clone, Copy, PartialEq, Debug)]
enum View {
    LanguageSetup,
    Cover,
    Panel,
}

#[derive(PartialEq)]
enum Menu {
    None,
    Power,
}

/// Slide between two rendered frames.
struct Anim {
    from: Pixmap,
    to: Pixmap,
    start: Instant,
    /// Unit direction the "from" frame leaves in: (-1,0) left, (1,0) right, (0,-1) up, (0,1) down.
    dir: (f32, f32),
    /// Where "from" starts, as a fraction of the screen (lets a drag continue smoothly).
    offset: f32,
}

struct App<'f> {
    fonts: &'f Fonts,
    wall: Pixmap,
    wall_key: (String, Option<SystemTime>),
    status: Arc<Mutex<Status>>,
    cached_status: Status,
    cached_gen: u64,
    settings: Settings,
    settings_mtime: Option<SystemTime>,
    lang: Lang,
    lang_configured: bool,
    pending_lang: Lang,
    lang_mtime: Option<SystemTime>,
    view: View,
    menu: Menu,
    awake: bool,
    last_input: Instant,
    lang_hits: Hits,
    cover_hits: Vec<(Intent, [f32; 4])>,
    overlay_hits: Hits,
    menu_hits: Vec<(u8, [f32; 4])>,
    touch_start: Option<(f32, f32, Instant)>,
    drag: (f32, f32),
    anim: Option<Anim>,
    last_call: bool,
    last_usb_prompt: Option<Instant>,
    last_unread: u32,
    presses: Presses,
    panel: ui::Panel,
    exit: Option<&'static str>,
}

fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

impl<'f> App<'f> {
    fn sync_status(&mut self) {
        let g = data::STATUS_GEN.load(Ordering::Relaxed);
        if g != self.cached_gen {
            let mut s = self.status.lock().unwrap().clone();
            s.speed_bytes = self.settings.speed_bytes;
            s.battery_pct = self.settings.battery_pct;
            s.lang = self.lang;
            self.cached_status = s;
            self.cached_gen = g;
        }
    }

    fn take_status(&mut self) -> Status {
        self.sync_status();
        std::mem::take(&mut self.cached_status)
    }

    /// Draws one screen (no overlays). Records the hit boxes when it is the visible one.
    fn render(&mut self, view: View, s: &Status, record: bool) -> Canvas<'f> {
        let mut c = Canvas::new(self.fonts);
        match view {
            View::LanguageSetup => {
                c.pm.draw_pixmap(0, 0, self.wall.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
                let hits = pages::language::draw_setup(&mut c, self.pending_lang);
                if record {
                    self.lang_hits = hits;
                }
            }
            View::Cover => {
                let out = ui::screens::cover::draw(&mut c, s);
                if record {
                    self.cover_hits = out.hits;
                }
            }
            View::Panel => {
                self.panel.draw(&mut c, s, &self.settings);
            }
        }
        c
    }

    fn frame(&mut self) -> Canvas<'f> {
        let s = self.take_status();
        // A running slide animation composites two cached frames.
        if let Some(a) = &self.anim {
            let t = (a.start.elapsed().as_secs_f32() * 1000.0 / ANIM_MS).min(1.0);
            let k = a.offset + (1.0 - a.offset) * ease(t);
            let mut c = Canvas::new(self.fonts);
            let (dx, dy) = (a.dir.0 * 320.0 * k, a.dir.1 * 480.0 * k);
            c.pm.draw_pixmap(dx.round() as i32, dy.round() as i32, a.from.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            let (tx, ty) = (dx - a.dir.0 * 320.0, dy - a.dir.1 * 480.0);
            c.pm.draw_pixmap(tx.round() as i32, ty.round() as i32, a.to.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            if t >= 1.0 {
                self.anim = None;
            }
            self.cached_status = s;
            return c;
        }
        let mut c = self.render(self.view, &s, true);
        // Finger-following vertical drag between Cover and Material Panel.
        let (_, ddy) = self.drag;
        if self.touch_start.is_some() && s.call.is_none() && self.view == View::Cover && ddy < -4.0 {
            let n = self.render(View::Panel, &s, false);
            let mut out = Canvas::new(self.fonts);
            let dy = ddy.round() as i32;
            out.pm.draw_pixmap(0, dy, c.pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            out.pm.draw_pixmap(0, dy + 480, n.pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
            c = out;
        }
        self.overlay_hits.clear();
        if let Some(call) = &s.call {
            self.overlay_hits = pages::call::draw(&mut c, call, s.lang);
        } else if s.usb_prompt.is_some_and(|t| t.elapsed() < pages::usb::PROMPT_FOR) {
            self.overlay_hits = pages::usb::draw(&mut c, &s);
        }
        if let Some((text, at)) = &s.toast {
            if at.elapsed() < Duration::from_secs(4) {
                let tw = (c.fonts.measure(FontId::Sans, text, 12.0) + 32.0).min(300.0);
                let tx = 160.0 - tw / 2.0;
                c.rrect(tx, 396.0, tw, 34.0, theme::shape::FULL, theme::color::SURFACE_HIGH);
                c.stroke_path(&openu60_screen::gfx::rounded_rect(tx + 0.5, 396.5, tw - 1.0, 33.0, theme::shape::FULL), theme::color::OUTLINE_VARIANT, 1.0);
                let fit = ui::components::ellipsize(&c, FontId::Sans, text, 12.0, tw - 24.0);
                c.text(FontId::Sans, &fit, 160.0, 417.0, 12.0, theme::color::ON_SURFACE, Align::Center);
            }
        }
        if self.menu == Menu::Power {
            self.draw_power_menu(&mut c);
        }
        if !s.live {
            c.text(FontId::Sans, tr(s.lang, "common.connecting"), 160.0, 476.0, 10.0, theme::color::ON_SURFACE_VARIANT, Align::Center);
        }
        self.cached_status = s;
        c
    }

    fn draw_power_menu(&mut self, c: &mut Canvas) {
        c.rect(0.0, 0.0, 320.0, 480.0, Rgba(6, 8, 12, 196));
        let (x, y, w) = (36.0, 148.0, 248.0);
        c.rrect(x, y, w, 192.0, theme::shape::EXTRA_LARGE, theme::color::SURFACE_HIGH);
        c.stroke_path(&openu60_screen::gfx::rounded_rect(x + 0.5, y + 0.5, w - 1.0, 191.0, theme::shape::EXTRA_LARGE), theme::color::OUTLINE_VARIANT, 1.0);
        self.menu_hits.clear();
        let items: [(u8, &str, Rgba, Rgba); 3] = [
            (3, tr(self.lang, "power.shutdown"), theme::color::ERROR_CONTAINER, theme::color::ON_ERROR_CONTAINER),
            (2, tr(self.lang, "power.reboot"), theme::color::SECONDARY_CONTAINER, theme::color::ON_SECONDARY_CONTAINER),
            (0, tr(self.lang, "power.cancel"), theme::color::SURFACE_CONTAINER, theme::color::ON_SURFACE_VARIANT),
        ];
        for (i, (id, label, fill, fg)) in items.iter().enumerate() {
            let by = y + 14.0 + i as f32 * 56.0;
            c.rrect(x + 14.0, by, w - 28.0, 46.0, theme::shape::LARGE, *fill);
            c.text(FontId::Sans, label, 160.0, by + 28.0, 15.0, *fg, Align::Center);
            self.menu_hits.push((*id, [x + 14.0, by, w - 28.0, 46.0]));
        }
    }

    /// Starts a slide from the previous view to the current one.
    fn slide(&mut self, prev: View, dir: (f32, f32), offset: f32) {
        let s = self.take_status();
        let from = self.render(prev, &s, false).pm;
        let to = self.render(self.view, &s, true).pm;
        self.cached_status = s;
        self.anim = Some(Anim { from, to, start: Instant::now(), dir, offset: offset.clamp(0.0, 0.95) });
    }

    fn refresh_wallpaper(&mut self) {
        let custom = format!("{HOME}/wallpaper.png");
        let key = (self.settings.theme.clone(), settings::mtime(&custom));
        if key != self.wall_key {
            self.wall = wallpaper::for_theme(&self.settings.theme, &custom);
            self.wall_key = key;
        }
    }

    fn reload_settings(&mut self) {
        let m = settings::mtime(&settings::path());
        if m != self.settings_mtime {
            self.settings_mtime = m;
            self.settings = settings::load();
            self.cached_gen = 0;
            if self.awake {
                display::set_backlight(self.settings.brightness);
            }
        }
        let lm = settings::mtime(&i18n::state_path().to_string_lossy());
        if lm != self.lang_mtime {
            self.lang_mtime = lm;
            let (lang, configured) = i18n::load_state();
            self.lang = lang;
            self.lang_configured = configured;
            self.cached_gen = 0;
            if configured && self.view == View::LanguageSetup {
                self.view = View::Cover;
            }
        }
        self.refresh_wallpaper();
    }

    fn save_settings(&mut self) {
        settings::save(&self.settings);
        self.settings_mtime = settings::mtime(&settings::path());
        self.refresh_wallpaper();
    }

    fn wake(&mut self) {
        self.awake = true;
        data::AWAKE.store(true, std::sync::atomic::Ordering::Relaxed);
        data::REFRESH.store(true, std::sync::atomic::Ordering::SeqCst);
        if self.settings.wake_cover && self.lang_configured {
            self.view = View::Cover;
        }
        self.menu = Menu::None;
        self.last_input = Instant::now();
    }

    fn sleep(&mut self) {
        self.awake = false;
        data::AWAKE.store(false, std::sync::atomic::Ordering::Relaxed);
        self.menu = Menu::None;
        self.anim = None;
    }

    fn tap(&mut self, x: f32, y: f32) {
        let inside = |r: &[f32; 4]| x >= r[0] && x <= r[0] + r[2] && y >= r[1] && y <= r[1] + r[3];
        if self.menu == Menu::Power {
            let id = self.menu_hits.iter().find(|(_, r)| inside(r)).map(|(i, _)| *i);
            self.menu = Menu::None;
            match id {
                Some(2) => self.exit = Some("reboot"),
                Some(3) => self.exit = Some("poweroff"),
                _ => {}
            }
            return;
        }
        if let Some(a) = self.overlay_hits.iter().find(|(_, r)| inside(r)).map(|(a, _)| a.clone()) {
            actions::run(a, self.status.clone());
            return;
        }
        if self.status.lock().unwrap().call.is_some() {
            return; // an overlay covers everything else
        }
        match self.view {
            View::LanguageSetup => {
                let Some(action) = self.lang_hits.iter().find(|(_, r)| inside(r)).map(|(a, _)| a.clone()) else { return };
                self.act(action);
            }
            View::Cover => {
                if let Some(intent) = self.cover_hits.iter().rev().find(|(_, r)| inside(r)).map(|(i, _)| i.clone()) {
                    match intent {
                        Intent::Act(a) => actions::run(a, self.status.clone()),
                        Intent::Detail(d) => {
                            if d == Detail::Sms {
                                data::SMS_REFRESH.store(true, Ordering::Relaxed);
                            }
                            let prev = self.view;
                            self.panel.go(d.parent(), Some(d));
                            self.view = View::Panel;
                            self.slide(prev, (0.0, -1.0), 0.0);
                        }
                        Intent::Tab(t) => {
                            let prev = self.view;
                            self.panel.go(t, None);
                            self.view = View::Panel;
                            self.slide(prev, (0.0, -1.0), 0.0);
                        }
                        _ => {}
                    }
                }
            }
            View::Panel => {}
        }
    }

    fn act(&mut self, action: Action) {
        let prev = self.view;
        match action {
            Action::SelectLang(l) => {
                self.pending_lang = l;
            }
            Action::ConfirmLang(l) => {
                i18n::save(l);
                self.lang = l;
                self.pending_lang = l;
                self.lang_configured = true;
                self.lang_mtime = settings::mtime(&i18n::state_path().to_string_lossy());
                self.status.lock().unwrap().lang = l;
                self.view = View::Cover;
                self.slide(prev, (0.0, -1.0), 0.0);
            }
            Action::SetLang(l) => {
                i18n::save(l);
                self.lang = l;
                self.pending_lang = l;
                self.lang_configured = true;
                self.lang_mtime = settings::mtime(&i18n::state_path().to_string_lossy());
                self.status.lock().unwrap().lang = l;
            }
            Action::Brightness(d) => {
                self.settings.brightness = (self.settings.brightness as i32 + d).clamp(10, 255) as u8;
                display::set_backlight(self.settings.brightness);
                self.save_settings();
            }
            Action::Timeout(t) => { self.settings.timeout_secs = t; self.save_settings(); }
            Action::ToggleWakeCover => { self.settings.wake_cover = !self.settings.wake_cover; self.save_settings(); }
            Action::ToggleBatteryPct => { self.settings.battery_pct = !self.settings.battery_pct; self.save_settings(); }
            Action::ToggleSpeedUnit => { self.settings.speed_bytes = !self.settings.speed_bytes; self.save_settings(); }
            Action::StockUi => self.exit = Some("stock"),
            Action::PowerMenu | Action::Reboot | Action::PowerOff => self.menu = Menu::Power,
            Action::BandLockTab(nr) => {
                self.status.lock().unwrap().band_lock.tab_nr = nr;
            }
            Action::BandSelectToggle(nr, band) => {
                let mut s = self.status.lock().unwrap();
                let list = if nr { &mut s.band_lock.nr } else { &mut s.band_lock.lte };
                if let Some(pos) = list.iter().position(|b| *b == band) {
                    list.remove(pos);
                } else {
                    list.push(band);
                }
                if nr {
                    s.band_lock.dirty_nr = true;
                } else {
                    s.band_lock.dirty_lte = true;
                }
            }
            Action::BandSelectAll(nr) => {
                let mut s = self.status.lock().unwrap();
                let codes = openu60_screen::model::device_bands_for(nr, &s)
                    .into_iter()
                    .map(|(b, _, _)| b)
                    .collect();
                if nr {
                    s.band_lock.nr = codes;
                    s.band_lock.dirty_nr = true;
                } else {
                    s.band_lock.lte = codes;
                    s.band_lock.dirty_lte = true;
                }
            }
            Action::BandSelectClear(nr) => {
                let mut s = self.status.lock().unwrap();
                if nr {
                    s.band_lock.nr.clear();
                    s.band_lock.dirty_nr = true;
                } else {
                    s.band_lock.lte.clear();
                    s.band_lock.dirty_lte = true;
                }
            }
            Action::SimPinKey(ch) => {
                let mut s = self.status.lock().unwrap();
                match ch {
                    'C' => s.pin_input.clear(),
                    '<' => { s.pin_input.pop(); }
                    d if d.is_ascii_digit() && s.pin_input.len() < 8 => s.pin_input.push(d),
                    _ => {}
                }
            }
            Action::SpeedtestSelectServer(id) => {
                self.status.lock().unwrap().speedtest.selected_server_id = id;
            }
            Action::WifiToggleShowKeys => {
                let mut s = self.status.lock().unwrap();
                s.wifi_show_keys = !s.wifi_show_keys;
            }
            Action::SimSubTab(t) => {
                self.status.lock().unwrap().draft.sim_sub_tab = t;
            }
            Action::SmsPrepareReply(num) => {
                self.status.lock().unwrap().draft.sms_reply_to = num;
                self.act(Action::OpenT9(T9Field::SmsReplyBody));
            }
            Action::ApnPdpCycle => {
                let mut s = self.status.lock().unwrap();
                s.draft.apn_pdp = match s.draft.apn_pdp {
                    3 => 1,
                    1 => 2,
                    _ => 3,
                };
            }
            Action::StcParamStep(idx, delta) => {
                let mut s = self.status.lock().unwrap();
                match idx {
                    0 => s.stc_params.lte_timer = (s.stc_params.lte_timer as i32 + delta).clamp(5, 300) as u32,
                    1 => s.stc_params.nrsa_timer = (s.stc_params.nrsa_timer as i32 + delta).clamp(5, 300) as u32,
                    2 => s.stc_params.lte_max = (s.stc_params.lte_max as i32 + delta).clamp(1, 32) as u32,
                    _ => s.stc_params.nrsa_max = (s.stc_params.nrsa_max as i32 + delta).clamp(1, 32) as u32,
                }
            }
            Action::SchedulerPresetCycle => {
                let mut s = self.status.lock().unwrap();
                s.draft.sched_preset_idx = (s.draft.sched_preset_idx + 1) % 5;
            }
            Action::SchedulerDaysCycle => {
                let mut s = self.status.lock().unwrap();
                s.draft.sched_days_mode = (s.draft.sched_days_mode + 1) % 3;
            }
            Action::RelayJoinPrompt(ssid) => {
                self.status.lock().unwrap().draft.relay_target_ssid = ssid;
                self.act(Action::OpenT9(T9Field::RelayWifiPsk));
            }
            Action::DialKey(ch) => {
                let mut s = self.status.lock().unwrap();
                if s.draft.dial_number.len() < 24 {
                    s.draft.dial_number.push(ch);
                }
            }
            Action::DialBackspace => {
                self.status.lock().unwrap().draft.dial_number.pop();
            }
            Action::DialClear => {
                self.status.lock().unwrap().draft.dial_number.clear();
            }
            Action::PortFwdProtoCycle => {
                let mut s = self.status.lock().unwrap();
                s.draft.pf_proto = match s.draft.pf_proto.as_str() {
                    "tcp" => "udp".into(),
                    "udp" => "tcp+udp".into(),
                    _ => "tcp".into(),
                };
            }
            Action::SmsFwdRuleTypeCycle => {
                let mut s = self.status.lock().unwrap();
                s.draft.sms_fwd_rule_type = (s.draft.sms_fwd_rule_type + 1) % 5;
            }
            Action::OpenT9(field) => {
                {
                    let mut s = self.status.lock().unwrap();
                    let lang = s.lang;
                    let (title, hint, init, mode, max_len, digits_only) = match field {
                        T9Field::WifiSsid2g => (tr(lang, "md.wifi.ssid_2g"), tr(lang, "md.t9.hint_text"), s.hotspot_ssid.clone(), T9Mode::Lower, 32, false),
                        T9Field::WifiKey2g => (tr(lang, "md.wifi.pass_2g"), tr(lang, "md.t9.hint_wifi_key"), s.hotspot_key.clone(), T9Mode::Lower, 63, false),
                        T9Field::WifiSsid5g => (tr(lang, "md.wifi.ssid_5g"), tr(lang, "md.t9.hint_text"), s.wifi_ext.ssid_5g.clone(), T9Mode::Lower, 32, false),
                        T9Field::WifiKey5g => (tr(lang, "md.wifi.pass_5g"), tr(lang, "md.t9.hint_wifi_key"), s.wifi_ext.key_5g.clone(), T9Mode::Lower, 63, false),
                        T9Field::WifiGuestSsid => (tr(lang, "md.wifi.guest_ssid"), tr(lang, "md.t9.hint_text"), s.wifi_ext.guest_ssid.clone(), T9Mode::Lower, 32, false),
                        T9Field::WifiGuestKey => (tr(lang, "md.wifi.guest_pass"), tr(lang, "md.t9.hint_wifi_key"), s.wifi_ext.guest_key.clone(), T9Mode::Lower, 63, false),
                        T9Field::RelayWifiPsk => (s.draft.relay_target_ssid.as_str(), tr(lang, "md.t9.hint_wifi_key"), String::new(), T9Mode::Lower, 63, false),
                        T9Field::SmsComposeTo => (tr(lang, "md.sms.to"), tr(lang, "md.t9.hint_phone"), s.draft.sms_to.clone(), T9Mode::Digits, 24, false),
                        T9Field::SmsComposeBody | T9Field::SmsReplyBody => (
                            tr(lang, "md.sms.body"),
                            tr(lang, "md.t9.hint_text"),
                            if field == T9Field::SmsComposeBody { s.draft.sms_body.clone() } else { String::new() },
                            T9Mode::Lower,
                            160,
                            false,
                        ),
                        T9Field::SmsForwardTestDest => (tr(lang, "md.sms_fwd.test_num"), tr(lang, "md.t9.hint_phone"), s.draft.sms_fwd_test_dest.clone(), T9Mode::Digits, 24, false),
                        T9Field::SmsFwdRuleName => (tr(lang, "md.sms_fwd.rule_name"), tr(lang, "md.t9.hint_text"), s.draft.sms_fwd_rule_name.clone(), T9Mode::Lower, 32, false),
                        T9Field::SmsFwdRuleTarget => (
                            tr(lang, "md.sms_fwd.rule_target"),
                            if s.draft.sms_fwd_rule_type == 0 { tr(lang, "md.t9.hint_phone") } else { "URL / host" },
                            s.draft.sms_fwd_rule_target.clone(),
                            if s.draft.sms_fwd_rule_type == 0 { T9Mode::Digits } else { T9Mode::Lower },
                            128,
                            false,
                        ),
                        T9Field::SmsFwdRuleTopic => ("Topic", "np. u60-sms", s.draft.sms_fwd_rule_topic.clone(), T9Mode::Lower, 48, false),
                        T9Field::AdblockAllowDomain => (tr(lang, "md.adblock.allowlist"), "np. example.com", String::new(), T9Mode::Lower, 96, false),
                        T9Field::DohUpstreamUrl => (
                            tr(lang, "md.doh.upstream"),
                            "https://...",
                            s.doh.upstreams.first().cloned().unwrap_or_else(|| "https://1.1.1.1/dns-query".into()),
                            T9Mode::Lower,
                            128,
                            false,
                        ),
                        T9Field::DohTimeoutMs => ("Timeout (ms)", "500..30000", s.doh.timeout_ms.to_string(), T9Mode::Digits, 5, true),
                        T9Field::SimModePin => (tr(lang, "md.sim.cur_pin"), tr(lang, "md.t9.hint_pin"), String::new(), T9Mode::Digits, 8, true),
                        T9Field::SimChangeOldPin => (tr(lang, "md.sim.old_pin"), tr(lang, "md.t9.hint_pin"), s.draft.sim_old_pin.clone(), T9Mode::Digits, 8, true),
                        T9Field::SimChangeNewPin => (tr(lang, "md.sim.new_pin"), tr(lang, "md.t9.hint_pin"), s.draft.sim_new_pin.clone(), T9Mode::Digits, 8, true),
                        T9Field::SimPukCode => ("PUK", tr(lang, "md.t9.hint_puk"), s.draft.sim_puk.clone(), T9Mode::Digits, 12, true),
                        T9Field::SimPukNewPin => (tr(lang, "md.sim.new_pin"), tr(lang, "md.t9.hint_pin"), s.draft.sim_puk_new_pin.clone(), T9Mode::Digits, 8, true),
                        T9Field::SimUnlockNck => ("NCK", tr(lang, "md.t9.hint_pin"), String::new(), T9Mode::Digits, 16, true),
                        T9Field::UssdCode => (tr(lang, "md.detail.ussd"), "np. *100#", if s.ussd.code.is_empty() { "*".into() } else { s.ussd.code.clone() }, T9Mode::Digits, 32, false),
                        T9Field::UssdReply => (tr(lang, "md.ussd.reply"), "np. 1", String::new(), T9Mode::Digits, 32, false),
                        T9Field::CellLtePci => ("LTE PCI", "0..503", s.draft.cell_lte_pci.clone(), T9Mode::Digits, 4, true),
                        T9Field::CellLteEarfcn => ("LTE EARFCN", "np. 1725", s.draft.cell_lte_earfcn.clone(), T9Mode::Digits, 7, true),
                        T9Field::CellNrPci => ("NR PCI", "0..1007", s.draft.cell_nr_pci.clone(), T9Mode::Digits, 4, true),
                        T9Field::CellNrArfcn => ("NR ARFCN", "np. 643296", s.draft.cell_nr_arfcn.clone(), T9Mode::Digits, 8, true),
                        T9Field::CellNrBand => ("NR Band", "np. 78", s.draft.cell_nr_band.clone(), T9Mode::Digits, 4, true),
                        T9Field::ApnNewName => (tr(lang, "md.apn.name"), tr(lang, "md.t9.hint_text"), s.draft.apn_name.clone(), T9Mode::Lower, 32, false),
                        T9Field::ApnNewApn => ("APN", "np. internet", s.draft.apn_apn.clone(), T9Mode::Lower, 48, false),
                        T9Field::ApnNewUser => (tr(lang, "md.apn.user"), tr(lang, "md.t9.hint_opt"), s.draft.apn_user.clone(), T9Mode::Lower, 32, false),
                        T9Field::ApnNewPass => (tr(lang, "md.apn.pass"), tr(lang, "md.t9.hint_opt"), s.draft.apn_pass.clone(), T9Mode::Lower, 32, false),
                        T9Field::RouterDnsPrimary => ("DNS 1", tr(lang, "md.t9.hint_ip"), s.router_cfg.dns_primary.clone(), T9Mode::Digits, 15, false),
                        T9Field::RouterDnsSecondary => ("DNS 2", tr(lang, "md.t9.hint_ip"), s.router_cfg.dns_secondary.clone(), T9Mode::Digits, 15, false),
                        T9Field::RouterLanIp => ("LAN IP", tr(lang, "md.t9.hint_ip"), s.router_cfg.lan_ip.clone(), T9Mode::Digits, 15, false),
                        T9Field::RouterDmzIp => ("DMZ IP", tr(lang, "md.t9.hint_ip"), s.router_cfg.dmz_ip.clone(), T9Mode::Digits, 15, false),
                        T9Field::RouterDomainFilterAdd => (tr(lang, "md.router.df_domain"), "np. example.com", String::new(), T9Mode::Lower, 96, false),
                        T9Field::PortFwdName => (tr(lang, "md.pf.name"), tr(lang, "md.t9.hint_opt"), s.draft.pf_name.clone(), T9Mode::Lower, 24, false),
                        T9Field::PortFwdWanPort => (tr(lang, "md.pf.wan_port"), "np. 8080", s.draft.pf_wan_port.clone(), T9Mode::Digits, 11, false),
                        T9Field::PortFwdLanIp => (tr(lang, "md.pf.lan_ip"), tr(lang, "md.t9.hint_ip"), s.draft.pf_lan_ip.clone(), T9Mode::Digits, 15, false),
                        T9Field::PortFwdLanPort => (tr(lang, "md.pf.lan_port"), "np. 80", s.draft.pf_lan_port.clone(), T9Mode::Digits, 11, false),
                        T9Field::TailscaleHostname => ("Hostname", tr(lang, "md.t9.hint_text"), s.tailscale.hostname.clone(), T9Mode::Lower, 32, false),
                        T9Field::DataPlanQuotaMb => (tr(lang, "md.dp.monthly"), "MB (0 = off)", s.data_plan.quota_mb.to_string(), T9Mode::Digits, 8, true),
                        T9Field::DataPlanDailyMb => (tr(lang, "md.dp.daily"), "MB (0 = off)", s.data_plan.daily_mb.to_string(), T9Mode::Digits, 8, true),
                        T9Field::AtCommand => (tr(lang, "md.detail.at"), "np. AT+CSQ", if s.at.last_cmd.is_empty() { "AT".into() } else { s.at.last_cmd.clone() }, T9Mode::Upper, 96, false),
                        T9Field::SchedulerNewTime => (tr(lang, "md.sched.time"), "HH:MM (np. 04:00)", s.draft.sched_time.clone(), T9Mode::Digits, 5, false),
                    };
                    s.t9 = T9State::open(field, title, hint, init, mode, max_len, digits_only);
                }
                self.panel.open_detail(Detail::T9Input);
            }
            Action::T9Key(k) => self.status.lock().unwrap().t9.press_key(k),
            Action::T9TabSymbols => self.status.lock().unwrap().t9.set_symbols(),
            Action::T9TabLetters => self.status.lock().unwrap().t9.toggle_letters(),
            Action::T9TabDigits => self.status.lock().unwrap().t9.set_digits(),
            Action::T9CursorLeft => self.status.lock().unwrap().t9.cursor_left(),
            Action::T9Backspace => self.status.lock().unwrap().t9.backspace(),
            Action::T9Confirm => {
                let (field, val, lang, reply_to) = {
                    let mut s = self.status.lock().unwrap();
                    s.t9.commit_pending();
                    (s.t9.field, s.t9.value.clone(), s.lang, s.draft.sms_reply_to.clone())
                };
                let trimmed = val.trim().to_string();
                let mut follow_action: Option<Action> = None;
                let mut valid = true;
                {
                    let mut s = self.status.lock().unwrap();
                    match field {
                        T9Field::WifiSsid2g | T9Field::WifiSsid5g | T9Field::WifiGuestSsid => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(match field {
                                    T9Field::WifiSsid2g => Action::WifiSetSsid(false, trimmed),
                                    T9Field::WifiSsid5g => Action::WifiSetSsid(true, trimmed),
                                    _ => Action::WifiGuestSetSsid(trimmed),
                                });
                            }
                        }
                        T9Field::WifiKey2g | T9Field::WifiKey5g | T9Field::WifiGuestKey => {
                            if trimmed.len() < 8 {
                                s.toast = Some((tr(lang, "md.t9.err_wifi_key").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(match field {
                                    T9Field::WifiKey2g => Action::WifiSetKey(false, val),
                                    T9Field::WifiKey5g => Action::WifiSetKey(true, val),
                                    _ => Action::WifiGuestSetKey(val),
                                });
                            }
                        }
                        T9Field::SmsComposeTo => s.draft.sms_to = trimmed,
                        T9Field::SmsComposeBody => s.draft.sms_body = val,
                        T9Field::SmsReplyBody => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                s.draft.sms_to = reply_to;
                                s.draft.sms_body = val;
                                follow_action = Some(Action::SmsSendDraft);
                            }
                        }
                        T9Field::SmsForwardTestDest => {
                            s.draft.sms_fwd_test_dest = trimmed.clone();
                            if !trimmed.is_empty() {
                                follow_action = Some(Action::SmsForwardTest(trimmed));
                            }
                        }
                        T9Field::AdblockAllowDomain => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::AdblockAllowDomain(trimmed));
                            }
                        }
                        T9Field::DohUpstreamUrl => {
                            if !trimmed.starts_with("http") {
                                s.toast = Some((tr(lang, "md.t9.err_url").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::DohSetUpstream(trimmed));
                            }
                        }
                        T9Field::SimModePin => {
                            if trimmed.len() < 4 {
                                s.toast = Some((tr(lang, "md.toast.pin_short").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::SimPinModeToggle(trimmed));
                            }
                        }
                        T9Field::SimChangeOldPin => s.draft.sim_old_pin = trimmed,
                        T9Field::SimChangeNewPin => s.draft.sim_new_pin = trimmed,
                        T9Field::SimPukCode => s.draft.sim_puk = trimmed,
                        T9Field::SimPukNewPin => s.draft.sim_puk_new_pin = trimmed,
                        T9Field::SimUnlockNck => {
                            if trimmed.len() < 4 {
                                s.toast = Some((tr(lang, "md.toast.pin_short").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::SimUnlockSubmit(trimmed));
                            }
                        }
                        T9Field::RelayWifiPsk => {
                            let ssid = s.draft.relay_target_ssid.clone();
                            if !ssid.is_empty() {
                                follow_action = Some(Action::RelayJoinWithPsk(ssid, val));
                            }
                        }
                        T9Field::SmsFwdRuleName => s.draft.sms_fwd_rule_name = trimmed,
                        T9Field::SmsFwdRuleTarget => s.draft.sms_fwd_rule_target = trimmed,
                        T9Field::SmsFwdRuleTopic => s.draft.sms_fwd_rule_topic = trimmed,
                        T9Field::DohTimeoutMs => match trimmed.parse::<u32>() {
                            Ok(ms) => follow_action = Some(Action::DohSetTimeout(ms)),
                            Err(_) => {
                                s.toast = Some((tr(lang, "md.t9.err_num").into(), Instant::now()));
                                valid = false;
                            }
                        },
                        T9Field::PortFwdName => s.draft.pf_name = trimmed,
                        T9Field::PortFwdWanPort => s.draft.pf_wan_port = trimmed,
                        T9Field::PortFwdLanIp => s.draft.pf_lan_ip = trimmed,
                        T9Field::PortFwdLanPort => s.draft.pf_lan_port = trimmed,
                        T9Field::TailscaleHostname => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::TailscaleSetHostname(trimmed));
                            }
                        }
                        T9Field::UssdCode => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                s.ussd.code = trimmed.clone();
                                follow_action = Some(Action::UssdSend(trimmed));
                            }
                        }
                        T9Field::UssdReply => {
                            if !trimmed.is_empty() {
                                follow_action = Some(Action::UssdRespond(trimmed));
                            }
                        }
                        T9Field::CellLtePci => s.draft.cell_lte_pci = trimmed,
                        T9Field::CellLteEarfcn => s.draft.cell_lte_earfcn = trimmed,
                        T9Field::CellNrPci => s.draft.cell_nr_pci = trimmed,
                        T9Field::CellNrArfcn => s.draft.cell_nr_arfcn = trimmed,
                        T9Field::CellNrBand => s.draft.cell_nr_band = trimmed,
                        T9Field::ApnNewName => s.draft.apn_name = trimmed,
                        T9Field::ApnNewApn => s.draft.apn_apn = trimmed,
                        T9Field::ApnNewUser => s.draft.apn_user = trimmed,
                        T9Field::ApnNewPass => s.draft.apn_pass = val,
                        T9Field::RouterDnsPrimary => s.router_cfg.dns_primary = trimmed,
                        T9Field::RouterDnsSecondary => s.router_cfg.dns_secondary = trimmed,
                        T9Field::RouterLanIp => s.router_cfg.lan_ip = trimmed,
                        T9Field::RouterDmzIp => s.router_cfg.dmz_ip = trimmed,
                        T9Field::RouterDomainFilterAdd => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::RouterDomainFilterAdd(trimmed));
                            }
                        }
                        T9Field::DataPlanQuotaMb => match trimmed.parse::<u64>() {
                            Ok(mb) => follow_action = Some(Action::DataPlanQuota(mb)),
                            Err(_) => {
                                s.toast = Some((tr(lang, "md.t9.err_num").into(), Instant::now()));
                                valid = false;
                            }
                        },
                        T9Field::DataPlanDailyMb => match trimmed.parse::<u64>() {
                            Ok(mb) => follow_action = Some(Action::DataPlanDaily(mb)),
                            Err(_) => {
                                s.toast = Some((tr(lang, "md.t9.err_num").into(), Instant::now()));
                                valid = false;
                            }
                        },
                        T9Field::AtCommand => {
                            if trimmed.is_empty() {
                                s.toast = Some((tr(lang, "md.t9.err_empty").into(), Instant::now()));
                                valid = false;
                            } else {
                                follow_action = Some(Action::AtRun(trimmed));
                            }
                        }
                        T9Field::SchedulerNewTime => {
                            if trimmed.len() == 5 && trimmed.as_bytes()[2] == b':' {
                                s.draft.sched_time = trimmed;
                            } else {
                                s.toast = Some(("HH:MM".into(), Instant::now()));
                                valid = false;
                            }
                        }
                    }
                }
                if valid {
                    self.panel.back();
                    if let Some(a) = follow_action {
                        actions::run(a, self.status.clone());
                    }
                }
            }
            other => actions::run(other, self.status.clone()),
        }
        data::bump_gen();
    }

    fn handle(&mut self, ev: input::Event) {
        use input::Event::*;
        match ev {
            PowerHold => {
                if !self.awake { self.wake(); }
                self.menu = Menu::Power;
                return;
            }
            Power(ms) => {
                if ms < SHORT_PRESS_MS {
                    if self.presses.push() {
                        self.exit = Some("stock");
                    }
                    // The single press is acted on later, once no second press followed.
                } else if ms >= MENU_MS {
                    if !self.awake { self.wake(); }
                    self.menu = Menu::Power;
                }
                return;
            }
            _ => {}
        }
        if !self.awake {
            if matches!(ev, Up(..)) {
                self.wake();
            }
            self.touch_start = None;
            return;
        }
        self.last_input = Instant::now();
        // The Material panel owns all tabs and detail screens when unlocked.
        if self.view == View::Panel && self.menu == Menu::None && self.status.lock().unwrap().call.is_none() {
            match ev {
                Down(x, y) => {
                    self.anim = None;
                    self.drag = (0.0, 0.0);
                    self.touch_start = Some((x, y, Instant::now()));
                    self.panel.down(x, y);
                    return;
                }
                Move(x, y) => {
                    if self.touch_start.is_some() {
                        self.panel.moved(x, y);
                        return;
                    }
                }
                Up(x, y) => {
                    if let Some((sx, sy, t0)) = self.touch_start.take() {
                        let (dx, dy) = (x - sx, y - sy);
                        let fast = t0.elapsed() < Duration::from_millis(250);
                        // Pull down from the top app bar returns to the Material lock screen.
                        if sy < theme::APP_BAR_H && dy > 70.0 && dx.abs() < 40.0 && (dy > 90.0 || fast) && self.panel.nav().detail.is_none() {
                            self.panel.cancel();
                            let prev = self.view;
                            self.view = View::Cover;
                            self.slide(prev, (0.0, 1.0), 0.0);
                            return;
                        }
                        if let Some(action) = self.panel.up(x, y) {
                            self.act(action);
                        }
                        return;
                    }
                }
                Power(_) | PowerHold => {}
            }
        }
        match ev {
            Power(_) | PowerHold => {}
            Down(x, y) => {
                self.anim = None;
                self.touch_start = Some((x, y, Instant::now()));
                self.drag = (0.0, 0.0);
            }
            Move(x, y) => {
                if let Some((sx, sy, _)) = self.touch_start {
                    if self.menu == Menu::None {
                        self.drag = (x - sx, y - sy);
                    }
                }
            }
            Up(x, y) => {
                let Some((sx, sy, t0)) = self.touch_start.take() else { return };
                let (dx, dy) = (x - sx, y - sy);
                self.drag = (0.0, 0.0);
                let fast = t0.elapsed() < Duration::from_millis(250);
                let blocked = self.menu != Menu::None || self.status.lock().unwrap().call.is_some();
                if dx.abs() < 14.0 && dy.abs() < 14.0 {
                    self.tap(x, y);
                } else if blocked {
                } else if self.view == View::Cover && (dy < -110.0 || (fast && dy < -36.0)) {
                    let prev = self.view;
                    self.view = View::Panel;
                    self.slide(prev, (0.0, -1.0), dy.abs() / 480.0);
                }
            }
        }
    }
}

/// Draws `frame` under a black veil of `1 - level`, and sets the backlight to `level` of
/// `bright`, stepping from `from` to `to` over `ms` milliseconds.
fn fade(disp: &mut display::Display, fonts: &Fonts, frame: &Pixmap, from: f32, to: f32, bright: u8, ms: u64) {
    let steps = (ms / 28).max(1);
    let mut c = Canvas::new(fonts);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let e = 1.0 - (1.0 - t).powi(2);
        let level = from + (to - from) * e;
        c.pm.fill(tiny_skia::Color::TRANSPARENT);
        c.pm.draw_pixmap(0, 0, frame.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        if level < 0.999 {
            c.rect(0.0, 0.0, 320.0, 480.0, Rgba(0, 0, 0, ((1.0 - level) * 255.0) as u8));
        }
        let _ = disp.present(&c);
        display::set_backlight(((bright as f32) * level.max(0.0)).round().max(if level > 0.0 { 1.0 } else { 0.0 }) as u8);
        std::thread::sleep(Duration::from_millis(28));
    }
}

/// Opening animation: the wallpaper rises out of black while a ring of light draws around
/// the OpenU60 name, then hands over to the first real frame.
fn splash(disp: &mut display::Display, fonts: &Fonts, wall: &Pixmap, bright: u8, lang: Lang, first: &Pixmap) {
    let total = 900u128;
    let start = Instant::now();
    let mut c = Canvas::new(fonts);
    loop {
        let ms = start.elapsed().as_millis();
        let t = (ms as f32 / total as f32).min(1.0);
        let e = 1.0 - (1.0 - t).powi(3);
        c.pm.fill(tiny_skia::Color::TRANSPARENT);
        c.pm.draw_pixmap(0, 0, wall.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        c.rect(0.0, 0.0, 320.0, 480.0, Rgba(0, 0, 0, (255.0 * (1.0 - 0.55 * e)) as u8));
        // Ring sweeping clockwise, with a soft halo.
        let r = 54.0 + 6.0 * e;
        c.circle(160.0, 210.0, r + 18.0, palette::BLUE.alpha(0.10 * e));
        c.ring(160.0, 210.0, r, 4.0, e, palette::SKY, palette::PURPLE);
        let size = 26.0 + 6.0 * e;
        let brand = if lang == Lang::ZhCn { "SIM 随行" } else { "OpenU60" };
        c.text(FontId::Sans, brand, 160.0, 220.0, size, palette::WHITE.alpha(e), Align::Center);
        c.text(FontId::Sans, "U60 Pro", 160.0, 300.0, 12.0, palette::DIM.alpha(e * 0.9), Align::Center);
        let _ = disp.present(&c);
        display::set_backlight(((bright as f32) * (0.15 + 0.85 * e)).round() as u8);
        if t >= 1.0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(24));
    }
    std::thread::sleep(Duration::from_millis(180));
    // Cross-fade from the splash into the cover.
    let mut splash_end = Canvas::new(fonts);
    splash_end.pm.draw_pixmap(0, 0, wall.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    splash_end.rect(0.0, 0.0, 320.0, 480.0, Rgba(0, 0, 0, 115));
    for i in 0..=8 {
        let a = i as f32 / 8.0;
        c.pm.fill(tiny_skia::Color::TRANSPARENT);
        c.pm.draw_pixmap(0, 0, splash_end.pm.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
        let paint = PixmapPaint { opacity: a, ..Default::default() };
        c.pm.draw_pixmap(0, 0, first.as_ref(), &paint, Transform::identity(), None);
        let _ = disp.present(&c);
        std::thread::sleep(Duration::from_millis(26));
    }
}

fn run() -> i32 {
    let t0 = Instant::now();
    unsafe {
        let handler = on_signal as extern "C" fn(libc::c_int) as libc::sighandler_t;
        libc::signal(libc::SIGTERM, handler);
        libc::signal(libc::SIGINT, handler);
        libc::signal(libc::SIGHUP, libc::SIG_IGN);
    }
    // Only one UI at a time: a second one would fight over the display.
    let run_lock = std::fs::OpenOptions::new().create(true).write(true).open("/tmp/openu60-screen-run.lock");
    if let Ok(f) = &run_lock {
        use std::os::unix::io::AsRawFd;
        if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
            log("already running");
            return 0;
        }
    }
    let fonts = match (std::fs::read("/usr/ui/fonts/ZTEZhengYuan.ttf"), std::fs::read("/usr/ui/fonts/Oswald-Regular.ttf")) {
        (Ok(a), Ok(b)) => match Fonts::load_owned(a, b) {
            Ok(f) => f,
            Err(e) => { log(format!("fonts: {e}")); return 2; }
        },
        _ => { log("fonts missing"); return 2; }
    };
    log(format!("fonts loaded in {} ms", t0.elapsed().as_millis()));
    let settings = settings::load();
    let (lang, lang_configured) = i18n::load_state();
    let lang_mtime = settings::mtime(&i18n::state_path().to_string_lossy());
    let initial_view = if lang_configured { View::Cover } else { View::LanguageSetup };
    let custom = format!("{HOME}/wallpaper.png");
    let wall = wallpaper::for_theme(&settings.theme, &custom);
    let status = Arc::new(Mutex::new(Status { down_hist: vec![0.0; 60], up_hist: vec![0.0; 60], lang, ..Default::default() }));
    data::spawn(status.clone());

    // Everything is loaded before the stock UI goes away, so the switch is quick.
    let mut app = App {
        fonts: &fonts, wall, wall_key: (settings.theme.clone(), settings::mtime(&custom)), status,
        cached_status: Status::default(), cached_gen: 0, settings,
        settings_mtime: settings::mtime(&settings::path()), lang, lang_configured, pending_lang: lang, lang_mtime,
        view: initial_view, menu: Menu::None,
        awake: true, last_input: Instant::now(), lang_hits: Hits::new(), cover_hits: Vec::new(), overlay_hits: Hits::new(),
        menu_hits: Vec::new(), touch_start: None, drag: (0.0, 0.0), anim: None, last_call: false, last_usb_prompt: None, last_unread: u32::MAX,
        presses: Presses { times: Vec::new() }, panel: ui::Panel::new(), exit: None,
    };
    let first = app.frame();
    log(format!("first frame ready at {} ms", t0.elapsed().as_millis()));

    if !stop_stock() {
        log("the stock UI did not stop; giving up");
        start_stock();
        return 3;
    }
    let mut disp = None;
    for _ in 0..10 {
        match display::Display::open() {
            Ok(d) => { disp = Some(d); break; }
            Err(e) => { log(format!("display: {e}")); std::thread::sleep(Duration::from_millis(60)); }
        }
    }
    let Some(mut disp) = disp else { start_stock(); return 4; };
    // A black frame first: the panel shows it while the modeset settles.
    let black = Canvas::new(&fonts);
    if let Err(e) = disp.present(&black) {
        log(format!("first frame: {e}"));
        drop(disp);
        start_stock();
        return 5;
    }
    splash(&mut disp, &fonts, &app.wall, app.settings.brightness, app.lang, &first.pm);
    display::set_backlight(app.settings.brightness);
    log(format!("screen is ours at {} ms", t0.elapsed().as_millis()));

    let (tx, rx) = mpsc::channel();
    { let tx = tx.clone(); std::thread::spawn(move || input::touch(tx, true)); }
    std::thread::spawn(move || input::power(tx));

    let mut last_draw = Instant::now();
    let mut last_reload = Instant::now();
    let mut last_sms: Option<Instant> = None;
    let mut was_awake = true;
    let mut last_frame: Option<Pixmap> = None;
    while !STOP.load(Ordering::SeqCst) && app.exit.is_none() {
        let mut dirty = false;
        let busy = app.touch_start.is_some() || app.anim.is_some();
        let wait_ms = if busy {
            12
        } else if app.awake || app.presses.has_pending() {
            200
        } else {
            1500
        };
        match rx.recv_timeout(Duration::from_millis(wait_ms)) {
            Ok(ev) => { app.handle(ev); dirty = true; while let Ok(ev) = rx.try_recv() { app.handle(ev); } }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => break,
        }
        if app.presses.settled_single() {
            if app.awake { app.sleep(); } else { app.wake(); }
            dirty = true;
        }
        if last_reload.elapsed() > Duration::from_secs(2) {
            last_reload = Instant::now();
            app.reload_settings();
            // When viewing SMS threads: fresh messages every 10 s.
            if app.awake && app.view == View::Panel && matches!(app.panel.nav().detail, Some(Detail::Sms | Detail::SmsThread(_))) && last_sms.map(|t| t.elapsed() > Duration::from_secs(10)).unwrap_or(true) {
                last_sms = Some(Instant::now());
                data::SMS_REFRESH.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        let (calling, unread, op_busy) = {
            let s = app.status.lock().unwrap();
            (s.call.is_some(), s.unread_sms, s.op_scan.scanning || !s.op_scan.registering.is_empty())
        };
        if app.last_unread == u32::MAX {
            if app.status.lock().unwrap().live { app.last_unread = unread; }
        } else if unread > app.last_unread {
            if !app.awake { app.wake(); }
            app.status.lock().unwrap().toast = Some((tr_args(app.lang, "toast.new_sms", &[("count", &unread.to_string())]), Instant::now()));
            data::SMS_REFRESH.store(true, std::sync::atomic::Ordering::Relaxed);
            dirty = true;
            app.last_unread = unread;
        } else {
            app.last_unread = unread;
        }
        let usb_prompt = app.status.lock().unwrap().usb_prompt;
        if let Some(t) = usb_prompt {
            if app.last_usb_prompt != Some(t) {
                app.last_usb_prompt = Some(t);
                if !app.awake { app.wake(); }
                dirty = true;
            } else if t.elapsed() < pages::usb::PROMPT_FOR + Duration::from_secs(1) {
                dirty = true; // redraw so the prompt goes away on time
            }
        }
        if calling && !app.last_call {
            if !app.awake { app.wake(); }
            dirty = true;
        }
        app.last_call = calling;
        if calling {
            app.last_input = Instant::now();
            dirty = true;
        }
        if op_busy {
            app.last_input = Instant::now();
        }
        if app.awake && !op_busy && app.last_input.elapsed() > Duration::from_secs(app.settings.timeout_secs as u64) {
            app.sleep();
        }
        // Screen on/off: fade the content and ramp the backlight instead of switching hard.
        if was_awake && !app.awake {
            if let Some(f) = &last_frame {
                fade(&mut disp, &fonts, f, 1.0, 0.0, app.settings.brightness, 260);
            }
            display::set_backlight(0);
        } else if !was_awake && app.awake {
            let c = app.frame();
            fade(&mut disp, &fonts, &c.pm, 0.0, 1.0, app.settings.brightness, 300);
            last_frame = Some(c.pm);
            last_draw = Instant::now();
        }
        if app.status.lock().unwrap().t9.tick_commit() {
            data::bump_gen();
            dirty = true;
        }
        was_awake = app.awake;
        let animating = app.anim.is_some() || (app.touch_start.is_some() && (app.drag.0.abs() > 4.0 || app.drag.1.abs() > 4.0));
        if app.awake && (dirty || animating || last_draw.elapsed() >= Duration::from_secs(1)) {
            let c = app.frame();
            if let Err(e) = disp.present(&c) {
                log(format!("present: {e}"));
                break;
            }
            last_frame = Some(c.pm);
            last_draw = Instant::now();
        }
    }
    let action = app.exit.unwrap_or("stock");
    log(format!("leaving ({action})"));
    // A last frame tells the user what is happening while the stock UI starts.
    let mut c = Canvas::new(&fonts);
    c.pm.draw_pixmap(0, 0, app.wall.as_ref(), &PixmapPaint::default(), Transform::identity(), None);
    let msg = match action {
        "reboot" => tr(app.lang, "exit.reboot"),
        "poweroff" => tr(app.lang, "exit.poweroff"),
        _ => tr(app.lang, "exit.stock"),
    };
    c.text(FontId::Sans, msg, 160.0, 250.0, 15.0, palette::TEXT, Align::Center);
    if let Some(f) = &last_frame {
        fade(&mut disp, &fonts, f, 1.0, 0.35, app.settings.brightness, 220);
    }
    let _ = disp.present(&c);
    drop(disp);
    if action == "reboot" {
        std::thread::sleep(Duration::from_millis(300));
        let ok = Command::new("ubus")
            .args(["call", "system", "reboot", "{}"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !ok {
            let _ = Command::new("/sbin/reboot").status().or_else(|_| Command::new("reboot").status());
        }
    } else if action == "poweroff" {
        std::thread::sleep(Duration::from_millis(300));
        let _ = Command::new("/sbin/poweroff").status().or_else(|_| Command::new("poweroff").status());
    } else {
        start_stock();
    }
    0
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_default();
    match mode.as_str() {
        "watch" => watch(),
        "run" => std::process::exit(run()),
        _ => eprintln!("usage: openu60-screen watch|run"),
    }
}
