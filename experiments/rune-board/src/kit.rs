//! A trial of rune-kit, Rune's ready-made controls, in KrackedDevs' look. Built only with the `kit`
//! feature, to see how they look and work, and what they add to the download.

use rune::{Color, El, LiveRegion, Tx, col, row, text};
use rune_kit::{
    Button, ButtonMetrics, ButtonVariant, BySize, Checkbox, CheckboxColors, Combobox,
    ComboboxOption, ComboboxState, Dialog, Field, FieldMetrics, Kit, Menu, MenuItem, MenuState,
    PaletteFocus, PaletteSeed, PopupRowMetrics, Radius, SegmentedControl, Slider,
    StandardSwitchMetrics, Switch, TextInput, Toast, ToastRegion,
};

use crate::{State, theme::*};

pub struct Trial {
    owner: ComboboxState,
    owner_id: String,
    menu: MenuState,
    asking: bool,
    told: bool,
    sync: bool,
    done: bool,
    view: usize,
    size: f32,
    name: rune::TextEdit,
}

impl Default for Trial {
    fn default() -> Self {
        Self {
            owner: ComboboxState::default(),
            owner_id: String::new(),
            menu: MenuState::default(),
            asking: false,
            told: false,
            sync: true,
            done: false,
            view: 0,
            size: 0.4,
            name: rune::TextEdit::new("Launch plan"),
        }
    }
}

const PEOPLE: [(&str, &str); 6] = [
    ("aisyah", "Aisyah"),
    ("farid", "Farid"),
    ("mei", "Mei Ling"),
    ("kumar", "Kumar"),
    ("sofea", "Sofea"),
    ("jin", "Jin Hao"),
];

/// rune-kit in our colours, corners and sizes. Controls are 44 points tall: a finger's width.
/// `with_touch_controls` makes the rest that tall too: closed pickers, rows, switches and boxes.
pub fn kit() -> Kit {
    let mut k = Kit::from_palette_focus(
        PaletteSeed { bg: bg(), fg: ink(), accent: green() },
        PaletteFocus::Custom(green_bright()),
    );
    k.c.layer_01 = panel_2();
    k.c.bg_button_neutral = raised();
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
    k.metrics.popup_row = Some(PopupRowMetrics { height: 36.0, ..PopupRowMetrics::kit(&k) });
    k.metrics.checkbox = Some(CheckboxColors {
        fill: green(),
        border: green(),
        mark: on_green(),
        size: 20.0,
        radius: 6.0,
        ..CheckboxColors::kit(&k)
    });
    k.metrics.standard_switch = Some(StandardSwitchMetrics {
        track_width: 40.0,
        track_height: 24.0,
        thumb: 18.0,
        inset: 3.0,
    });
    k.motion.control = SNAPPY;
    k.motion.overlay = SNAPPY;
    k.with_fill_fields(true).with_touch_controls(true).legible_text()
}

fn heading(words: &'static str) -> El {
    text(words).font(TITLE).color(ink()).role("heading").level(2)
}

fn told(s: &mut State, tx: &mut Tx) {
    s.kit.asking = false;
    s.kit.told = true;
    tx.announce("Board cleared", LiveRegion::Polite);
}

/// The panel, and in `layer` whatever floats above it.
pub fn panel(s: &State, k: &Kit, layer: &mut Vec<El>) -> El {
    let t = &s.kit;
    let people: Vec<_> = PEOPLE.iter().map(|(id, name)| ComboboxOption::new(*id, *name)).collect();
    let owner = Combobox::new("owner", &t.owner, &people, |s: &mut State| &mut s.kit.owner)
        .label("Owner")
        .placeholder("Pick someone")
        .search_placeholder("Search people")
        .empty_message("Nobody by that name")
        .current((!t.owner_id.is_empty()).then_some(t.owner_id.as_str()))
        .animate_filtering(true)
        // Three rows fit between the field and a phone's keyboard. A taller list opens
        // above the field, then jumps below it when a search leaves few names.
        .max_height(132.0)
        .on_choose(|s: &mut State, id, _| s.kit.owner_id = id.into())
        .build(k, layer);
    let more = Menu::new("more")
        .label("More")
        .open_state(&t.menu, |s: &mut State| &mut s.kit.menu)
        .trigger(Button::new("More").build(k).key("more-button"))
        .item(MenuItem::new("Duplicate").on_select(|s: &mut State| s.kit.told = false))
        .item(MenuItem::new("Copy link").on_select(|s: &mut State| s.kit.told = false))
        .separator()
        .item(MenuItem::new("Clear the board").danger(true).on_select(|s: &mut State| s.kit.asking = true))
        .build(k, layer);
    let buttons = row().w_full().padding(16.0).gap(8.0).justify_end()
        .child(Button::new("Keep it").variant(ButtonVariant::Ghost)
            .on_press(|s: &mut State| s.kit.asking = false).build(k).key("keep"))
        .child(Button::new("Clear it").variant(ButtonVariant::Contrast).on_press(told).build(k)
            .key("clear"));
    Dialog::new("ask", "Clear the board?").description("Cards go to the bin for 30 days.")
        .width(340.0).fit().open(t.asking).on_close(|s: &mut State| s.kit.asking = false)
        .child(buttons).build(k, layer);
    if t.told {
        let toast = Toast::new("told", "Board cleared").description("Undo it from the bin.")
            .on_close(|s: &mut State| s.kit.told = false).build(k);
        layer.push(ToastRegion::new().toast(toast).build(k));
    }
    let shadow = rune::Shadow { x: 0.0, y: 8.0, blur: 24.0, spread: -8.0, color: Color::BLACK, inset: false };
    // `no_window_drag` makes the panel keep its touches: without it they move the board behind.
    col().key("kit").role("group").label("Card settings").no_window_drag().w(340.0).padding(16.0).gap(16.0)
        .radius(RADIUS).fill(panel_2()).border(1.0, line_2()).box_shadow(shadow)
        .child(heading("Card settings"))
        .child(Field::new().label("Name").control(
            TextInput::new(&t.name).label("Name").on_edit(|s: &mut State| &mut s.kit.name)
                .build(k).key("name")).build(k))
        .child(Field::new().label("Owner").control(owner).build(k))
        .child(SegmentedControl::new(&["Board", "List", "Calendar"], Some(t.view)).key("shape")
            .label("View").segment_size(102.0, 40.0)
            .on_pick(|s: &mut State, i, _| s.kit.view = i).build(k))
        .child(Slider::new("size", t.size).range(0.0..=1.0).step(0.05).label("Text size").fill()
            .on_change(|s: &mut State, v, _| s.kit.size = v).build(k))
        .child(Switch::new(t.sync).key("sync").label("Sync to my account").standard()
            .track_on_color(green())
            .on_toggle(|s: &mut State| s.kit.sync = !s.kit.sync).build(k))
        .child(Checkbox::new(t.done).label("Mark as done")
            .on_toggle(|s: &mut State| s.kit.done = !s.kit.done).build(k).key("done"))
        .child(row().w_full().gap(8.0)
            .child(Button::new("Save").variant(ButtonVariant::Contrast)
                .on_press(|s: &mut State| s.kit.told = true).build(k).key("save"))
            .child(more))
}
