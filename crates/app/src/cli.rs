//! Command line, for the Desktop Glow and for tests. Nothing here opens a window.
//!
//!   afinador --check [--json]              what is applied (read only)
//!   afinador --background [--json]         what opens with Windows or keeps running (read only)
//!   afinador --diag [--json]               the diagnostics (read only)
//!   afinador --apply-recommended [--no-restore-point] [--enable-protection]
//!   afinador --undo-all                    puts back everything the Afinador changed
//!   afinador --worker <job.json>           the elevated side of the window (internal)
//!
//! Exit codes: 0 fine, 1 something failed, 2 bad arguments, 5 the administrator prompt was cancelled.

use crate::settings::Settings;
use afinador_core::job::{self, Job, Op};
use afinador_core::model::{Category, State};
use afinador_core::{catalog, custom, diag, engine, restore, startup, summary};

/// println! that does not panic when the reader closed the pipe (`afinador --check | more`).
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($t)*);
    }};
}

const HELP: &str = "Afinador

  --check [--json]            o que está aplicado (só leitura) / what is applied (read only)
  --background [--json]       o que abre com o Windows ou fica rodando / what runs in the background
  --diag [--json]             diagnóstico (só leitura) / diagnostics (read only)
  --apply-recommended         aplica os recomendados (pede administrador) / applies the recommended items
      --no-restore-point      sem ponto de restauração / no restore point
      --enable-protection     liga a Proteção do Sistema se estiver desligada / turns System Protection on
  --measure-boot-ram          anota a memória agora (usado pela tarefa de uma vez) / records memory now
  --undo-all                  desfaz tudo que o Afinador mudou / undoes everything the Afinador changed
  --lang pt|en                idioma da saída / output language
";

fn attach_console() {
    use windows::Win32::System::Console::{AttachConsole, GetStdHandle, ATTACH_PARENT_PROCESS, STD_OUTPUT_HANDLE};
    unsafe {
        // a parent that redirected the output (the Desktop Glow) already handed us its handles
        let h = GetStdHandle(STD_OUTPUT_HANDLE).unwrap_or_default();
        if h.is_invalid() || h.0.is_null() {
            let _ = AttachConsole(ATTACH_PARENT_PROCESS);
        }
    }
}

/// Some(exit code) when the arguments asked for a command line action.
pub fn run(args: &[String]) -> Option<i32> {
    let has = |f: &str| args.iter().any(|a| a == f);
    let value = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if let Some(file) = value("--worker") {
        return Some(job::worker_main(&file));
    }
    let actions = ["--measure-boot-ram", "--check", "--background", "--diag", "--apply-recommended", "--undo-all", "--help", "-h", "/?"];
    if !args.iter().any(|a| actions.contains(&a.as_str())) {
        // the window takes no arguments but --shots; anything else is a mistake and must not open it
        let known_window = args.is_empty() || (args.len() == 2 && args[0] == "--shots");
        if known_window {
            return None;
        }
        attach_console();
        say!("{}: {}\n\n{HELP}", "argumento desconhecido / unknown argument", args.join(" "));
        return Some(2);
    }
    attach_console();
    afinador_core::tasks::com_init();
    let en = match value("--lang").as_deref() {
        Some("en") => true,
        Some("pt") => false,
        _ => Settings::load().english(),
    };
    let json = has("--json");
    if has("--help") || has("-h") || has("/?") {
        say!("{HELP}");
        return Some(0);
    }
    if has("--measure-boot-ram") {
        // started by the one-shot task "Measure boot RAM"; it deletes the task itself
        let applied: Vec<String> = catalog::all().iter().filter(|i| engine::check(i) == State::Applied).map(|i| i.id.to_string()).collect();
        return Some(match afinador_core::measure::measure_boot(applied) {
            Ok(m) => {
                say!("{} {}", if en { "Memory in use:" } else { "Memória em uso:" }, if en { custom::human(m.in_use) } else { custom::human_pt(m.in_use) });
                0
            }
            Err(e) => {
                say!("{e}");
                1
            }
        });
    }
    if has("--check") {
        return Some(check(en, json));
    }
    if has("--background") {
        return Some(background(en, json));
    }
    if has("--diag") {
        return Some(diagnostics(en, json));
    }
    if has("--apply-recommended") {
        let ops = job::recommended_ops();
        if ops.is_empty() {
            say!("{}", if en { "Everything recommended is already applied." } else { "Tudo que é recomendado já está aplicado." });
            return Some(0);
        }
        let mut j = Job::for_me(ops);
        if !has("--no-restore-point") {
            if restore::protection_on() {
                j.restore_point = true;
            } else if has("--enable-protection") {
                j.enable_protection = true;
                j.restore_point = true;
            } else {
                say!(
                    "{}",
                    if en {
                        "System Protection is off: no restore point (pass --enable-protection to turn it on first). Every item can still be undone on its own."
                    } else {
                        "A Proteção do Sistema está desligada: sem ponto de restauração (use --enable-protection para ligar antes). Cada item continua com o próprio desfazer."
                    }
                );
            }
        }
        return Some(execute(j, en));
    }
    if has("--undo-all") {
        let ops = job::undo_all_ops();
        if ops.is_empty() {
            say!("{}", if en { "Nothing to undo." } else { "Nada para desfazer." });
            return Some(0);
        }
        return Some(execute(Job::for_me(ops), en));
    }
    Some(2)
}

fn cat_name(c: Category, en: bool) -> &'static str {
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

