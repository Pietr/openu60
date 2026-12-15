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
        ("1-md-cover", Box::new(|c: &mut Canvas| { ui::screens::cover::draw(c, &s); })),
        ("7-usb-prompt", Box::new(|c: &mut Canvas| { pages::usb::draw(c, &s); })),
        ("7-call", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Dashboard, None); pages::call::draw(c, &Call { number: "138 0013 8000".into(), state: CallState::Incoming, since: std::time::Instant::now() }, s.lang); })),
        // The Material panel: every tab and every detail page, at the device size.
        ("8-md-home", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Dashboard, None); })),
        ("8-md-network", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, None); })),
        ("8-md-wifi", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, None); })),
        ("8-md-system", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::System, None); })),
        ("8-md-settings", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Settings, None); })),
        ("8b-md-signal", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Signal)); })),
        ("8c-md-charging", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::System, Some(ui::navigation::Detail::Charging)); })),
        ("8d-md-about", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Settings, Some(ui::navigation::Detail::About)); })),
        ("8e-md-sms", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Dashboard, Some(ui::navigation::Detail::Sms)); })),
        ("8f-md-clients", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, Some(ui::navigation::Detail::Clients)); })),
        ("8g-md-mihomo", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Mihomo)); })),
        ("8h-md-tailscale", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Tailscale)); })),
        ("8i-md-doh", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Doh)); })),
        ("8j-md-adblock", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Adblock)); })),
        ("8k-md-sim", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Sim)); })),
        ("8n-md-operators", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Operators)); })),
        ("8r-md-bands", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::BandLock)); })),
        ("8s-md-speedtest", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Speedtest)); })),
        ("8t-md-sigdetect", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::SignalDetect)); })),
        ("8u-md-apn", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::Apn)); })),
        ("8v-md-simpin", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Network, Some(ui::navigation::Detail::SimPin)); })),
        ("8l-md-processes", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::System, Some(ui::navigation::Detail::Processes)); })),
        ("8m-md-pair", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, Some(ui::navigation::Detail::Pair)); })),
        ("8o-md-wifi-cfg", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, Some(ui::navigation::Detail::WifiSettings)); })),
        ("8p-md-ch-2g", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, Some(ui::navigation::Detail::WifiChannels(false))); })),
        ("8q-md-ch-5g", Box::new(|c: &mut Canvas| { panel(c, &s, ui::navigation::Tab::Wifi, Some(ui::navigation::Detail::WifiChannels(true))); })),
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
