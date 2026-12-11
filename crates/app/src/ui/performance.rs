//! "Desempenho": the benchmark (afinador-bench.exe, run as a child process with no window) and memory at the next
//! sign-in. Nothing here runs by itself: each measurement starts from a click.

use super::{App, Confirm, Msg};
use crate::theme::{self, ic, *};
use crate::widgets::*;
use afinador_core::measure::{self, Run, Verdict};
use afinador_core::model::State;
use egui::{FontId, RichText, Ui};
use std::io::BufRead;

pub enum BenchMsg {
    Progress(f32, String),
    Done(Result<Run, String>),
}

#[derive(Default)]
pub struct Bench {
    pub running: bool,
    pub progress: f32,
    pub phase: String,
    pub error: Option<String>,
    pub runs: Vec<Run>,
    pub loaded: bool,
    /// `at` of the run used as "before"; None = the one just before the newest
    pub baseline: Option<u64>,
    pub boot: Vec<measure::BootRam>,
    pub boot_pending: Option<String>,
    pub boot_minutes: u32,
}

impl Bench {
    pub fn reload(&mut self) {
        self.runs = measure::runs();
        self.boot = measure::boot_runs();
        self.boot_pending = measure::boot_pending();
        if self.boot_minutes == 0 {
            self.boot_minutes = 3;
        }
        self.loaded = true;
    }
}

pub fn applied_ids(app: &App) -> Vec<String> {
    let mut v: Vec<String> = app.states.iter().filter(|(_, s)| matches!(s, State::Applied)).map(|(k, _)| k.clone()).collect();
    v.sort();
    v
}

fn bench_exe() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join("afinador-bench.exe");
    p.exists().then_some(p)
}

pub fn start(app: &mut App) {
    let Some(exe) = bench_exe() else {
        app.bench.error = Some(app.t("afinador-bench.exe não está ao lado do afinador.exe.", "afinador-bench.exe is not next to afinador.exe.").into());
        return;
    };
    app.bench.running = true;
    app.bench.progress = 0.0;
    app.bench.error = None;
    let tx = app.tx.clone();
    let ctx = app.ctx.clone();
    std::thread::spawn(move || {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let child = std::process::Command::new(exe).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).creation_flags(CREATE_NO_WINDOW).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                let _ = tx.send(Msg::Bench(BenchMsg::Done(Err(e.to_string()))));
                ctx.request_repaint();
                return;
            }
        };
        let mut result: Result<Run, String> = Err("the benchmark ended without a result".into());
        if let Some(out) = child.stdout.take() {
            for line in std::io::BufReader::new(out).lines().map_while(Result::ok) {
                if let Some(rest) = line.strip_prefix("progress ") {
                    let mut it = rest.splitn(2, ' ');
                    let f = it.next().and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
                    let _ = tx.send(Msg::Bench(BenchMsg::Progress(f, it.next().unwrap_or("").to_string())));
                    ctx.request_repaint();
                } else if let Some(j) = line.strip_prefix("result ") {
                    result = serde_json::from_str(j).map_err(|e| e.to_string());
                } else if let Some(e) = line.strip_prefix("error ") {
                    result = Err(e.to_string());
                }
            }
        }
        let _ = child.wait();
        let _ = tx.send(Msg::Bench(BenchMsg::Done(result)));
        ctx.request_repaint();
    });
}

pub fn receive(app: &mut App, m: BenchMsg) {
    match m {
        BenchMsg::Progress(f, p) => {
            app.bench.progress = f;
            app.bench.phase = p;
        }
        BenchMsg::Done(r) => {
            app.bench.running = false;
            match r {
                Ok(mut run) => {
                    run.applied = applied_ids(app);
                    if let Err(e) = measure::add_run(run) {
                        app.bench.error = Some(e);
                    }
                    app.bench.baseline = None;
                    app.bench.reload();
                }
                Err(e) => app.bench.error = Some(e),
            }
        }
    }
}

