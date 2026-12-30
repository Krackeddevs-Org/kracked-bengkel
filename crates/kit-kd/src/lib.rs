//! KrackedDevs' look for Rune: colours, type, icons and controls, in one place.

#![forbid(unsafe_code)]

pub mod icons;
pub mod theme;

use rune::{Color, Cursor, El, Icon, Shadow, el, icon, row, text};
use rune_kit::{
    BySize, ButtonMetrics, CheckboxColors, FieldMetrics, Kit, PaletteFocus, PaletteSeed,
    PopupRowMetrics, Radius,
};

use theme::*;

/// rune-kit in our colours, corners and sizes. Controls are 44 points tall: a finger's width.
/// `with_touch_controls` makes the rest that tall too: closed pickers, rows, switches and boxes.
pub fn kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed { bg: solid(bg()), fg: ink(), accent: green() },
        PaletteFocus::Custom(green_bright()),
    );
    k.c.layer_01 = solid(panel_2());
    k.c.bg_button_neutral = solid(raised());
    k.c.bg_contrast = green();
    k.c.text_contrast = on_green();
    k.c.icon_contrast = on_green();
    k.c.text_muted = ink_2();
    k.c.text_faint = muted();
    // Edges of an empty box or a switch that is off have to be seen: 3 to 1 or more.
    k.c.border_weak = muted().alpha(0.75);
    k.c.layer_03 = line_2();
    k.c.std_text = ink();
    k.radius = Radius { xs: 4.0, sm: 6.0, md: 10.0, lg: 12.0, xl: RADIUS };
    let size = |height, padding_x| ButtonMetrics { height, padding_x, radius: 10.0, icon: 18.0 };
    k.metrics.button = Some(BySize {
        mini: size(28.0, 10.0),
        small: size(36.0, 12.0),
        regular: size(44.0, 16.0),
        large: size(48.0, 18.0),
        extra_large: size(52.0, 20.0),
    });
    k.metrics.field = Some(FieldMetrics {
        height: 44.0,
        large_height: 48.0,
        padding_x: 12.0,
        focus_width: 2.0,
        ..FieldMetrics::kit(&k)
    });
    k.metrics.popup_row = Some(PopupRowMetrics { height: 44.0, ..PopupRowMetrics::kit(&k) });
    k.metrics.checkbox = Some(CheckboxColors {
        fill: green(),
        border: green(),
        mark: on_green(),
        size: 20.0,
        radius: 6.0,
        ..CheckboxColors::kit(&k)
    });
    k.motion.control = SNAPPY;
    k.motion.overlay = SNAPPY;
    k.with_fill_fields(true).with_touch_controls(true).legible_text()
}

/// The shadow under everything that lies on the board or floats above it.
pub fn lift(e: El) -> El {
    let shadow = |y, blur, spread, color| Shadow { x: 0.0, y, blur, spread, color, inset: false };
    match look() {
        // One tight, where it touches, and one wide, for its height.
        Look::Lamp => e.box_shadow(shadow(2.0, 5.0, -1.0, shade())).box_shadow(shadow(18.0, 34.0, -14.0, shade())),
        Look::Glass => e.shadow_outside().box_shadow(shadow(16.0, 40.0, -14.0, shade())),
        Look::Blueprint | Look::Kracked => e.box_shadow(shadow(10.0, 24.0, -10.0, shade())),
        _ => e.box_shadow(shadow(1.0, 2.0, 0.0, shade())).box_shadow(shadow(10.0, 18.0, -9.0, shade())),
    }
}

/// The edge of a surface. Where there is light, its upper edge catches some.
pub fn rim(e: El) -> El {
    match look() {
        Look::Lamp => e.border_gradient(1.0, ink().alpha(0.30), ink().alpha(0.06)),
        Look::Glass => e.border_gradient(1.0, Color::WHITE.alpha(0.42), Color::WHITE.alpha(0.09)),
        _ => e.border(1.0, line_2()),
    }
}

/// A surface in `color`, with a little of the light from above.
pub fn face(e: El, color: Color) -> El {
    let e = e.fill(color);
    match shine() {
        Some((top, bottom)) => e.gradient(top, bottom),
        None => e,
    }
}

