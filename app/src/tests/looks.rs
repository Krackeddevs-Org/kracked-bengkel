use bengkel_kit::theme::{Look, look};

use super::*;

const RADIO: &str = "radio";

fn open_settings(s: &mut Screen) {
    s.click("more-button");
    s.0.click_by_role("menuitem", "Look and controls");
    s.wait(0.6);
}

#[test]
fn a_look_is_chosen_beside_the_board_and_worn_again_next_time() {
    let mut s = Screen::first(LAPTOP);
    crate::looks::wear();
    assert_eq!(look(), Look::Bench);
    let board = write(s.state().board.desk());
    open_settings(&mut s);
    for l in Look::ALL.into_iter().rev().chain([Look::Glass]) {
        s.0.click_by_role(RADIO, l.name());
        s.wait(0.5);
        assert_eq!(look(), l);
        // Still there, to try the next one.
        assert!(s.0.find_by_role(RADIO, "Lamp").is_ok());
    }
    s.key(Key::Escape);
    assert!(s.0.find_by_role(RADIO, "Lamp").is_err());

    let s = Screen::again(PHONE);
    bengkel_kit::theme::set_look(Look::Bench);
    crate::looks::wear();
    assert_eq!(look(), Look::Glass);
    // How it looks is no part of the board, and there is nothing to undo.
    assert_eq!(write(s.state().board.desk()), board);
    assert!(!s.state().board.can_undo());
}

#[test]
fn the_keyboard_chooses_a_look() {
    let mut s = Screen::first(PHONE);
    crate::looks::wear();
    s.click("more-button");
    s.key(Key::End);
    s.key(Key::Enter);
    s.act(|_, tx| tx.focus("look-Glass", true));
    s.wait(0.2);
    s.key(Key::Enter);
    assert_eq!(look(), Look::Glass);
}
