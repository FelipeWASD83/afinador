//! "O que não fazemos e por quê": what never enters, not even as an option.

use super::App;
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::catalog;
use egui::{FontId, RichText, Ui};

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    h1(ui, app.t("O que não fazemos e por quê", "What we don't do, and why"));
    sub(ui, app.t(
        "Nada disto aparece como opção no Afinador. Ou é perigoso demais, ou não tem medição que mostre ganho (é placebo).",
        "None of this shows up as an option in the Afinador. It is either too dangerous or has no measurement showing a gain (placebo).",
    ));
    ui.add_space(16.0);
    let list = catalog::excluded();
    let wide = ui.available_width() > 1400.0;
    let section = |ui: &mut Ui, forbidden: bool| {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(icon(if forbidden { ic::BLOCKED } else { ic::INFO }, 18.0, if forbidden { BAD } else { INK2 }));
                h2(ui, if forbidden { app.t("Perigoso ou proibido", "Dangerous or forbidden") } else { app.t("Placebo ou sem evidência", "Placebo or no evidence") });
            });
            ui.add_space(6.0);
            for (k, x) in list.iter().filter(|x| x.forbidden == forbidden).enumerate() {
                if k > 0 {
                    divider(ui);
                }
                let (t, why) = if en { x.en } else { x.pt };
                ui.label(RichText::new(t).font(FontId::new(16.0, theme::bold())));
                ui.label(RichText::new(why).size(14.0).color(INK2));
                ui.add_space(4.0);
            }
        });
    };
    if wide {
        ui.columns(2, |uis| {
            section(&mut uis[0], true);
            section(&mut uis[1], false);
        });
    } else {
        section(ui, true);
        ui.add_space(12.0);
        section(ui, false);
    }
}
