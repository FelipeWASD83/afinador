//! "Otimizar": every item by category, with a check box each, a check box per category and "Otimizar tudo".

use super::App;
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::job::Op;
use afinador_core::model::{Benefit, Category, Item, Kind, Restart, Risk, State};
use egui::{FontId, RichText, Ui};

pub fn cat_name(c: Category, en: bool) -> &'static str {
    match (c, en) {
        (Category::Games, false) => "Jogos",
        (Category::Games, true) => "Games",
        (Category::Background, false) => "Windows em segundo plano",
        (Category::Background, true) => "Windows in the background",
        (Category::Apps, false) => "Apps que vêm com o Windows",
        (Category::Apps, true) => "Apps that ship with Windows",
        (Category::Privacy, false) => "Privacidade",
        (Category::Privacy, true) => "Privacy",
        (Category::Cleanup, false) => "Limpeza",
        (Category::Cleanup, true) => "Cleanup",
    }
}

fn cat_note(c: Category, en: bool) -> &'static str {
    match (c, en) {
        (Category::Games, false) => "O que muda FPS e estabilidade de verdade. O plano de energia aparece aqui mas não vem marcado: meça antes.",
        (Category::Games, true) => "What actually changes FPS and steadiness. The power plan is here but unticked: measure first.",
        (Category::Background, false) => "Coisas do Windows que ficam rodando sem você pedir.",
        (Category::Background, true) => "Windows parts that keep running without being asked.",
        (Category::Apps, false) => "Sai desta conta e da instalação do Windows (conta nova não ganha de novo). Desfazer abre a página do app na Loja. Loja, Xbox e Game Pass, Game Bar, Calculadora, Fotos, Bloco de Notas, Paint, Ferramenta de Captura, Terminal, Câmera, Edge e WebView2 nunca saem.",
        (Category::Apps, true) => "Leaves this account and the Windows image (new accounts don't get it again). Undo opens the app's Store page. Store, Xbox and Game Pass, Game Bar, Calculator, Photos, Notepad, Paint, Snipping Tool, Terminal, Camera, Edge and WebView2 never leave.",
        (Category::Privacy, false) => "Telemetria no mínimo e anúncios desligados, sem quebrar o Windows Update.",
        (Category::Privacy, true) => "Telemetry at the minimum and ads off, without breaking Windows Update.",
        (Category::Cleanup, false) => "Limpeza não tem desfazer: o app mostra o tamanho e pergunta antes. Cache de shader nunca é apagado.",
        (Category::Cleanup, true) => "Cleanup cannot be undone: the app shows the size and asks first. Shader caches are never deleted.",
    }
}

fn benefit_name(b: Benefit, en: bool) -> &'static str {
    match (b, en) {
        (Benefit::Fps, _) => "FPS",
        (Benefit::Background, false) => "Segundo plano",
        (Benefit::Background, true) => "Background",
        (Benefit::Ram, _) => "RAM",
        (Benefit::Privacy, false) => "Privacidade",
        (Benefit::Privacy, true) => "Privacy",
        (Benefit::Disk, false) => "Disco",
        (Benefit::Disk, true) => "Disk",
    }
}

pub fn state_chip(ui: &mut Ui, s: Option<&State>, en: bool, one_way: bool) {
    match s {
        None => {
            ui.add(egui::Spinner::new().size(14.0).color(INK3));
        }
        Some(State::Applied) => chip_icon(ui, ic::CHECK, if one_way { if en { "Done recently" } else { "Feito há pouco" } } else if en { "Applied" } else { "Aplicado" }, GOOD),
        Some(State::Partial) => chip(ui, if en { "Partly" } else { "Em parte" }, WARN),
        Some(State::NotApplied) => chip(ui, if en { "Not applied" } else { "Não aplicado" }, INK2),
        Some(State::NotApplicable(_)) => chip(ui, if en { "Does not apply" } else { "Não se aplica" }, INK3),
        Some(State::Error(_)) => chip(ui, if en { "Could not read" } else { "Não deu para ler" }, BAD),
    }
}

fn can_apply(s: Option<&State>) -> bool {
    matches!(s, Some(State::NotApplied | State::Partial))
}

