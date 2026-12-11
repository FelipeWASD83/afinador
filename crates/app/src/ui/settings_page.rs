//! "Ajustes": language, restore point, undo everything, updates, data folder.

use super::{App, Confirm, Msg};
use crate::theme::{self, ic, *};
use crate::widgets::*;
use egui::{FontId, RichText, Ui};

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    h1(ui, app.t("Ajustes", "Settings"));
    ui.add_space(16.0);
    let wide = ui.available_width() > 1500.0;
    let left = |app: &mut App, ui: &mut Ui| {
        card(ui, |ui| {
            h2(ui, app.t("Idioma", "Language"));
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (v, pt, e) in [("auto", "Igual ao Windows", "Same as Windows"), ("pt", "Português", "Português"), ("en", "English", "English")] {
                    let on = app.settings.language == v;
                    let b = egui::Button::new(RichText::new(if en { e } else { pt }).font(FontId::new(14.0, theme::bold())).color(if on { egui::Color32::BLACK } else { INK2 }))
                        .fill(if on { INK } else { WELL })
                        .corner_radius(egui::CornerRadius::same(255))
                        .min_size(egui::vec2(0.0, 32.0));
                    if ui.add(b).clicked() {
                        app.settings.language = v.into();
                        app.settings.save();
                        app.en = app.settings.english();
                    }
                }
            });
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            h2(ui, app.t("Segurança", "Safety"));
            ui.add_space(4.0);
            let label = app.t("Criar um ponto de restauração antes de aplicar", "Create a restore point before applying");
            ui.horizontal(|ui| {
                if check(ui, true, &mut app.settings.restore_point, false).changed() {
                    app.settings.save();
                }
                ui.label(label);
            });
            let prot = afinador_core::restore::protection_on();
            small(
                ui,
                &if prot {
                    app.t("Proteção do Sistema: ligada.", "System Protection: on.").to_string()
                } else {
                    app.t("Proteção do Sistema: desligada. O app pergunta se quer ligar na hora de aplicar.", "System Protection: off. The app asks whether to turn it on when you apply.").to_string()
                },
                if prot { GOOD } else { WARN },
            );
            ui.add_space(10.0);
            small(ui, app.t(
                "O Afinador guarda o valor original de tudo que muda, e cada item desfaz sozinho. Este botão desfaz tudo de uma vez (menos limpeza, que não volta).",
                "The Afinador keeps the original value of everything it changes, and each item undoes on its own. This button undoes it all at once (except cleanup, which cannot come back).",
            ), INK2);
            ui.add_space(4.0);
            let n = app.store.items.len() + app.store.startup.len();
            let label = if en { format!("Undo everything ({n})") } else { format!("Desfazer tudo ({n})") };
            if ui.add_enabled_ui(n > 0 && app.busy.is_none(), |ui| button_icon(ui, ic::UNDO, &label)).inner.clicked() {
                app.confirm = Some(Confirm::UndoAll);
            }
        });
    };
    let right = |app: &mut App, ui: &mut Ui| {
        card(ui, |ui| {
            h2(ui, app.t("Atualização", "Updates"));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{} {}", app.t("Versão instalada:", "Installed version:"), env!("CARGO_PKG_VERSION"))).color(INK2));
            let u = &app.update;
            if u.checking {
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(14.0).color(INK3));
                    small(ui, app.t("Procurando…", "Looking…"), INK3);
                });
            } else if let Some(a) = &u.available {
                match (&a.latest, a.newer) {
                    (Some(v), true) => {
                        ui.label(RichText::new(format!("{} {v}", app.t("Versão nova:", "New version:"))).color(GOOD));
                        if let Some(n) = &a.notes {
                            ui.label(RichText::new(n).size(13.0).color(INK2));
                        }
                    }
                    (Some(_), false) => small(ui, app.t("Você está na versão mais nova.", "You have the newest version."), INK2),
                    (None, _) => small(ui, app.t("Nenhuma versão publicada ainda.", "No version published yet."), INK2),
                }
            }
            if let Some(e) = &u.error {
                small(ui, e, BAD);
            }
            if let Some(p) = &u.saved {
                small(ui, &format!(
                    "{} {}. {}",
                    app.t("Baixado e conferido em", "Downloaded and checked in"),
                    p.display(),
                    app.t("Descompacte e rode o install.ps1 dele (clique direito > Executar com o PowerShell).", "Unzip it and run its install.ps1 (right click > Run with PowerShell)."),
                ), GOOD);
            }
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let busy = app.update.checking || app.update.downloading;
                if ui.add_enabled_ui(!busy, |ui| button_icon(ui, ic::REFRESH, app.t("Procurar atualização", "Check for updates"))).inner.clicked() {
                    start_check(app);
                }
                if app.update.newer() && ui.add_enabled_ui(!busy, |ui| button_icon(ui, ic::DOWNLOAD, app.t("Baixar e conferir", "Download and check"))).inner.clicked() {
                    app.update.downloading = true;
                    let tx = app.tx.clone();
                    let ctx = app.ctx.clone();
                    std::thread::spawn(move || {
                        let r = crate::update::download();
                        let _ = tx.send(Msg::Update(crate::update::Msg::Downloaded(r)));
                        ctx.request_repaint();
                    });
                }
            });
        });
        ui.add_space(12.0);
        card(ui, |ui| {
            h2(ui, app.t("Dados", "Data"));
            ui.add_space(4.0);
            let dir = afinador_core::paths::data_dir();
            small(ui, &format!(
                "{} {}",
                app.t("Valores originais (para desfazer), ajustes e medições ficam em", "Original values (for undo), settings and measurements live in"),
                dir.display()
            ), INK2);
            if button_icon(ui, ic::OPEN, app.t("Abrir a pasta", "Open the folder")).clicked() {
                let _ = afinador_core::shell::open(&dir.to_string_lossy());
            }
        });
    };
    if wide {
        ui.columns(2, |uis| {
            let (a, b) = uis.split_at_mut(1);
            left(app, &mut a[0]);
            right(app, &mut b[0]);
        });
    } else {
        left(app, ui);
        ui.add_space(12.0);
        right(app, ui);
    }
}

pub fn start_check(app: &mut App) {
    if app.update.checking {
        return;
    }
    app.update.checking = true;
    let tx = app.tx.clone();
    let ctx = app.ctx.clone();
    std::thread::spawn(move || {
        let r = crate::update::check();
        let _ = tx.send(Msg::Update(crate::update::Msg::Checked(r)));
        ctx.request_repaint();
    });
}
