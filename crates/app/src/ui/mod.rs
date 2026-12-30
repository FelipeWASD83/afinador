//! The window (egui, drawn with OpenGL; no WebView). Everything slow (checks, the background list, diagnostics,
//! icons, applying) runs on worker threads and comes back as a `Msg`.

mod background;
mod diagnostics;
mod excluded;
mod items;
mod performance;
mod settings_page;
mod shots;

use crate::settings::Settings;
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::backup::Store;
use afinador_core::diag::Diag;
use afinador_core::job::{self, Job, JobResult, Op};
use afinador_core::model::{Item, Restart, State, Txt};
use afinador_core::startup::Inventory;
use afinador_core::{catalog, engine, restore, startup, summary};
use egui::{Color32, CornerRadius, FontId, Margin, RichText};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Optimize,
    Background,
    Diagnostics,
    Performance,
    Excluded,
    Settings,
}

impl Page {
    pub const ALL: [Page; 6] = [Page::Optimize, Page::Background, Page::Diagnostics, Page::Performance, Page::Excluded, Page::Settings];
    fn icon(self) -> &'static str {
        match self {
            Page::Optimize => ic::GAUGE,
            Page::Background => ic::LIST,
            Page::Diagnostics => ic::DIAG,
            Page::Performance => ic::SPEED,
            Page::Excluded => ic::BLOCKED,
            Page::Settings => ic::SETTINGS,
        }
    }
    pub fn name(self, en: bool) -> &'static str {
        match (self, en) {
            (Page::Optimize, false) => "Otimizar",
            (Page::Optimize, true) => "Optimize",
            (Page::Background, false) => "Segundo plano",
            (Page::Background, true) => "Background",
            (Page::Diagnostics, false) => "Diagnóstico",
            (Page::Diagnostics, true) => "Diagnostics",
            (Page::Performance, false) => "Desempenho",
            (Page::Performance, true) => "Performance",
            (Page::Excluded, false) => "O que não fazemos",
            (Page::Excluded, true) => "What we don't do",
            (Page::Settings, false) => "Ajustes",
            (Page::Settings, true) => "Settings",
        }
    }
    pub fn id(self) -> &'static str {
        match self {
            Page::Optimize => "optimize",
            Page::Background => "background",
            Page::Diagnostics => "diagnostics",
            Page::Performance => "performance",
            Page::Excluded => "excluded",
            Page::Settings => "settings",
        }
    }
}

pub enum Msg {
    State(String, State, Option<Txt>),
    ChecksDone,
    Inventory(Inventory),
    Diags(Vec<Diag>),
    Icon(String, Option<egui::ColorImage>),
    JobDone(Vec<String>, Job, Result<JobResult, Txt>),
    Closed(String, Result<Txt, Txt>),
    Update(crate::update::Msg),
    Shot(Arc<egui::ColorImage>),
    Bench(performance::BenchMsg),
}

/// What a confirmation dialog is about.
pub enum Confirm {
    /// cleanups that cannot be undone are in the batch
    OneWay { ops: Vec<Op>, labels: Vec<String> },
    /// System Protection is off: turn it on, go on without a restore point, or stop
    Protection { ops: Vec<Op>, labels: Vec<String> },
    /// close a program now
    Close { name: String, pids: Vec<u32> },
    UndoAll,
    /// run the benchmark (it loads the graphics card and the processor for about a minute)
    Bench,
}

pub struct Outcome {
    pub title: Txt,
    pub lines: Vec<(bool, String, String)>,
    pub notes: Vec<(bool, String)>,
}

pub struct App {
    pub ctx: egui::Context,
    pub settings: Settings,
    pub en: bool,
    pub page: Page,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub items: Arc<Vec<Item>>,
    pub states: HashMap<String, State>,
    pub details: HashMap<String, Txt>,
    pub checking: bool,
    pub first_check_done: bool,
    pub selected: HashSet<String>,
    pub store: Store,
    pub inventory: Option<Inventory>,
    pub inventory_loading: bool,
    pub bg_filter: background::Filter,
    pub expanded: HashSet<String>,
    pub delay_minutes: u32,
    pub icons: HashMap<String, Option<egui::TextureHandle>>,
    pub diags: Option<Vec<Diag>>,
    pub diags_loading: bool,
    pub busy: Option<Txt>,
    pub outcome: Option<Outcome>,
    pub confirm: Option<Confirm>,
    pub toast: Option<(Txt, bool, std::time::Instant)>,
    pub update: crate::update::State,
    pub is_admin: bool,
    pub shots: Option<shots::Plan>,
    pub bench: performance::Bench,
}

