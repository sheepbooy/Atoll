use super::*;

#[test]
fn tray_contains_only_show_and_quit() {
    assert_eq!(
        tray_menu_entries(),
        [("show", "Show Atoll"), ("quit", "Quit")]
    );
}

#[test]
fn windows_tray_reset_pet_label_is_present() {
    assert_eq!(windows_reset_pet_menu_label(), "Reset Pet Position");
}