fn date(at: u64, en: bool) -> String {
    // local time through the C runtime is not needed: Windows gives it
    use windows::Win32::Foundation::{FILETIME, SYSTEMTIME};
    use windows::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};
    let ft = (at + 11_644_473_600) * 10_000_000;
    let f = FILETIME { dwLowDateTime: ft as u32, dwHighDateTime: (ft >> 32) as u32 };
    let mut utc = SYSTEMTIME::default();
    let mut loc = SYSTEMTIME::default();
    unsafe {
        let _ = FileTimeToSystemTime(&f, &mut utc);
        let _ = SystemTimeToTzSpecificLocalTime(None, &utc, &mut loc);
    }
    if en {
        format!("{:04}-{:02}-{:02} {:02}:{:02}", loc.wYear, loc.wMonth, loc.wDay, loc.wHour, loc.wMinute)
    } else {
        format!("{:02}/{:02}/{:04} {:02}:{:02}", loc.wDay, loc.wMonth, loc.wYear, loc.wHour, loc.wMinute)
    }
}

fn num(v: f64, dec: usize, en: bool) -> String {
    let s = format!("{v:.dec$}");
    if en {
        s
    } else {
        s.replace('.', ",")
    }
}

pub fn page(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    if !app.bench.loaded {
        app.bench.reload();
    }
    h1(ui, app.t("Desempenho", "Performance"));
    sub(ui, app.t(
        "Um teste próprio em Vulkan, desenhado fora da tela: uma parte presa na placa de vídeo, outra presa no processador. Meça antes de otimizar e de novo depois: diferença menor que a margem de ruído (nunca menos de 7%, o quanto o teste varia de uma vez para outra sem nada mudar) aparece como \"sem diferença mensurável\".",
        "An own Vulkan test, drawn off screen: one part limited by the graphics card, the other by the processor. Measure before optimizing and again after: a difference smaller than the noise margin (never under 7%, how much the test moves from one run to the next with nothing changed) shows as \"no measurable difference\".",
    ));
    ui.add_space(16.0);
    let wide = ui.available_width() > 1700.0;
    if wide {
        ui.columns(2, |uis| {
            let (a, b) = uis.split_at_mut(1);
            bench_card(app, &mut a[0]);
            boot_card(app, &mut b[0]);
        });
    } else {
        bench_card(app, ui);
        ui.add_space(12.0);
        boot_card(app, ui);
    }
    let _ = en;
}