pub fn run(args: &[String]) {
    let shots_dir = args.iter().position(|a| a == "--shots").and_then(|i| args.get(i + 1)).cloned();
    let icon = {
        let bytes = include_bytes!("../../../../icon/icon.png");
        let dec = png::Decoder::new(std::io::Cursor::new(&bytes[..]));
        dec.read_info().ok().and_then(|mut r| {
            let mut buf = vec![0; r.output_buffer_size()?];
            let info = r.next_frame(&mut buf).ok()?;
            buf.truncate(info.buffer_size());
            (info.color_type == png::ColorType::Rgba).then(|| egui::IconData { rgba: buf, width: info.width, height: info.height })
        })
    };
    let mut vp = egui::ViewportBuilder::default()
        .with_title("Afinador")
        .with_inner_size([1500.0, 960.0])
        .with_min_inner_size([980.0, 640.0]);
    if let Some(i) = icon {
        vp = vp.with_icon(Arc::new(i));
    }
    if shots_dir.is_some() {
        // tests take their pictures off screen, without a taskbar button
        vp = vp.with_position([-12000.0, -4000.0]).with_inner_size([3440.0, 1440.0]).with_taskbar(false);
    }
    let opts = eframe::NativeOptions { viewport: vp, centered: shots_dir.is_none(), ..Default::default() };
    let _ = eframe::run_native(
        "Afinador",
        opts,
        Box::new(move |cc| {
            if let Ok(h) = raw_window_handle::HasWindowHandle::window_handle(cc) {
                if let raw_window_handle::RawWindowHandle::Win32(w) = h.as_raw() {
                    theme::dark_title_bar(w.hwnd.get());
                }
            }
            Ok(Box::new(App::new(cc.egui_ctx.clone(), shots_dir.clone())))
        }),
    );
}

impl App {
    fn new(ctx: egui::Context, shots_dir: Option<String>) -> App {
        theme::install(&ctx);
        let settings = Settings::load();
        let (tx, rx) = channel();
        let mut app = App {
            en: settings.english(),
            settings,
            page: Page::Optimize,
            tx,
            rx,
            items: Arc::new(catalog::all()),
            states: HashMap::new(),
            details: HashMap::new(),
            checking: false,
            first_check_done: false,
            selected: HashSet::new(),
            store: Store::load(),
            inventory: None,
            inventory_loading: false,
            bg_filter: background::Filter::All,
            expanded: HashSet::new(),
            delay_minutes: 2,
            icons: HashMap::new(),
            diags: None,
            diags_loading: false,
            busy: None,
            outcome: None,
            confirm: None,
            toast: None,
            update: Default::default(),
            is_admin: afinador_core::shell::is_admin(),
            shots: shots_dir.map(shots::Plan::new),
            bench: Default::default(),
            ctx,
        };
        app.recheck();
        app.load_inventory();
        app.load_diags();
        if app.shots.is_none() {
            settings_page::start_check(&mut app);
        }
        app
    }

    pub fn t<'a>(&self, pt: &'a str, en: &'a str) -> &'a str {
        if self.en {
            en
        } else {
            pt
        }
    }

    pub fn ram(&self, b: u64) -> String {
        if self.en {
            afinador_core::custom::human(b)
        } else {
            afinador_core::custom::human_pt(b)
        }
    }

    // ------------------------------------------------------------------ loading

