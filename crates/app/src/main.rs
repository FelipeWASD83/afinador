//! Afinador: Windows 11 tune-up for games and free memory. Opens without admin; asks for it (one UAC prompt per
//! batch) only to apply or undo. See README.md.

#![windows_subsystem = "windows"]

mod cli;
mod settings;
mod theme;
mod ui;
mod update;
mod widgets;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(code) = cli::run(&args) {
        std::process::exit(code);
    }
    ui::run(&args);
}