fn can_undo(i: &Item, s: Option<&State>) -> bool {
    !i.one_way && i.undoable() && matches!(s, Some(State::Applied | State::Partial))
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    let items = app.items.clone();
    let pending: Vec<String> = items
        .iter()
        .filter(|i| app.selected.contains(i.id.as_ref()) && can_apply(app.states.get(i.id.as_ref())))
        .map(|i| i.id.to_string())
        .collect();
    let rec: Vec<&Item> = items.iter().filter(|i| i.recommended).collect();
    let rec_done = rec.iter().filter(|i| matches!(app.states.get(i.id.as_ref()), Some(State::Applied | State::NotApplicable(_)))).count();

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            h1(ui, app.t("Otimizar", "Optimize"));
            sub(ui, app.t(
                "Cada item diz o que faz, por que ajuda e o risco. Tudo guarda o valor de antes e tem desfazer, menos a limpeza.",
                "Each item says what it does, why it helps and the risk. Everything keeps the value it had and can be undone, except cleanup.",
            ));
        });
    });
    ui.add_space(16.0);
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                let msg = if app.checking && !app.first_check_done {
                    app.t("Conferindo o que já está aplicado…", "Checking what is already applied…").to_string()
                } else if en {
                    format!("{rec_done} of {} recommended items are already done", rec.len())
                } else {
                    format!("{rec_done} de {} recomendados já estão feitos", rec.len())
                };
                ui.label(RichText::new(msg).font(FontId::new(22.0, theme::brand())));
                small(
                    ui,
                    app.t(
                        "\"Otimizar tudo\" aplica o que está marcado. Antes, o Windows cria um ponto de restauração e o Afinador guarda o valor original de cada coisa.",
                        "\"Optimize all\" applies what is ticked. Before that, Windows makes a restore point and the Afinador keeps the original value of each thing.",
                    ),
                    INK2,
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = if en { format!("Optimize all ({})", pending.len()) } else { format!("Otimizar tudo ({})", pending.len()) };
                if primary_enabled(ui, !pending.is_empty() && app.busy.is_none(), &label).clicked() {
                    let ops: Vec<Op> = pending.iter().map(|id| Op::Apply(id.clone())).collect();
                    let labels = ops.iter().map(|o| app.op_label(o)).collect();
                    app.start(ops, labels);
                }
                if button_icon(ui, ic::REFRESH, app.t("Conferir de novo", "Check again")).clicked() {
                    app.recheck();
                }
                if app.checking {
                    ui.add(egui::Spinner::new().size(16.0).color(INK3));
                }
            });
        });
    });
    ui.add_space(14.0);

    // fixed column plans, Games always first; the long lists (apps, privacy) get their own column when it fits
    let width = ui.available_width();
    use Category as C;
    let columns: Vec<Vec<Category>> = if width > 2500.0 {
        vec![vec![C::Games, C::Background, C::Cleanup], vec![C::Privacy], vec![C::Apps]]
    } else if width > 1500.0 {
        vec![vec![C::Games, C::Background, C::Privacy], vec![C::Apps, C::Cleanup]]
    } else {
        vec![Category::ALL.to_vec()]
    };
    let cols = columns.len();
    ui.columns(cols, |uis| {
        for (k, ui) in uis.iter_mut().enumerate() {
            for c in columns[k].clone() {
                category(app, ui, c);
                ui.add_space(14.0);
            }
        }
    });
}

fn category(app: &mut App, ui: &mut Ui, c: Category) {
    let en = app.en;
    let items = app.items.clone();
    let list: Vec<&Item> = items.iter().filter(|i| i.category == c).collect();
    card(ui, |ui| {
        let selectable: Vec<String> = list.iter().filter(|i| can_apply(app.states.get(i.id.as_ref()))).map(|i| i.id.to_string()).collect();
        let done = list.iter().filter(|i| matches!(app.states.get(i.id.as_ref()), Some(State::Applied))).count();
        ui.horizontal(|ui| {
            let n_sel = selectable.iter().filter(|id| app.selected.contains(*id)).count();
            let mut all = !selectable.is_empty() && n_sel == selectable.len();
            let r = check(ui, !selectable.is_empty(), &mut all, n_sel > 0 && n_sel < selectable.len());
            if r.changed() {
                for id in &selectable {
                    if all {
                        app.selected.insert(id.clone());
                    } else {
                        app.selected.remove(id);
                    }
                }
            }
            h2(ui, cat_name(c, en));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                small(ui, &if en { format!("{done} of {} applied", list.len()) } else { format!("{done} de {} aplicados", list.len()) }, INK3);
            });
        });
        small(ui, cat_note(c, en), INK2);
        ui.add_space(8.0);
        for i in list {
            divider(ui);
            if c == Category::Apps && matches!(i.kind, Kind::App(_)) {
                app_row(app, ui, i);
            } else {
                row(app, ui, i);
            }
        }
    });
}

fn checkbox(app: &mut App, ui: &mut Ui, i: &Item, enabled: bool) {
    let id = i.id.to_string();
    let mut on = app.selected.contains(&id) && enabled;
    if check(ui, enabled, &mut on, false).changed() {
        if on {
            app.selected.insert(id);
        } else {
            app.selected.remove(&id);
        }
    }
}