/// What lies on every surface, at its top and at its bottom.
pub fn shine() -> Option<(Color, Color)> {
    match look() {
        Look::Lamp => Some((Color::srgba(0xFFF1D60D), Color::srgba(0x00000038))),
        Look::Glass => Some((Color::srgba(0xFFFFFF13), Color::srgba(0xFFFFFF03))),
        _ => None,
    }
}

/// A button that lies on a thing, and a line of it under the pointer. The paper shows through.
pub fn soft() -> Color {
    if look().is_paper() { ink().alpha(0.07) } else { raised() }
}

/// The same button under the pointer.
pub fn soft_hover() -> Color {
    if look().is_paper() { ink().alpha(0.13) } else { raised().mix(Color { a: raised().a, ..ink() }, 0.01) }
}

/// Something that floats above everything else: a bar, a panel or a message.
pub fn over(e: El, color: Color) -> El {
    let e = rim(face(lift(e), color));
    if look() == Look::Glass { e.backdrop_blur(14.0) } else { e }
}

/// Lights up, on the looks where something can.
pub fn glow(e: El, color: Color, blur: f32) -> El {
    match look() {
        Look::Lamp | Look::Kracked => e.shadow(0.0, blur, color.alpha(0.42)),
        Look::Glass => e.shadow(0.0, blur, color.alpha(0.26)),
        _ => e,
    }
}

/// What lies under a label's word.
pub fn chip_fill(color: Color) -> Color {
    match look() {
        Look::Lamp => Color::BLACK.alpha(0.32),
        Look::Glass => Color::srgb(0x04101A).alpha(0.45),
        Look::Blueprint => Color::srgb(0x04182F).alpha(0.55),
        _ => color.alpha(0.12),
    }
}

/// A label's word on its own tint.
pub fn chip(words: &str, color: Color) -> El {
    let word = text(words.to_string()).font(SMALL).color(color);
    if look() == Look::Lamp {
        // A little light, as on a machine.
        return row().h(22.0).px(8.0).gap(7.0).items_center().radius(6.0).fill(chip_fill(color))
            .child(glow(el().size(6.0, 6.0).radius(3.0).fill(color), color, 9.0)).child(word);
    }
    el().h(22.0).px(8.0).center().radius(6.0).fill(chip_fill(color)).child(word)
}

/// What a button that is not pressed is made of.
fn on_bar() -> Color {
    match look() {
        Look::Bench | Look::Paper | Look::Kopitiam => panel_2(),
        Look::Blueprint | Look::Kracked => Color::WHITE.alpha(0.05),
        Look::Lamp => Color::BLACK.alpha(0.18),
        Look::Glass => Color::WHITE.alpha(0.05),
    }
}

/// A button for a bar on the board: an icon, words, or both.
pub fn tool(key: impl Into<String>, name: impl Into<String>) -> El {
    row().key(key.into()).role("button").label(name.into()).focusable(true).h(44.0).min_w(44.0).px(12.0).gap(8.0)
        .items_center().justify_center().radius(10.0).fill(on_bar()).hover_fill(raised())
        .press_scale(0.96).motion(SNAPPY).cursor(Cursor::Pointer).press_on_return()
}

pub fn icon_tool(key: impl Into<String>, name: impl Into<String>, i: &'static Icon) -> El {
    let name = name.into();
    tool(key, name.clone()).px(12.0).help(name).child(icon(i, 20.0).color(ink()))
}

/// The one button that matters most.
pub fn main_tool(key: impl Into<String>, name: impl Into<String>) -> El {
    glow(tool(key, name).px(16.0).fill(green()).hover_fill(green_bright()), green(), 22.0)
}

/// The surface of a bar that floats above the board. It keeps its own touches.
pub fn bar(key: &'static str, name: &'static str) -> El {
    over(row().key(key).role("toolbar").label(name), panel()).no_window_drag().padding(6.0).gap(4.0)
        .items_center().radius(RADIUS + 2.0)
}
