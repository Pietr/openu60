//! Renders the pages with mock data to PNG files (2x) for design review on a Mac.
//! Usage: screen-preview <sans.ttf> <digits.ttf> <out dir>

use openu60_screen::gfx::{Canvas, Fonts};
use openu60_screen::i18n::Lang;
use openu60_screen::settings::Settings;
use openu60_screen::{model::{Call, CallState, Status}, pages, ui, wallpaper};

/// Draws one panel screen with the mock status, for the design sheets.
fn panel(c: &mut Canvas, s: &Status, tab: ui::navigation::Tab, detail: Option<ui::navigation::Detail>) {
    let mut p = ui::Panel::new();
    p.go(tab, detail);
    p.draw(c, s, &Settings::default());
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let fonts = Fonts::load(&std::fs::read(&a[1]).unwrap(), &std::fs::read(&a[2]).unwrap()).unwrap();
    let out = std::path::PathBuf::from(&a[3]);
    std::fs::create_dir_all(&out).unwrap();
    let wall = match std::env::var("THEME").as_deref() { Ok("space") => wallpaper::space(), Ok("aurora") => wallpaper::aurora(), _ => wallpaper::earth() };
    let mut s = Status::mock();
    s.lang = match std::env::var("OPENU60_LANG").as_deref() {
        Ok("pl-PL") => Lang::PlPl,
        Ok("zh-CN") => Lang::ZhCn,
        _ => Lang::EnUs,
    };
    let pages: Vec<(&str, Box<dyn Fn(&mut Canvas)>)> = vec![
        ("0-lang-setup", Box::new(|c: &mut Canvas| { pages::language::draw_setup(c, s.lang); })),
        ("1-cover", Box::new(|c: &mut Canvas| pages::cover::draw(c, &s))),
        ("2-network", Box::new(|c: &mut Canvas| pages::network::draw(c, &s, 0, pages::PAGE_COUNT))),
        ("2b-sms", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, None, 0, 1, pages::PAGE_COUNT); })),
        ("2c-sms-thread", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, Some(pages::Sub::Sms(pages::sms::thread_key("+61 412 345 678"))), 0, 1, pages::PAGE_COUNT); })),
        ("2d-sms-long", Box::new(|c: &mut Canvas| { pages::sms::draw(c, &s, Some(pages::Sub::Sms(pages::sms::thread_key("10086"))), 0, 1, pages::PAGE_COUNT); })),
        ("3-wifi", Box::new(|c: &mut Canvas| { pages::wifi::draw(c, &s, 2, pages::PAGE_COUNT); })),
        ("4-charge", Box::new(|c: &mut Canvas| { pages::charge::draw(c, &s, 3, pages::PAGE_COUNT); })),
        ("4b-charge-bypass", Box::new(|c: &mut Canvas| { let mut m = s.clone(); m.battery = 80; m.charging = true; m.charger_connected = true; m.bypass = true; m.battery_watts = 0.0; pages::charge::draw(c, &m, 3, pages::PAGE_COUNT); })),
        ("4c-charge-normal", Box::new(|c: &mut Canvas| { let mut m = s.clone(); m.battery = 62; m.charging = true; m.charger_connected = true; m.battery_watts = 11.2; pages::charge::draw(c, &m, 3, pages::PAGE_COUNT); })),
        ("4d-charge-slow", Box::new(|c: &mut Canvas| { let mut m = s.clone(); m.battery = 41; m.charging = true; m.charger_connected = true; m.slow_charge = true; m.battery_watts = 1.9; pages::charge::draw(c, &m, 3, pages::PAGE_COUNT); })),
        ("4e-charge-low", Box::new(|c: &mut Canvas| { let mut m = s.clone(); m.battery = 12; m.charging = false; pages::charge::draw(c, &m, 3, pages::PAGE_COUNT); })),
        ("5-adblock", Box::new(|c: &mut Canvas| { pages::adblock::draw(c, &s, 4, pages::PAGE_COUNT); })),
        ("5-pair", Box::new(|c: &mut Canvas| { pages::pair::draw(c, &s, 5, pages::PAGE_COUNT); })),
        ("6-settings", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), None, 6, pages::PAGE_COUNT); })),
        ("6b-appearance", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Appearance), 6, pages::PAGE_COUNT); })),
        ("6c-display", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Display), 6, pages::PAGE_COUNT); })),
        ("6d-advanced", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Advanced), 6, pages::PAGE_COUNT); })),
        ("6g-language", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Language), 6, pages::PAGE_COUNT); })),
        ("7-usb-prompt", Box::new(|c: &mut Canvas| { pages::usb::draw(c, &s); })),
        ("6f-usb", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Usb), 6, pages::PAGE_COUNT); })),
        ("6e-time", Box::new(|c: &mut Canvas| { pages::more::draw(c, &s, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Time), 6, pages::PAGE_COUNT); })),
        ("6f-time-manual", Box::new(|c: &mut Canvas| {
            let mut m = s.clone();
            m.clock.manual = true;
            m.clock.source = "manual".into();
            m.clock.offset_min = 480;
            m.clock.zone = "UTC+08:00".into();
            pages::more::draw(c, &m, &openu60_screen::settings::Settings::default(), Some(pages::Sub::Time), 6, pages::PAGE_COUNT);
        })),
        ("7-call", Box::new(|c: &mut Canvas| { pages::network::draw(c, &s, 0, pages::PAGE_COUNT); pages::call::draw(c, &Call { number: "138 0013 8000".into(), state: CallState::Incoming, since: std::time::Instant::now() }, s.lang); })),
        // The Material panel: every tab and every detail page, at the device size.
        ("8-md-home", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Dashboard, None); })),
        ("8-md-network", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, None); })),
        ("8-md-wifi", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, None); })),
        ("8-md-system", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::System, None); })),
        ("8-md-settings", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Settings, None); })),
        ("8b-md-signal", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Signal)); })),
        ("8c-md-charging", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::System, Some(ui::navigation::Detail::Charging)); })),
        ("8d-md-about", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Settings, Some(ui::navigation::Detail::About)); })),
    ];
    for (name, draw) in pages {
        let mut c = Canvas::new(&fonts);
        c.pm.draw_pixmap(0, 0, wall.as_ref(), &tiny_skia::PixmapPaint::default(), tiny_skia::Transform::identity(), None);
        draw(&mut c);
        // 2x nearest-neighbour upscale so the preview shows real pixels.
        let mut big = tiny_skia::Pixmap::new(640, 960).unwrap();
        big.draw_pixmap(0, 0, c.pm.as_ref(), &tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Nearest, ..Default::default() }, tiny_skia::Transform::from_scale(2.0, 2.0), None);
        big.save_png(out.join(format!("{name}.png"))).unwrap();
    }
    println!("ok");
}