fn bench_card(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(icon(ic::SPEED, 18.0, INK));
            h2(ui, app.t("Teste de desempenho", "Performance test"));
        });
        small(ui, app.t(
            "Usa a placa de vídeo e o processador no máximo por cerca de um minuto (3 rodadas). Feche jogos e programas pesados antes. Nada aparece na tela.",
            "Pushes the graphics card and the processor to the limit for about a minute (3 rounds). Close games and heavy programs first. Nothing shows on screen.",
        ), INK2);
        ui.add_space(8.0);
        if app.bench.running {
            ui.add(egui::ProgressBar::new(app.bench.progress).desired_height(10.0).fill(INK).corner_radius(egui::CornerRadius::same(255)));
            let phase = app.bench.phase.clone();
            let label = if phase.starts_with("gpu") {
                format!("{} {}", app.t("Parte da placa de vídeo, rodada", "Graphics card part, round"), phase.trim_start_matches("gpu "))
            } else if phase.starts_with("cpu") {
                format!("{} {}", app.t("Parte do processador, rodada", "Processor part, round"), phase.trim_start_matches("cpu "))
            } else {
                app.t("Preparando…", "Getting ready…").to_string()
            };
            small(ui, &label, INK2);
        } else if primary_enabled(ui, app.busy.is_none(), app.t("Medir agora", "Measure now")).clicked() {
            app.confirm = Some(Confirm::Bench);
        }
        if let Some(e) = &app.bench.error {
            small(ui, e, BAD);
        }
        let runs = app.bench.runs.clone();
        let Some(last) = runs.last().cloned() else {
            ui.add_space(6.0);
            small(ui, app.t("Nenhuma medição ainda.", "No measurement yet."), INK3);
            return;
        };
        ui.add_space(14.0);
        divider(ui);
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new(num(last.score, 0, en)).font(FontId::new(44.0, theme::brand())));
                small(ui, &format!("{} · {} · {} ±{}%", app.t("pontos", "points"), date(last.at, en), app.t("rodadas", "rounds"), num(last.noise_pct, 1, en)), INK3);
            });
            ui.add_space(30.0);
            let stat = |ui: &mut Ui, title: &str, p: &measure::Phase| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(title).font(FontId::new(14.5, theme::bold())));
                    small(ui, &format!("{} FPS · 1% low {}", num(p.avg_fps, 0, en), num(p.low1_fps, 0, en)), INK2);
                    small(ui, &format!("frametime {} ms · p99 {} ms", num(p.frametime_p50_ms, 2, en), num(p.frametime_p99_ms, 2, en)), INK3);
                });
                ui.add_space(24.0);
            };
            stat(ui, app.t("Placa de vídeo", "Graphics card"), &last.gpu);
            stat(ui, app.t("Processador", "Processor"), &last.cpu);
        });
        small(ui, &format!("{} · {}", last.adapter, last.driver), INK3);
        if runs.len() >= 2 {
            ui.add_space(8.0);
            let base_at = app.bench.baseline.unwrap_or(runs[runs.len() - 2].at);
            let base = runs.iter().find(|r| r.at == base_at).cloned().unwrap_or_else(|| runs[runs.len() - 2].clone());
            ui.horizontal(|ui| {
                small(ui, app.t("Comparando com", "Compared with"), INK2);
                egui::ComboBox::from_id_salt("baseline").selected_text(format!("{} ({})", date(base.at, en), num(base.score, 0, en))).show_ui(ui, |ui| {
                    for r in runs.iter().rev().skip(1) {
                        if ui.selectable_label(r.at == base.at, format!("{} ({})", date(r.at, en), num(r.score, 0, en))).clicked() {
                            app.bench.baseline = Some(r.at);
                        }
                    }
                });
            });
            let (txt, col) = match measure::compare(&base, &last) {
                Verdict::Better(p) => (format!("+{}% {}", num(p, 1, en), app.t("melhor", "better")), GOOD),
                Verdict::Worse(p) => (format!("{}% {}", num(p, 1, en), app.t("pior", "worse")), BAD),
                Verdict::Same(p) => (
                    format!(
                        "{} ({}{}%, {} ±{}%)",
                        app.t("Sem diferença mensurável", "No measurable difference"),
                        if p >= 0.0 { "+" } else { "" },
                        num(p, 1, en),
                        app.t("ruído", "noise"),
                        num(measure::margin(&base, &last), 1, en)
                    ),
                    INK2,
                ),
            };
            ui.label(RichText::new(txt).font(FontId::new(20.0, theme::brand())).color(col));
            let added: Vec<&String> = last.applied.iter().filter(|a| !base.applied.contains(a)).collect();
            if !added.is_empty() {
                let names: Vec<String> = added.iter().filter_map(|id| afinador_core::catalog::find(&app.items, id).map(|i| i.text(en).name.to_string())).collect();
                small(ui, &format!("{} {}", app.t("Aplicado entre as duas:", "Applied in between:"), names.join(", ")), INK3);
            }
        }
        ui.add_space(10.0);
        egui::CollapsingHeader::new(RichText::new(app.t("Histórico", "History")).font(FontId::new(14.5, theme::bold()))).id_salt("bench-history").show(ui, |ui| {
            let mut remove = None;
            for r in runs.iter().rev() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(date(r.at, en)).size(13.0).color(INK2));
                    ui.label(RichText::new(num(r.score, 0, en)).font(FontId::new(14.0, theme::bold())));
                    small(ui, &format!("GPU {} · CPU {} FPS · {} ±{}%", num(r.gpu.avg_fps, 0, en), num(r.cpu.avg_fps, 0, en), app.t("rodadas", "rounds"), num(r.noise_pct, 1, en)), INK3);
                    if ui.add(egui::Label::new(icon(ic::CLOSE, 11.0, INK3)).sense(egui::Sense::click())).on_hover_text(app.t("Apagar esta medição", "Delete this measurement")).clicked() {
                        remove = Some(r.at);
                    }
                });
            }
            if let Some(at) = remove {
                let _ = measure::remove_run(at);
                app.bench.reload();
            }
        });
    });
}

