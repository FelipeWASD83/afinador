//! "Diagnóstico": what the Afinador only reads and explains (BIOS, hardware, antivirus). Never changed here.

use super::App;
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::diag::Level;
use egui::{FontId, RichText, Ui};

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            h1(ui, app.t("Diagnóstico", "Diagnostics"));
            sub(ui, app.t(
                "Coisas que o Afinador só lê e explica: tela, placa de vídeo, memória, disco, antivírus. Nada aqui é mudado pelo app; quando dá para resolver, o botão abre o lugar certo do Windows.",
                "Things the Afinador only reads and explains: display, graphics card, memory, disk, antivirus. The app changes none of this; when it can be fixed, the button opens the right place in Windows.",
            ));
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if button_icon(ui, ic::REFRESH, app.t("Ler de novo", "Read again")).clicked() {
                app.load_diags();
            }
            if app.diags_loading {
                ui.add(egui::Spinner::new().size(16.0).color(INK3));
            }
        });
    });
    ui.add_space(16.0);
    let Some(list) = app.diags.clone() else {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(18.0).color(INK));
                ui.label(app.t("Lendo o hardware…", "Reading the hardware…"));
            });
        });
        return;
    };
    let warn = list.iter().filter(|d| d.level == Level::Warn).count();
    if warn > 0 {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(icon(ic::WARNING, 18.0, WARN));
                ui.label(RichText::new(if en { format!("{warn} thing(s) worth a look") } else { format!("{warn} coisa(s) para olhar") }).font(FontId::new(20.0, theme::brand())));
            });
        });
        ui.add_space(12.0);
    }
    let width = ui.available_width();
    let cols = ((width / 560.0).floor() as usize).clamp(1, 5);
    // warnings first, then the rest in the order read
    let mut sorted = list.clone();
    sorted.sort_by_key(|d| match d.level {
        Level::Warn => 0,
        Level::Unknown => 1,
        Level::Info => 2,
        Level::Ok => 3,
    });
    ui.columns(cols, |uis| {
        for (k, d) in sorted.iter().enumerate() {
            let ui = &mut uis[k % cols];
            card(ui, |ui| {
                let (ic_, col) = match d.level {
                    Level::Ok => (ic::CHECK, GOOD),
                    Level::Warn => (ic::WARNING, WARN),
                    Level::Info => (ic::INFO, INFO),
                    Level::Unknown => (ic::INFO, INK3),
                };
                ui.horizontal(|ui| {
                    ui.label(icon(ic_, 16.0, col));
                    ui.label(RichText::new(d.title.get(en)).font(FontId::new(16.5, theme::bold())));
                });
                ui.label(RichText::new(d.text.get(en)).size(14.0).color(INK2));
                if let Some(target) = &d.open {
                    ui.add_space(4.0);
                    if button_icon(ui, ic::OPEN, if en { "Open" } else { "Abrir" }).clicked() {
                        let _ = afinador_core::shell::open(target);
                    }
                }
            });
            ui.add_space(12.0);
        }
    });
}
