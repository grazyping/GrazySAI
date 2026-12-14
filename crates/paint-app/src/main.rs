//! Точка входа настольной программы. Общая часть и Android-вход — в `lib.rs`.
#![cfg_attr(windows, windows_subsystem = "windows")]

fn main() -> eframe::Result {
    grazysai::run_desktop()
}
