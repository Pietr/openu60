//! Material Design 3 tokens for the 320x480 dark UI.
//!
//! Values follow the MD3 baseline dark scheme, nudged to the OpenU60 palette so the new panel
//! sits next to the stock pages without a jarring jump. Everything is a constant: the screen
//! has no theme switching and no transitions, so tokens are compile-time and free.

use crate::gfx::Rgba;

/// Colour roles. Names follow the MD3 roles so a future light scheme can swap the table.
pub mod color {
    use crate::gfx::Rgba;

    pub const PRIMARY: Rgba = Rgba::rgb(168, 199, 250);
    pub const ON_PRIMARY: Rgba = Rgba::rgb(6, 46, 111);
    pub const PRIMARY_CONTAINER: Rgba = Rgba::rgb(8, 66, 160);
    pub const ON_PRIMARY_CONTAINER: Rgba = Rgba::rgb(211, 227, 253);

    pub const SECONDARY_CONTAINER: Rgba = Rgba::rgb(60, 66, 82);
    pub const ON_SECONDARY_CONTAINER: Rgba = Rgba::rgb(222, 227, 240);

    pub const TERTIARY: Rgba = Rgba::rgb(125, 211, 196);
    pub const TERTIARY_CONTAINER: Rgba = Rgba::rgb(0, 78, 68);
    pub const ON_TERTIARY_CONTAINER: Rgba = Rgba::rgb(158, 240, 224);

    pub const SURFACE: Rgba = Rgba::rgb(17, 19, 24);
    /// Surface container levels: low / base / high. Elevation is faked with these, never a
    /// shadow, so a frame costs the same everywhere.
    pub const SURFACE_LOW: Rgba = Rgba::rgb(25, 28, 33);
    pub const SURFACE_CONTAINER: Rgba = Rgba::rgb(29, 32, 38);
    pub const SURFACE_HIGH: Rgba = Rgba::rgb(34, 38, 45);

    pub const ON_SURFACE: Rgba = Rgba::rgb(230, 232, 238);
    pub const ON_SURFACE_VARIANT: Rgba = Rgba::rgb(164, 170, 182);
    pub const OUTLINE: Rgba = Rgba::rgb(140, 146, 158);
    pub const OUTLINE_VARIANT: Rgba = Rgba::rgb(66, 71, 82);

    pub const ERROR: Rgba = Rgba::rgb(255, 180, 171);
    pub const WARNING: Rgba = Rgba::rgb(255, 214, 138);
    pub const SUCCESS: Rgba = Rgba::rgb(134, 226, 168);
}

/// Corner radii, in device pixels.
pub mod shape {
    pub const EXTRA_SMALL: f32 = 4.0;
    pub const SMALL: f32 = 8.0;
    pub const MEDIUM: f32 = 12.0;
    pub const LARGE: f32 = 16.0;
    pub const EXTRA_LARGE: f32 = 20.0;
    pub const FULL: f32 = 999.0;
}

/// 4 dp spacing scale.
pub mod space {
    pub const X1: f32 = 4.0;
    pub const X2: f32 = 8.0;
    pub const X3: f32 = 12.0;
    pub const X4: f32 = 16.0;
    pub const X5: f32 = 20.0;
    pub const X6: f32 = 24.0;
}

/// Type scale, sized for a 320 px wide panel held at arm's length.
pub mod type_scale {
    pub const DISPLAY: f32 = 26.0;
    pub const HEADLINE: f32 = 19.0;
    pub const TITLE: f32 = 14.5;
    pub const BODY: f32 = 12.0;
    pub const LABEL: f32 = 10.5;
    pub const MICRO: f32 = 9.0;
}

/// Height of the top app bar (title plus meta strip), in device pixels.
pub const APP_BAR_H: f32 = 44.0;
/// Height of the bottom navigation bar.
pub const NAV_BAR_H: f32 = 52.0;
/// Horizontal page margin.
pub const MARGIN: f32 = 12.0;
/// Inner card padding.
pub const CARD_PAD: f32 = 12.0;
/// Air between the app bar and the first content row, so a card never sits on the divider.
pub const CONTENT_GAP_TOP: f32 = 8.0;
/// Air between the last content row and the navigation bar, so the end of a list is reachable.
pub const CONTENT_GAP_BOTTOM: f32 = 10.0;

