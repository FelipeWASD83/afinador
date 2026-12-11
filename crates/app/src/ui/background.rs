//! "Segundo plano": everything that opens by itself or keeps running, grouped by publisher, heaviest first.
//! "Otimizar tudo" never touches this list: every change here is one click of the person.

use super::{App, Confirm};
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::job::Op;
use afinador_core::reg::Hive;
use afinador_core::startup::{Action, Change, Class, Entry, Program, Source};
use egui::{FontId, RichText, Ui};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Filter {
    All,
    Autostart,
    Running,
}

pub fn source_text(src: &Source, en: bool) -> String {
    let hive = |h: &Hive| match (h, en) {
        (Hive::Lm, false) => "todos os usuários",
        (Hive::Lm, true) => "all users",
        (Hive::Cu, false) => "este usuário",
        (Hive::Cu, true) => "this user",
    };
    match src {
        Source::Run { hive: h, name, .. } => format!("{} ({}): {name}", if en { "Run key" } else { "Registro, Run" }, hive(h)),
        Source::RunOnce { hive: h, name, .. } => format!("{} ({}): {name}", if en { "RunOnce key" } else { "Registro, RunOnce" }, hive(h)),
        Source::RunPolicy { hive: h, name } => format!("{} ({}): {name}", if en { "Run policy" } else { "Política Run" }, hive(h)),
        Source::StartupFolder { common, file } => format!(
            "{}: {file}",
            match (common, en) {
                (true, false) => "Pasta Inicializar (todos)",
                (true, true) => "Startup folder (all users)",
                (false, false) => "Pasta Inicializar",
                (false, true) => "Startup folder",
            }
        ),
        Source::Task { path } => format!("{}: {path}", if en { "Scheduled task" } else { "Tarefa agendada" }),
        Source::Service { name } => format!("{}: {name}", if en { "Service" } else { "Serviço" }),
        Source::StoreTask { task, .. } => format!("{}: {task}", if en { "Store app startup" } else { "Início de app da Loja" }),
        Source::BrowserBackground { browser, setting } => {
            let what = match (setting.as_str(), en) {
                ("StartupBoostEnabled", false) => "Inicialização rápida",
                ("StartupBoostEnabled", true) => "Startup boost",
                (_, false) => "Continuar rodando depois de fechar",
                (_, true) => "Keep running after closing",
            };
            format!("{}: {what}", browser.name())
        }
    }
}

fn source_kind(src: &Source, en: bool) -> &'static str {
    match (src, en) {
        (Source::Run { .. } | Source::RunOnce { .. } | Source::RunPolicy { .. }, false) => "Registro",
        (Source::Run { .. } | Source::RunOnce { .. } | Source::RunPolicy { .. }, true) => "Registry",
        (Source::StartupFolder { .. }, false) => "Pasta Inicializar",
        (Source::StartupFolder { .. }, true) => "Startup folder",
        (Source::Task { .. }, false) => "Tarefa",
        (Source::Task { .. }, true) => "Task",
        (Source::Service { .. }, false) => "Serviço",
        (Source::Service { .. }, true) => "Service",
        (Source::StoreTask { .. }, false) => "App da Loja",
        (Source::StoreTask { .. }, true) => "Store app",
        (Source::BrowserBackground { .. }, false) => "Navegador",
        (Source::BrowserBackground { .. }, true) => "Browser",
    }
}

fn delayable(e: &Entry) -> bool {
    matches!(e.source, Source::Run { .. } | Source::StartupFolder { .. } | Source::Task { .. })
}

struct Group<'a> {
    title: String,
    ram: u64,
    cpu: f32,
    programs: Vec<&'a Program>,
}