fn actions(app: &mut App, ui: &mut Ui, i: &Item) {
    let s = app.states.get(i.id.as_ref()).cloned();
    let busy = app.busy.is_some();
    if can_undo(i, s.as_ref()) {
        let label = if matches!(i.kind, Kind::App(_)) { app.t("Instalar de novo", "Reinstall") } else { app.t("Desfazer", "Undo") };
        if ui.add_enabled_ui(!busy, |ui| button_icon(ui, ic::UNDO, label)).inner.clicked() {
            let op = Op::Undo(i.id.to_string());
            let l = app.op_label(&op);
            app.start(vec![op], vec![l]);
        }
    }
    if can_apply(s.as_ref()) {
        let label = if i.one_way {
            app.t("Limpar", "Clean")
        } else if matches!(i.kind, Kind::App(_)) {
            app.t("Remover", "Remove")
        } else {
            app.t("Aplicar", "Apply")
        };
        if ui.add_enabled_ui(!busy, |ui| button(ui, label)).inner.clicked() {
            let op = Op::Apply(i.id.to_string());
            let l = app.op_label(&op);
            app.start(vec![op], vec![l]);
        }
    }
    state_chip(ui, s.as_ref(), app.en, i.one_way);
}

fn row(app: &mut App, ui: &mut Ui, i: &Item) {
    let en = app.en;
    let s = app.states.get(i.id.as_ref()).cloned();
    let na = matches!(s, Some(State::NotApplicable(_)));
    let t = i.text(en);
    ui.horizontal(|ui| {
        checkbox(app, ui, i, can_apply(s.as_ref()));
        ui.vertical(|ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t.name.as_ref()).font(FontId::new(16.0, theme::bold())).color(if na { INK3 } else { INK }));
                if i.recommended {
                    chip(ui, app.t("recomendado", "recommended"), GOOD);
                }
            });
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| actions(app, ui, i));
    });
    ui.horizontal(|ui| {
        ui.add_space(34.0);
        ui.vertical(|ui| {
            ui.label(RichText::new(t.what.as_ref()).size(14.0).color(if na { INK3 } else { INK2 }));
            ui.label(RichText::new(t.why.as_ref()).size(13.0).color(INK3));
            ui.horizontal_wrapped(|ui| {
                for b in i.benefits {
                    chip(ui, benefit_name(*b, en), INK2);
                }
                let (rc, rl) = match i.risk {
                    Risk::Low => (INK2, app.t("risco baixo", "low risk")),
                    Risk::Medium => (WARN, app.t("risco médio", "medium risk")),
                    Risk::High => (BAD, app.t("risco alto", "high risk")),
                };
                chip(ui, rl, rc);
                match i.restart {
                    Restart::Reboot => chip(ui, app.t("reiniciar", "restart"), INFO),
                    Restart::SignOut => chip(ui, app.t("sair e entrar", "sign out and in"), INFO),
                    Restart::None => {}
                }
                if i.admin {
                    chip_icon(ui, ic::SHIELD, app.t("administrador", "administrator"), INK3);
                }
                if i.one_way {
                    chip(ui, app.t("sem desfazer", "no undo"), WARN);
                }
                if !i.source.is_empty() && ui.add(egui::Label::new(RichText::new(app.t("fonte", "source")).size(12.5).color(INFO).underline()).sense(egui::Sense::click())).clicked() {
                    let _ = afinador_core::shell::open(i.source);
                }
            });
            ui.label(RichText::new(t.risk.as_ref()).size(12.5).color(INK3));
            if let Some(d) = app.details.get(i.id.as_ref()) {
                ui.label(RichText::new(d.get(en)).size(13.0).color(INFO));
            }
            match &s {
                Some(State::NotApplicable(why)) => {
                    ui.label(RichText::new(why.get(en)).size(13.0).color(INK2));
                }
                Some(State::Error(e)) => {
                    ui.label(RichText::new(e.get(en)).size(13.0).color(BAD));
                }
                _ => {}
            }
        });
    });
    ui.add_space(6.0);
}

fn app_row(app: &mut App, ui: &mut Ui, i: &Item) {
    let en = app.en;
    let s = app.states.get(i.id.as_ref()).cloned();
    let na = matches!(s, Some(State::NotApplicable(_)));
    ui.horizontal(|ui| {
        checkbox(app, ui, i, can_apply(s.as_ref()));
        ui.label(RichText::new(i.text(en).name.as_ref()).font(FontId::new(15.0, theme::bold())).color(if na { INK3 } else { INK }));
        if !i.recommended {
            chip(ui, app.t("opcional", "optional"), INK3);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| actions(app, ui, i));
    });
    if matches!(s, Some(State::Partial)) {
        ui.horizontal(|ui| {
            ui.add_space(34.0);
            small(ui, app.t("Saiu desta conta, mas continua na instalação do Windows.", "Gone from this account, still in the Windows image."), WARN);
        });
    }
}