/// First row of the scrollable area: below the app bar, with a few pixels to spare.
pub const fn content_top() -> f32 {
    APP_BAR_H + CONTENT_GAP_TOP
}

/// One past the last row of the scrollable area: above the navigation bar, with a few pixels
/// to spare, so the last card is never hidden behind the bar.
pub const fn content_bottom() -> f32 {
    crate::gfx::H as f32 - NAV_BAR_H - CONTENT_GAP_BOTTOM
}

/// Visible height of the scrollable area.
pub const fn content_h() -> f32 {
    content_bottom() - content_top()
}

/// Width available to content between the margins.
pub const fn content_w() -> f32 {
    crate::gfx::W as f32 - 2.0 * MARGIN
}

/// An instant pressed state: MD3 uses a 8 % / 12 % state layer, applied without a transition.
pub fn state_layer(base: Rgba, pressed: bool) -> Rgba {
    if pressed {
        blend(base, Rgba(255, 255, 255, 26))
    } else {
        base
    }
}

/// Source-over blend of `top` onto `bottom`, both opaque.
pub fn blend(bottom: Rgba, top: Rgba) -> Rgba {
    let a = top.3 as u32;
    let inv = 255 - a;
    let f = |b: u8, t: u8| ((t as u32 * a + b as u32 * inv) / 255) as u8;
    Rgba(f(bottom.0, top.0), f(bottom.1, top.1), f(bottom.2, top.2), 255)
}

/// Colour for a fill level, from green through amber to red.
pub fn level_color(frac: f32) -> Rgba {
    if frac >= 0.85 {
        color::ERROR
    } else if frac >= 0.6 {
        color::WARNING
    } else {
        color::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_bands_do_not_overlap() {
        // The scrollable band starts below the app bar and ends above the navigation bar.
        assert!(content_top() > APP_BAR_H, "content touches the app bar divider");
        assert!(content_bottom() < crate::gfx::H as f32 - NAV_BAR_H, "content touches the nav bar");
        assert_eq!(content_top(), 52.0);
        assert_eq!(content_bottom(), 418.0);
        assert_eq!(content_h(), 366.0);
        assert!(content_h() > 0.0);
        assert_eq!(content_w(), 296.0);
    }

    #[test]
    fn app_bar_carries_a_title_and_meta_on_two_baselines() {
        // 44 dp is tight but both lines still fit: title baseline and meta baseline are apart.
        assert!(APP_BAR_H >= 40.0 && APP_BAR_H <= 48.0, "app bar height drifted: {APP_BAR_H}");
        let title_baseline = APP_BAR_H - 24.0;
        let meta_baseline = APP_BAR_H - 9.0;
        assert!(title_baseline + type_scale::HEADLINE * 0.25 < meta_baseline);
        assert!(meta_baseline + 3.0 < APP_BAR_H, "meta text leaves the bar");
    }

    #[test]
    fn state_layer_lightens_only_when_pressed() {
        let base = color::SURFACE_CONTAINER;
        assert!(state_layer(base, false) == base);
        let pressed = state_layer(base, true);
        assert!(pressed.0 > base.0 && pressed.1 > base.1 && pressed.2 > base.2);
        assert_eq!(pressed.3, 255);
    }

    #[test]
    fn level_colours_move_green_to_red() {
        assert!(level_color(0.0) == color::SUCCESS);
        assert!(level_color(0.95) == color::ERROR);
        assert!(level_color(0.7) == color::WARNING);
    }

    #[test]
    fn blend_is_a_real_mix() {
        let mixed = blend(Rgba::rgb(0, 0, 0), Rgba(255, 255, 255, 128));
        assert!((126..=129).contains(&mixed.0), "half blend got {}", mixed.0);
        assert_eq!(mixed.3, 255);
    }
}