fn boot_card(app: &mut App, ui: &mut Ui) {
    let en = app.en;
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(icon(ic::CHIP, 18.0, INK));
            h2(ui, app.t("RAM no próximo início", "RAM at the next sign-in"));
        });
        small(ui, app.t(
            "Marca uma tarefa de uma vez só: no próximo login, alguns minutos depois, ela anota a memória em uso e os programas mais pesados, e se apaga. Bom para ver o efeito de tirar coisas do início do Windows.",
            "Sets a one-time task: at the next sign-in, a few minutes later, it records memory in use and the heaviest programs, then deletes itself. Good to see the effect of taking things out of the Windows start.",
        ), INK2);
        ui.add_space(8.0);
        match app.bench.boot_pending.clone() {
            Some(_) => {
                ui.horizontal(|ui| {
                    ui.label(icon(ic::CLOCK, 14.0, GOOD));
                    ui.label(RichText::new(app.t("Marcado para o próximo início.", "Set for the next sign-in.")).color(GOOD));
                    if button(ui, app.t("Cancelar", "Cancel")).clicked() {
                        if let Err(e) = measure::cancel_boot() {
                            app.bench.error = Some(e);
                        }
                        app.bench.reload();
                    }
                });
            }
            None => {
                ui.horizontal(|ui| {
                    small(ui, app.t("Medir", "Measure"), INK2);
                    egui::ComboBox::from_id_salt("boot-min").selected_text(format!("{} min", app.bench.boot_minutes)).show_ui(ui, |ui| {
                        for m in [2u32, 3, 5, 10] {
                            ui.selectable_value(&mut app.bench.boot_minutes, m, format!("{m} min"));
                        }
                    });
                    small(ui, app.t("depois do login", "after sign-in"), INK2);
                    if button_icon(ui, ic::CLOCK, app.t("Medir no próximo início", "Measure at the next sign-in")).clicked() {
                        let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
                        if let Err(e) = measure::schedule_boot(&exe, app.bench.boot_minutes) {
                            app.bench.error = Some(e);
                        }
                        app.bench.reload();
                    }
                });
            }
        }
        let boot = app.bench.boot.clone();
        if boot.is_empty() {
            ui.add_space(6.0);
            small(ui, app.t("Nenhuma medição ainda.", "No measurement yet."), INK3);
            return;
        }
        ui.add_space(10.0);
        for (k, b) in boot.iter().rev().take(6).enumerate() {
            if k > 0 {
                divider(ui);
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new(app.ram(b.in_use)).font(FontId::new(22.0, theme::brand())));
                small(ui, &format!(
                    "{} {} · {} {} min {}",
                    app.t("em uso de", "in use of"),
                    app.ram(b.total),
                    date(b.at, en),
                    num(b.minutes_after_logon, 1, en),
                    app.t("depois do login", "after sign-in")
                ), INK2);
            });
            let top: Vec<String> = b.top.iter().take(8).map(|(n, r)| format!("{n} {}", app.ram(*r))).collect();
            small(ui, &top.join(" · "), INK3);
        }
        if boot.len() >= 2 {
            let (a, b) = (&boot[boot.len() - 2], &boot[boot.len() - 1]);
            let diff = b.in_use as i64 - a.in_use as i64;
            let txt = if diff <= 0 {
                format!("{} {}", app.ram(diff.unsigned_abs()), app.t("a menos que a medição anterior", "less than the previous measurement"))
            } else {
                format!("{} {}", app.ram(diff as u64), app.t("a mais que a medição anterior", "more than the previous measurement"))
            };
            ui.add_space(6.0);
            ui.label(RichText::new(txt).color(if diff <= 0 { GOOD } else { WARN }));
        }
    });
}