fn visible(p: &Program, f: Filter) -> bool {
    match f {
        Filter::All => true,
        Filter::Autostart => p.autostarts() || p.entries.iter().any(|e| e.delayed_task.is_some()),
        Filter::Running => p.running,
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    h1(ui, app.t("Segundo plano", "Background"));
    sub(ui, app.t(
        "Tudo que abre sozinho com o Windows ou fica rodando, do mais pesado para o mais leve. RAM e CPU medidos agora, somando todos os processos de cada programa. Nada aqui é mexido pelo \"Otimizar tudo\".",
        "Everything that opens with Windows or keeps running, heaviest first. RAM and CPU measured now, adding up every process of each program. \"Optimize all\" never touches this list.",
    ));
    ui.add_space(16.0);
    let Some(inv) = app.inventory.take() else {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(18.0).color(INK));
                ui.label(app.t("Medindo os programas…", "Measuring programs…"));
            });
        });
        return;
    };

    let autostart: Vec<&Program> = inv.programs.iter().filter(|p| p.class != Class::Windows && p.autostarts()).collect();
    let auto_ram: u64 = autostart.iter().map(|p| p.ram).sum();
    card(ui, |ui| {
        ui.horizontal(|ui| {
            let stat = |ui: &mut Ui, big: String, label: &str| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(big).font(FontId::new(26.0, theme::brand())));
                    small(ui, label, INK2);
                });
                ui.add_space(36.0);
            };
            stat(ui, format!("{} / {}", app.ram(inv.ram_in_use), app.ram(inv.ram_total)), app.t("memória em uso", "memory in use"));
            stat(ui, autostart.len().to_string(), app.t("programas abrem com o Windows", "programs open with Windows"));
            stat(ui, app.ram(auto_ram), app.t("é o que eles usam agora", "is what they use now"));
            stat(ui, app.ram(inv.windows_ram), app.t("do próprio Windows (não dá para desligar)", "Windows itself (cannot be switched off)"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if button_icon(ui, ic::REFRESH, app.t("Medir de novo", "Measure again")).clicked() {
                    app.load_inventory();
                }
                if app.inventory_loading {
                    ui.add(egui::Spinner::new().size(16.0).color(INK3));
                }
            });
        });
        if !inv.windows_top.is_empty() {
            let top: Vec<String> = inv.windows_top.iter().take(6).map(|(n, b)| format!("{n} {}", app.ram(*b))).collect();
            small(ui, &format!("{} {}", app.t("Maiores do Windows:", "Biggest Windows parts:"), top.join(" · ")), INK3);
        }
    });
    ui.add_space(12.0);
    ui.horizontal(|ui| {
        for (f, pt, e) in [(Filter::All, "Tudo", "Everything"), (Filter::Autostart, "Abrem com o Windows", "Open with Windows"), (Filter::Running, "Rodando agora", "Running now")] {
            let on = app.bg_filter == f;
            let b = egui::Button::new(RichText::new(if en { e } else { pt }).font(FontId::new(14.0, theme::bold())).color(if on { egui::Color32::BLACK } else { INK2 }))
                .fill(if on { INK } else { SURFACE })
                .corner_radius(egui::CornerRadius::same(255))
                .min_size(egui::vec2(0.0, 32.0));
            if ui.add(b).clicked() {
                app.bg_filter = f;
            }
        }
        ui.add_space(20.0);
        small(ui, app.t("Abrir depois de", "Open after"), INK2);
        egui::ComboBox::from_id_salt("delay").selected_text(format!("{} min", app.delay_minutes)).show_ui(ui, |ui| {
            for m in [1u32, 2, 3, 5, 10] {
                ui.selectable_value(&mut app.delay_minutes, m, format!("{m} min"));
            }
        });
    });
    ui.add_space(10.0);

    // group by publisher (an antivirus suite's programs, NVIDIA's App, Broadcast and overlay...)
    let mut groups: Vec<Group> = Vec::new();
    for p in inv.programs.iter().filter(|p| p.class != Class::Windows && visible(p, app.bg_filter)) {
        let key = if p.publisher.trim().is_empty() { format!("\u{0}{}", p.key) } else { p.publisher.trim().to_lowercase() };
        match groups.iter_mut().find(|g| g.programs.first().map(|q| if q.publisher.trim().is_empty() { format!("\u{0}{}", q.key) } else { q.publisher.trim().to_lowercase() }) == Some(key.clone())) {
            Some(g) => {
                g.ram += p.ram;
                g.cpu += p.cpu;
                g.programs.push(p);
            }
            None => groups.push(Group { title: p.publisher.trim().to_string(), ram: p.ram, cpu: p.cpu, programs: vec![p] }),
        }
    }
    groups.sort_by(|a, b| b.ram.cmp(&a.ram));
    for g in groups.iter_mut() {
        g.programs.sort_by(|a, b| b.ram.cmp(&a.ram));
    }

    let mut actions: Vec<Act> = Vec::new();
    for g in &groups {
        card(ui, |ui| {
            if g.programs.len() > 1 {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&g.title).font(FontId::new(18.0, theme::brand())).color(INK));
                    small(ui, &format!("{} {}", g.programs.len(), app.t("programas", "programs")), INK3);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("{:.1}% CPU", g.cpu)).size(13.0).color(INK3));
                        ui.label(RichText::new(app.ram(g.ram)).font(FontId::new(17.0, theme::bold())));
                    });
                });
                ui.add_space(4.0);
            }
            for (k, p) in g.programs.iter().enumerate() {
                if k > 0 {
                    divider(ui);
                }
                program_row(app, ui, p, &mut actions);
            }
        });
        ui.add_space(8.0);
    }
    if groups.is_empty() {
        sub(ui, app.t("Nada nesse filtro.", "Nothing in this filter."));
    }
    drop(groups);
    drop(autostart);
    app.inventory = Some(inv);
    for a in actions {
        a.run(app);
    }
}