pub fn state_label(s: &State, en: bool) -> &'static str {
    match (s, en) {
        (State::Applied, false) => "aplicado",
        (State::Applied, true) => "applied",
        (State::NotApplied, false) => "não aplicado",
        (State::NotApplied, true) => "not applied",
        (State::Partial, false) => "em parte",
        (State::Partial, true) => "partial",
        (State::NotApplicable(_), false) => "não se aplica",
        (State::NotApplicable(_), true) => "not applicable",
        (State::Error(_), false) => "erro",
        (State::Error(_), true) => "error",
    }
}

fn check(en: bool, json: bool) -> i32 {
    let items = catalog::all();
    let mut rows = Vec::new();
    let mut recommended = Vec::new();
    for c in Category::ALL {
        if !json {
            say!("\n{}", cat_name(c, en));
        }
        for i in items.iter().filter(|i| i.category == c) {
            let s = engine::check(i);
            if json {
                rows.push(serde_json::json!({
                    "id": i.id, "category": c.id(), "state": s.id(), "recommended": i.recommended,
                    "name": i.text(en).name, "note": match &s { State::NotApplicable(t) | State::Error(t) => t.get(en).to_string(), _ => String::new() },
                }));
            } else {
                let note = match &s {
                    State::NotApplicable(t) | State::Error(t) => format!("  ({})", t.get(en)),
                    _ => String::new(),
                };
                say!("  {:<14} {}{}{}", state_label(&s, en), i.text(en).name, if i.recommended { " *" } else { "" }, note);
            }
            if i.recommended {
                recommended.push(s);
            }
        }
    }
    summary::save(recommended.iter());
    if json {
        say!("{}", serde_json::to_string_pretty(&rows).unwrap_or_default());
    } else {
        say!("\n* {}", if en { "recommended" } else { "recomendado" });
    }
    0
}

fn background(en: bool, json: bool) -> i32 {
    let inv = startup::inventory(1000);
    let mut v = inv.programs.clone();
    v.sort_by(|a, b| b.ram.cmp(&a.ram));
    if json {
        let rows: Vec<_> = v
            .iter()
            .map(|p| {
                serde_json::json!({
                    "name": p.name, "publisher": p.publisher, "class": format!("{:?}", p.class), "ram": p.ram, "cpu": p.cpu,
                    "running": p.running, "with_windows": p.with_windows, "autostarts": p.autostarts(), "tray": p.tray,
                    "entries": p.entries.iter().map(|e| serde_json::json!({"source": e.source, "enabled": e.enabled, "command": e.command})).collect::<Vec<_>>(),
                })
            })
            .collect();
        say!("{}", serde_json::to_string_pretty(&serde_json::json!({"programs": rows, "windows_ram": inv.windows_ram, "ram_in_use": inv.ram_in_use, "ram_total": inv.ram_total})).unwrap_or_default());
        return 0;
    }
    let h = |b: u64| if en { custom::human(b) } else { custom::human_pt(b) };
    say!(
        "{} {} / {}   Windows: {}",
        if en { "Memory in use:" } else { "Memória em uso:" },
        h(inv.ram_in_use),
        h(inv.ram_total),
        h(inv.windows_ram)
    );
    for p in v.iter().filter(|p| p.class != startup::Class::Windows) {
        say!(
            "{:>10} {:>5.1}%  {:<34} {:<28} {}{}",
            h(p.ram),
            p.cpu,
            p.name.chars().take(34).collect::<String>(),
            p.publisher.chars().take(28).collect::<String>(),
            if p.autostarts() { if en { "starts with Windows" } else { "abre com o Windows" } } else { "" },
            if p.class == startup::Class::Antivirus { if en { " (antivirus)" } else { " (antivírus)" } } else { "" }
        );
    }
    0
}

fn diagnostics(en: bool, json: bool) -> i32 {
    let all = diag::all();
    if json {
        say!("{}", serde_json::to_string_pretty(&all).unwrap_or_default());
        return 0;
    }
    for d in all {
        let mark = match d.level {
            diag::Level::Ok => "ok",
            diag::Level::Warn => "!!",
            diag::Level::Info => "i ",
            diag::Level::Unknown => "? ",
        };
        say!("[{mark}] {}\n     {}", d.title.get(en), d.text.get(en));
    }
    0
}

fn op_label(op: &Op, en: bool) -> String {
    let items = catalog::all();
    match op {
        Op::Apply(id) | Op::Undo(id) => catalog::find(&items, id).map(|i| i.text(en).name.to_string()).unwrap_or(id.clone()),
        Op::Startup(c) => c.entry.command.clone(),
        Op::Background { family, .. } => family.clone(),
    }
}

fn execute(j: Job, en: bool) -> i32 {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    match job::execute(&j, &exe) {
        Err(t) => {
            say!("{}", t.get(en));
            if t.pt.starts_with("Cancelado") {
                5
            } else {
                1
            }
        }
        Ok(res) => {
            if let Some(p) = &res.protection {
                match p {
                    Ok(_) => say!("{}", if en { "System Protection turned on." } else { "Proteção do Sistema ligada." }),
                    Err(e) => say!("{} {e}", if en { "System Protection could not be turned on:" } else { "Não deu para ligar a Proteção do Sistema:" }),
                }
            }
            if let Some(r) = &res.restore_point {
                match r {
                    Ok(_) => say!("{}", if en { "Restore point created." } else { "Ponto de restauração criado." }),
                    Err(t) => say!("{} {}", if en { "No restore point:" } else { "Sem ponto de restauração:" }, t.get(en)),
                }
            }
            let mut failed = 0;
            for (op, r) in j.ops.iter().zip(res.results.iter()) {
                if !r.ok {
                    failed += 1;
                }
                say!("  {} {}: {}", if r.ok { "ok" } else { "!!" }, op_label(op, en), r.message.get(en));
            }
            if failed > 0 {
                1
            } else {
                0
            }
        }
    }
}