    pub fn recheck(&mut self) {
        if self.checking {
            return;
        }
        self.checking = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            afinador_core::tasks::com_init();
            afinador_core::custom::forget_installed();
            for item in catalog::all() {
                let s = engine::check(&item);
                let d = item.detail.and_then(|f| f());
                let _ = tx.send(Msg::State(item.id.to_string(), s, d));
                ctx.request_repaint();
            }
            let _ = tx.send(Msg::ChecksDone);
            ctx.request_repaint();
        });
    }

    pub fn load_inventory(&mut self) {
        if self.inventory_loading {
            return;
        }
        self.inventory_loading = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            afinador_core::tasks::com_init();
            let inv = startup::inventory(1000);
            let _ = tx.send(Msg::Inventory(inv));
            ctx.request_repaint();
        });
    }

    pub fn load_diags(&mut self) {
        if self.diags_loading {
            return;
        }
        self.diags_loading = true;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            afinador_core::tasks::com_init();
            let _ = tx.send(Msg::Diags(afinador_core::diag::all()));
            ctx.request_repaint();
        });
    }

    fn load_icons(&mut self, paths: Vec<(String, String)>) {
        let todo: Vec<(String, String)> = paths.into_iter().filter(|(k, _)| !self.icons.contains_key(k)).collect();
        if todo.is_empty() {
            return;
        }
        for (k, _) in &todo {
            self.icons.insert(k.clone(), None);
        }
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let px = (32.0 * ctx.pixels_per_point()).round().clamp(32.0, 64.0) as i32;
        std::thread::spawn(move || {
            for (key, path) in todo {
                let img = afinador_core::fileinfo::icon_rgba(&path, px)
                    .map(|rgba| egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba));
                let _ = tx.send(Msg::Icon(key, img));
            }
            ctx.request_repaint();
        });
    }

    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::State(id, s, d) => {
                    if let Some(d) = d {
                        self.details.insert(id.clone(), d);
                    } else {
                        self.details.remove(&id);
                    }
                    self.states.insert(id, s);
                }
                Msg::ChecksDone => {
                    self.checking = false;
                    summary::save(self.items.iter().filter(|i| i.recommended).filter_map(|i| self.states.get(i.id.as_ref())));
                    if !self.first_check_done {
                        self.first_check_done = true;
                        // "Optimize all" starts with the recommended items that are not applied yet
                        for i in self.items.iter().filter(|i| i.recommended) {
                            if matches!(self.states.get(i.id.as_ref()), Some(State::NotApplied | State::Partial)) {
                                self.selected.insert(i.id.to_string());
                            }
                        }
                    }
                }
                Msg::Inventory(inv) => {
                    self.inventory_loading = false;
                    let paths = inv.programs.iter().filter(|p| !p.icon_path.is_empty()).map(|p| (p.key.clone(), p.icon_path.clone())).collect();
                    self.inventory = Some(inv);
                    self.load_icons(paths);
                }
                Msg::Diags(d) => {
                    self.diags_loading = false;
                    self.diags = Some(d);
                }
                Msg::Icon(key, img) => {
                    let tex = img.map(|i| self.ctx.load_texture(format!("icon:{key}"), i, egui::TextureOptions::LINEAR));
                    self.icons.insert(key, tex);
                }
                Msg::JobDone(labels, job, res) => self.job_done(labels, job, res),
                Msg::Closed(name, r) => {
                    self.busy = None;
                    let (t, ok) = match r {
                        Ok(t) => (Txt::new(format!("{name}: {}", t.pt), format!("{name}: {}", t.en)), true),
                        Err(t) => (Txt::new(format!("{name}: {}", t.pt), format!("{name}: {}", t.en)), false),
                    };
                    self.toast = Some((t, ok, std::time::Instant::now()));
                    self.load_inventory();
                }
                Msg::Update(u) => self.update.receive(u),
                Msg::Bench(b) => performance::receive(self, b),
                Msg::Shot(img) => {
                    if let Some(p) = &mut self.shots {
                        p.save(&img);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------------ applying

    pub fn op_label(&self, op: &Op) -> String {
        match op {
            Op::Apply(id) | Op::Undo(id) => {
                catalog::find(&self.items, id).map(|i| i.text(self.en).name.to_string()).unwrap_or(id.clone())
            }
            Op::Startup(c) => background::source_text(&c.entry.source, self.en),
            Op::Background { family, .. } => family.clone(),
        }
    }

    /// Starts a batch: asks first about cleanups that cannot be undone and about a missing restore point.
    pub fn start(&mut self, ops: Vec<Op>, labels: Vec<String>) {
        if ops.is_empty() {
            return;
        }
        let one_way: Vec<String> = ops
            .iter()
            .filter_map(|o| match o {
                Op::Apply(id) => catalog::find(&self.items, id).filter(|i| i.one_way).map(|i| i.id.to_string()),
                _ => None,
            })
            .collect();
        if !one_way.is_empty() && !matches!(self.confirm, Some(Confirm::OneWay { .. })) {
            self.confirm = Some(Confirm::OneWay { ops, labels });
            return;
        }
        self.confirm = None;
        let applies_items = ops.iter().any(|o| matches!(o, Op::Apply(_)));
        if applies_items && self.settings.restore_point && !restore::protection_on() {
            self.confirm = Some(Confirm::Protection { ops, labels });
            return;
        }
        let mut j = Job::for_me(ops);
        j.restore_point = applies_items && self.settings.restore_point;
        self.run_job(j, labels);
    }

    pub fn run_job(&mut self, j: Job, labels: Vec<String>) {
        self.confirm = None;
        self.busy = Some(if j.needs_admin() && !self.is_admin {
            Txt::new("Esperando a confirmação de administrador do Windows…", "Waiting for the Windows administrator prompt…")
        } else {
            Txt::new("Aplicando…", "Applying…")
        });
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            afinador_core::tasks::com_init();
            let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
            let r = job::execute(&j, &exe);
            let _ = tx.send(Msg::JobDone(labels, j, r));
            ctx.request_repaint();
        });
    }

    fn job_done(&mut self, labels: Vec<String>, j: Job, res: Result<JobResult, Txt>) {
        self.busy = None;
        self.store = Store::load();
        match res {
            Err(t) => {
                self.toast = Some((t, false, std::time::Instant::now()));
            }
            Ok(r) => {
                let mut notes = Vec::new();
                if let Some(p) = &r.protection {
                    notes.push(match p {
                        Ok(_) => (true, self.t("Proteção do Sistema ligada.", "System Protection turned on.").to_string()),
                        Err(e) => (false, format!("{} {e}", self.t("Não deu para ligar a Proteção do Sistema:", "Could not turn System Protection on:"))),
                    });
                }
                if let Some(rp) = &r.restore_point {
                    notes.push(match rp {
                        Ok(_) => (true, self.t("Ponto de restauração criado antes de mudar qualquer coisa.", "Restore point created before anything changed.").to_string()),
                        Err(t) => (false, format!("{} {}", self.t("Sem ponto de restauração:", "No restore point:"), t.get(self.en))),
                    });
                }
                let mut restart = Restart::None;
                for op in &j.ops {
                    if let Op::Apply(id) | Op::Undo(id) = op {
                        if let Some(i) = catalog::find(&self.items, id) {
                            match (i.restart, restart) {
                                (Restart::Reboot, _) => restart = Restart::Reboot,
                                (Restart::SignOut, Restart::None) => restart = Restart::SignOut,
                                _ => {}
                            }
                        }
                    }
                }
                match restart {
                    Restart::Reboot => notes.push((true, self.t("Parte disso só vale depois de reiniciar o PC.", "Some of this only takes effect after restarting the PC.").into())),
                    Restart::SignOut => notes.push((true, self.t("Parte disso só vale depois de sair e entrar na conta.", "Some of this only takes effect after signing out and in.").into())),
                    Restart::None => {}
                }
                let lines = labels
                    .iter()
                    .zip(r.results.iter())
                    .map(|(l, o)| (o.ok, l.clone(), o.message.get(self.en).to_string()))
                    .collect::<Vec<_>>();
                let failed = lines.iter().filter(|l| !l.0).count();
                let title = if failed == 0 {
                    Txt::new("Pronto", "Done")
                } else {
                    Txt::new(format!("{failed} não deu certo"), format!("{failed} did not work"))
                };
                self.outcome = Some(Outcome { title, lines, notes });
            }
        }
        for op in &j.ops {
            if let Op::Apply(id) = op {
                self.selected.remove(id);
            }
        }
        self.recheck();
        if j.ops.iter().any(|o| matches!(o, Op::Startup(_) | Op::Background { .. })) {
            self.load_inventory();
        }
    }

    // ------------------------------------------------------------------ drawing

    fn rail(&mut self, ui: &mut egui::Ui) {
        ui.add_space(26.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            ui.label(icon(ic::GAUGE, 26.0, GOOD));
            ui.label(RichText::new("Afinador").font(FontId::new(27.0, theme::brand())).color(INK));
        });
        ui.add_space(26.0);
        for p in Page::ALL {
            let on = self.page == p;
            let fill = if on { INK } else { Color32::TRANSPARENT };
            let fg = if on { Color32::BLACK } else { INK2 };
            let r = egui::Frame::new()
                .fill(fill)
                .corner_radius(CornerRadius::same(255))
                .inner_margin(Margin::symmetric(16, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(icon(p.icon(), 16.0, fg));
                        ui.add_space(4.0);
                        ui.label(RichText::new(p.name(self.en)).font(FontId::new(15.5, theme::bold())).color(fg));
                    });
                })
                .response
                .interact(egui::Sense::click());
            if r.hovered() && !on {
                ui.painter().rect_filled(r.rect, CornerRadius::same(255), Color32::from_white_alpha(10));
            }
            if r.clicked() {
                self.page = p;
            }
            ui.add_space(4.0);
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(20.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                small(ui, &format!("v{}", env!("CARGO_PKG_VERSION")), INK3);
                if self.update.newer() {
                    if ui.add(egui::Label::new(RichText::new(self.t("· versão nova", "· new version")).size(13.0).color(GOOD)).sense(egui::Sense::click())).clicked() {
                        self.page = Page::Settings;
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                if self.is_admin {
                    ui.label(icon(ic::SHIELD, 12.0, WARN));
                    small(ui, self.t("Aberto como administrador", "Running as administrator"), WARN);
                } else {
                    ui.label(icon(ic::SHIELD, 12.0, INK3));
                    small(ui, self.t("Pede administrador só para aplicar", "Asks for admin only to apply"), INK3);
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let frame = egui::Frame::new()
            .fill(SURFACE2)
            .stroke(egui::Stroke::new(1.0, LINE))
            .corner_radius(CornerRadius::same(RADIUS_CARD))
            .inner_margin(Margin::same(28));
        if let Some(b) = &self.busy {
            let text = b.get(self.en).to_string();
            egui::Modal::new(egui::Id::unique("busy")).frame(frame).show(ctx, |ui| {
                ui.set_width(460.0);
                ui.horizontal(|ui| {
                    ui.add(egui::Spinner::new().size(22.0).color(INK));
                    ui.add_space(8.0);
                    ui.label(RichText::new(text).size(16.0));
                });
            });
            return;
        }
        if let Some(o) = &self.outcome {
            let mut close = false;
            let title = o.title.get(self.en).to_string();
            egui::Modal::new(egui::Id::unique("outcome")).frame(frame).show(ctx, |ui| {
                ui.set_width(640.0);
                h2(ui, &title);
                ui.add_space(8.0);
                for (ok, n) in &o.notes {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(icon(if *ok { ic::INFO } else { ic::WARNING }, 13.0, if *ok { INFO } else { WARN }));
                        ui.label(RichText::new(n).color(INK2));
                    });
                }
                ui.add_space(6.0);
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    for (ok, l, m) in &o.lines {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(icon(if *ok { ic::CHECK } else { ic::WARNING }, 13.0, if *ok { GOOD } else { BAD }));
                            ui.label(RichText::new(l).font(FontId::new(14.5, theme::bold())));
                            ui.label(RichText::new(m).color(INK2));
                        });
                    }
                });
                ui.add_space(14.0);
                if primary(ui, "OK").clicked() {
                    close = true;
                }
            });
            if close {
                self.outcome = None;
            }
            return;
        }
        let Some(c) = self.confirm.take() else { return };
        let mut keep = true;
        let mut next: Option<Box<dyn FnOnce(&mut App)>> = None;
        egui::Modal::new(egui::Id::unique("confirm")).frame(frame).show(ctx, |ui| {
            ui.set_width(620.0);
            match &c {
                Confirm::OneWay { ops, labels } => {
                    h2(ui, self.t("Limpeza não tem desfazer", "Cleanup cannot be undone"));
                    sub(ui, self.t("O que for apagado não volta. Nenhum cache de shader é tocado.", "What gets deleted does not come back. No shader cache is touched."));
                    ui.add_space(8.0);
                    for o in ops {
                        if let Op::Apply(id) = o {
                            if let Some(i) = catalog::find(&self.items, id).filter(|i| i.one_way) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(i.text(self.en).name.as_ref()).font(FontId::new(14.5, theme::bold())));
                                    if let Some(d) = self.details.get(id) {
                                        ui.label(RichText::new(d.get(self.en)).color(INFO));
                                    }
                                });
                            }
                        }
                    }
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary(ui, self.t("Pode limpar", "Go ahead")).clicked() {
                            let (ops, labels) = (ops.clone(), labels.clone());
                            next = Some(Box::new(move |a: &mut App| {
                                a.confirm = Some(Confirm::OneWay { ops: vec![], labels: vec![] });
                                a.start(ops, labels);
                            }));
                            keep = false;
                        }
                        let rest: Vec<(Op, String)> = ops
                            .iter()
                            .cloned()
                            .zip(labels.iter().cloned())
                            .filter(|(o, _)| !matches!(o, Op::Apply(id) if catalog::find(&self.items, id).is_some_and(|i| i.one_way)))
                            .collect();
                        if !rest.is_empty() && button(ui, self.t("Aplicar só o resto", "Apply only the rest")).clicked() {
                            next = Some(Box::new(move |a: &mut App| {
                                let (o, l): (Vec<Op>, Vec<String>) = rest.into_iter().unzip();
                                a.start(o, l);
                            }));
                            keep = false;
                        }
                        if button(ui, self.t("Cancelar", "Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Confirm::Protection { ops, labels } => {
                    h2(ui, self.t("A Proteção do Sistema está desligada", "System Protection is off"));
                    sub(ui, self.t(
                        "Sem ela o Windows não cria ponto de restauração. Cada item continua com o próprio desfazer, mas o ponto é a rede de segurança de fora. Ligar usa um pouco do disco C: (o Windows decide quanto, no máximo uns 5%).",
                        "Without it Windows makes no restore point. Every item still has its own undo, but the restore point is the outside safety net. Turning it on uses some of drive C: (Windows decides, up to about 5%).",
                    ));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary(ui, self.t("Ligar e criar o ponto", "Turn on and create it")).clicked() {
                            let (ops, labels) = (ops.clone(), labels.clone());
                            next = Some(Box::new(move |a: &mut App| {
                                let mut j = Job::for_me(ops);
                                j.enable_protection = true;
                                j.restore_point = true;
                                a.run_job(j, labels);
                            }));
                            keep = false;
                        }
                        if button(ui, self.t("Seguir sem ponto", "Go on without one")).clicked() {
                            let (ops, labels) = (ops.clone(), labels.clone());
                            next = Some(Box::new(move |a: &mut App| a.run_job(Job::for_me(ops), labels)));
                            keep = false;
                        }
                        if button(ui, self.t("Cancelar", "Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Confirm::Close { name, pids } => {
                    h2(ui, &format!("{} {name}?", self.t("Fechar", "Close")));
                    sub(ui, self.t(
                        "Pede para as janelas fecharem e encerra o que sobrar. O que não estiver salvo nele pode se perder. Ele volta a abrir no próximo início do Windows se continuar ligado lá.",
                        "Asks its windows to close and ends what is left. Anything unsaved in it may be lost. It opens again at the next Windows start if it is still set to.",
                    ));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary(ui, self.t("Fechar agora", "Close now")).clicked() {
                            let (name, pids) = (name.clone(), pids.clone());
                            next = Some(Box::new(move |a: &mut App| {
                                a.busy = Some(Txt::new("Fechando…", "Closing…"));
                                let tx = a.tx.clone();
                                let ctx = a.ctx.clone();
                                std::thread::spawn(move || {
                                    let r = startup::close_now(&pids);
                                    let _ = tx.send(Msg::Closed(name, r));
                                    ctx.request_repaint();
                                });
                            }));
                            keep = false;
                        }
                        if button(ui, self.t("Cancelar", "Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Confirm::Bench => {
                    h2(ui, self.t("Medir o desempenho agora?", "Measure performance now?"));
                    sub(ui, self.t(
                        "Durante cerca de um minuto a placa de vídeo e o processador vão ao máximo. Feche jogos, gravação e programas pesados antes, senão o número não vale. Nada aparece na tela e dá para continuar usando o PC (o resultado só fica pior).",
                        "For about a minute the graphics card and the processor run flat out. Close games, recording and heavy programs first, or the number means nothing. Nothing shows on screen and the PC stays usable (the result just gets worse).",
                    ));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary(ui, self.t("Medir", "Measure")).clicked() {
                            next = Some(Box::new(|a: &mut App| performance::start(a)));
                            keep = false;
                        }
                        if button(ui, self.t("Cancelar", "Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
                Confirm::UndoAll => {
                    h2(ui, self.t("Desfazer tudo que o Afinador mudou?", "Undo everything the Afinador changed?"));
                    sub(ui, self.t(
                        "Volta cada item ao valor que estava antes e religa o que foi desligado na lista de segundo plano. Apps removidos não voltam sozinhos: abre a página de cada um na Loja. Limpeza não tem como voltar.",
                        "Puts every item back to the value it had and switches back on what was switched off in the background list. Removed apps don't come back by themselves: their Store page opens. Cleanup cannot be undone.",
                    ));
                    ui.add_space(14.0);
                    ui.horizontal(|ui| {
                        if primary(ui, self.t("Desfazer tudo", "Undo everything")).clicked() {
                            next = Some(Box::new(|a: &mut App| {
                                let ops = job::undo_all_ops();
                                if ops.is_empty() {
                                    a.toast = Some((Txt::new("Nada para desfazer.", "Nothing to undo."), true, std::time::Instant::now()));
                                } else {
                                    let labels = ops.iter().map(|o| a.op_label(o)).collect();
                                    a.run_job(Job::for_me(ops), labels);
                                }
                            }));
                            keep = false;
                        }
                        if button(ui, self.t("Cancelar", "Cancel")).clicked() {
                            keep = false;
                        }
                    });
                }
            }
        });
        if keep {
            self.confirm = Some(c);
        }
        if let Some(f) = next {
            f(self);
        }
    }

    fn toast(&mut self, ctx: &egui::Context) {
        let Some((t, ok, at)) = &self.toast else { return };
        if at.elapsed().as_secs_f32() > 6.0 {
            self.toast = None;
            return;
        }
        let text = t.get(self.en).to_string();
        let ok = *ok;
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -28.0]).show(ctx, |ui| {
            egui::Frame::new().fill(SURFACE2).stroke(egui::Stroke::new(1.0, LINE)).corner_radius(CornerRadius::same(255)).inner_margin(Margin::symmetric(22, 12)).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(icon(if ok { ic::CHECK } else { ic::WARNING }, 14.0, if ok { GOOD } else { WARN }));
                    ui.label(RichText::new(text).size(15.0));
                });
            });
        });
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.drain();
        if let Some(mut p) = self.shots.take() {
            p.step(self, &ctx);
            self.shots = Some(p);
        }
        egui::Panel::left("rail")
            .exact_size(250.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().fill(PAPER).inner_margin(Margin { left: 14, right: 10, top: 0, bottom: 0 }))
            .show(ui, |ui| self.rail(ui));
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER).inner_margin(Margin { left: 18, right: 28, top: 0, bottom: 0 }))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().id_salt(self.page.id()).auto_shrink([false, false]).show(ui, |ui| {
                    ui.add_space(28.0);
                    match self.page {
                        Page::Optimize => items::page(self, ui),
                        Page::Background => background::page(self, ui),
                        Page::Diagnostics => diagnostics::page(self, ui),
                        Page::Performance => performance::page(self, ui),
                        Page::Excluded => excluded::page(self, ui),
                        Page::Settings => settings_page::page(self, ui),
                    }
                    ui.add_space(40.0);
                });
            });
        self.dialogs(&ctx);
        self.toast(&ctx);
    }
}