enum Act {
    Ops(Vec<Op>, Vec<String>),
    Close(String, Vec<u32>),
    Browser(afinador_core::startup::Browser),
    Toggle(String),
}

impl Act {
    fn run(self, app: &mut App) {
        match self {
            Act::Ops(ops, labels) => app.start(ops, labels),
            Act::Close(name, pids) => app.confirm = Some(Confirm::Close { name, pids }),
            Act::Browser(b) => {
                if let Err(e) = b.open_settings() {
                    app.toast = Some((afinador_core::model::Txt::new(e.clone(), e), false, std::time::Instant::now()));
                }
            }
            Act::Toggle(k) => {
                if !app.expanded.remove(&k) {
                    app.expanded.insert(k);
                }
            }
        }
    }
}

fn program_row(app: &App, ui: &mut Ui, p: &Program, acts: &mut Vec<Act>) {
    let en = app.en;
    let open = app.expanded.contains(&p.key);
    let width = ui.available_width();
    ui.horizontal(|ui| {
        match app.icons.get(&p.key) {
            Some(Some(t)) => {
                ui.add(egui::Image::new(t).fit_to_exact_size(egui::vec2(30.0, 30.0)));
            }
            _ => letter_icon(ui, &p.name, 30.0),
        }
        ui.add_space(4.0);
        let name_w = (width * 0.30).clamp(240.0, 640.0);
        ui.allocate_ui_with_layout(egui::vec2(name_w, 40.0), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(name_w);
            let r = ui
                .horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    ui.label(icon(if open { ic::DOWN } else { ic::RIGHT }, 10.0, INK3));
                    ui.add(egui::Label::new(RichText::new(&p.name).font(FontId::new(16.0, theme::bold()))).truncate())
                })
                .response
                .interact(egui::Sense::click());
            if r.clicked() {
                acts.push(Act::Toggle(p.key.clone()));
            }
            let pubs = if p.publisher.is_empty() { app.t("fabricante desconhecido", "unknown publisher").to_string() } else { p.publisher.clone() };
            ui.add(egui::Label::new(RichText::new(pubs).size(12.5).color(INK3)).truncate());
        });
        let chips_w = (width * 0.30).clamp(200.0, 760.0);
        ui.allocate_ui_with_layout(egui::vec2(chips_w, 40.0), egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true), |ui| {
            ui.set_width(chips_w);
            match p.class {
                Class::Antivirus => chip_icon(ui, ic::SHIELD, app.t("antivírus: o Afinador não mexe", "antivirus: the Afinador leaves it alone"), WARN),
                Class::Driver => chip(ui, app.t("ajudante de driver", "driver helper"), WARN),
                _ => {}
            }
            if p.with_windows {
                chip(ui, app.t("abriu com o Windows", "opened with Windows"), INFO);
            }
            if p.autostarts() {
                let mut kinds: Vec<&str> = p.entries.iter().filter(|e| e.enabled).map(|e| source_kind(&e.source, en)).collect();
                kinds.dedup();
                for k in kinds {
                    chip(ui, k, INK2);
                }
            } else if p.entries.iter().any(|e| e.delayed_task.is_some()) {
                chip_icon(ui, ic::CLOCK, app.t("abre depois", "opens later"), GOOD);
            } else if !p.entries.is_empty() {
                chip(ui, app.t("início desligado", "start switched off"), GOOD);
            }
            if p.tray {
                chip(ui, app.t("bandeja", "tray"), INK3);
            }
            if !p.running {
                chip(ui, app.t("parado agora", "not running now"), INK3);
            }
            if p.background_denied {
                chip(ui, app.t("segundo plano bloqueado", "background blocked"), GOOD);
            }
        });
        ui.allocate_ui_with_layout(egui::vec2(150.0, 40.0), egui::Layout::top_down(egui::Align::Max), |ui| {
            ui.set_width(150.0);
            ui.label(RichText::new(if p.running { app.ram(p.ram) } else { "—".into() }).font(FontId::new(17.0, theme::bold())));
            ui.label(RichText::new(format!("{:.1}% CPU", p.cpu)).size(12.5).color(INK3));
        });
        ui.add_space(14.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if p.class == Class::Antivirus {
                return;
            }
            let busy = app.busy.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                let on: Vec<&Entry> = p.entries.iter().filter(|e| e.enabled && e.switchable).collect();
                let back: Vec<&Entry> = p
                    .entries
                    .iter()
                    .filter(|e| e.switchable && (!e.enabled || e.delayed_task.is_some() || afinador_core::startup::changed_by_us(&app.store, e)))
                    .collect();
                if p.running && !p.pids.is_empty() && button_icon(ui, ic::CLOSE, app.t("Fechar agora", "Close now")).clicked() {
                    acts.push(Act::Close(p.name.clone(), p.pids.clone()));
                }
                if !back.is_empty() && on.is_empty() && button_icon(ui, ic::UNDO, app.t("Voltar a abrir com o Windows", "Open with Windows again")).clicked() {
                    let ops: Vec<Op> = back.iter().map(|e| Op::Startup(Change { entry: (*e).clone(), action: Action::Restore })).collect();
                    let labels = ops.iter().map(|_| p.name.clone()).collect();
                    acts.push(Act::Ops(ops, labels));
                }
                if !on.is_empty() && on.iter().all(|e| delayable(e)) {
                    let l = if en { format!("Open {} min later", app.delay_minutes) } else { format!("Abrir {} min depois", app.delay_minutes) };
                    if button_icon(ui, ic::CLOCK, &l).clicked() {
                        let ops: Vec<Op> = on.iter().map(|e| Op::Startup(Change { entry: (*e).clone(), action: Action::Delay { minutes: app.delay_minutes } })).collect();
                        let labels = ops.iter().map(|_| p.name.clone()).collect();
                        acts.push(Act::Ops(ops, labels));
                    }
                }
                if !on.is_empty() && button(ui, app.t("Não abrir com o Windows", "Don't open with Windows")).clicked() {
                    let ops: Vec<Op> = on.iter().map(|e| Op::Startup(Change { entry: (*e).clone(), action: Action::Disable })).collect();
                    let labels = ops.iter().map(|_| p.name.clone()).collect();
                    acts.push(Act::Ops(ops, labels));
                }
                if let Some(fam) = &p.family {
                    let (l, allow) = if p.background_denied {
                        (app.t("Deixar rodar em segundo plano", "Allow in the background"), true)
                    } else {
                        (app.t("Bloquear em segundo plano", "Block in the background"), false)
                    };
                    if button(ui, l).clicked() {
                        acts.push(Act::Ops(vec![Op::Background { family: fam.clone(), allow }], vec![p.name.clone()]));
                    }
                }
                let browser = p.entries.iter().find_map(|e| match &e.source {
                    Source::BrowserBackground { browser, .. } if e.enabled => Some(browser.clone()),
                    _ => None,
                });
                if let Some(b) = browser {
                    if button_icon(ui, ic::OPEN, app.t("Abrir a configuração dele", "Open its settings")).clicked() {
                        acts.push(Act::Browser(b));
                    }
                }
            });
        });
    });
    if open {
        ui.horizontal(|ui| {
            ui.add_space(46.0);
            ui.vertical(|ui| {
                if p.class == Class::Driver {
                    small(ui, app.t(
                        "Vem com o driver de um aparelho. Desligar o início pode fazer o painel do aparelho (luz, botões, perfis) parar de funcionar até ele abrir de novo.",
                        "It comes with a device driver. Switching its start off can stop the device panel (lights, buttons, profiles) until it opens again.",
                    ), WARN);
                }
                if p.class == Class::Antivirus {
                    small(ui, app.t(
                        "Antivírus fica como está: desligar o início dele não é coisa que um otimizador deva fazer. Se houver dois antivírus ligados, o Diagnóstico avisa.",
                        "Antivirus stays as it is: switching its start off is not an optimizer's job. If two are on, Diagnostics says so.",
                    ), WARN);
                }
                if p.entries.iter().any(|e| matches!(e.source, Source::BrowserBackground { .. })) {
                    small(ui, app.t(
                        "O navegador só para de rodar escondido pela configuração dele (Sistema). O Afinador não usa política de navegador.",
                        "The browser only stops running hidden through its own settings (System). The Afinador does not use browser policies.",
                    ), INK2);
                }
                for e in &p.entries {
                    let state = if e.delayed_task.is_some() {
                        app.t("abre depois", "opens later")
                    } else if e.enabled {
                        app.t("ligado", "on")
                    } else {
                        app.t("desligado", "off")
                    };
                    ui.label(RichText::new(format!("{} · {state}", source_text(&e.source, en))).size(13.0).color(INK2));
                    if !e.command.is_empty() && !matches!(e.source, Source::BrowserBackground { .. }) {
                        ui.add(egui::Label::new(RichText::new(&e.command).size(12.0).color(INK3).monospace()).truncate());
                    }
                }
                if !p.processes.is_empty() {
                    let list: Vec<String> = p.processes.iter().take(12).map(|(n, b)| format!("{n} {}", app.ram(*b))).collect();
                    small(ui, &format!("{} {}", app.t("Processos:", "Processes:"), list.join(" · ")), INK3);
                }
            });
        });
    }
}
