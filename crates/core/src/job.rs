//! A batch of changes. The window runs a batch itself when nothing in it needs admin; otherwise it writes the
//! batch to a file and starts `afinador.exe --worker <file>` elevated (one UAC prompt for the whole batch).
//! The worker writes the results next to it and exits.

use crate::backup::Store;
use crate::model::{State, Txt};
use crate::{catalog, engine, reg, restore, startup};
use serde::{Deserialize, Serialize};
use std::sync::OnceLock;

static TARGET_USER: OnceLock<String> = OnceLock::new();

/// `DOMAIN\user` of the person using the window (the worker may run under another admin account).
pub fn target_user() -> String {
    TARGET_USER.get().cloned().unwrap_or_else(crate::tasks::current_user)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Op {
    Apply(String),
    Undo(String),
    Startup(startup::Change),
    Background { family: String, allow: bool },
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Job {
    pub user_sid: String,
    pub user_name: String,
    pub data_dir: String,
    /// create a restore point before anything else
    pub restore_point: bool,
    /// turn System Protection on first (the person said yes to that)
    pub enable_protection: bool,
    pub ops: Vec<Op>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct OpResult {
    pub ok: bool,
    pub message: Txt,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct JobResult {
    /// None: not asked for
    pub restore_point: Option<Result<(), Txt>>,
    pub protection: Option<Result<(), String>>,
    pub results: Vec<OpResult>,
}

impl Job {
    pub fn for_me(ops: Vec<Op>) -> Job {
        Job {
            user_sid: crate::shell::current_sid(),
            user_name: crate::tasks::current_user(),
            data_dir: crate::paths::data_dir().to_string_lossy().to_string(),
            restore_point: false,
            enable_protection: false,
            ops,
        }
    }

    pub fn needs_admin(&self) -> bool {
        if self.restore_point || self.enable_protection {
            return true;
        }
        let items = catalog::all();
        self.ops.iter().any(|op| match op {
            Op::Apply(id) => items.iter().find(|i| i.id == id.as_str()).map(|i| i.admin).unwrap_or(true),
            // undoing an app removal only opens its Store page
            Op::Undo(id) => items.iter().find(|i| i.id == id.as_str()).map(|i| i.admin && !matches!(i.kind, crate::model::Kind::App(_))).unwrap_or(true),
            Op::Startup(c) => c.entry.needs_admin,
            Op::Background { .. } => false,
        })
    }
}

/// "Undo everything": every item the Afinador applied and still remembers, and every change of the background
/// list. Cleanup items are one-way and never listed.
pub fn undo_all_ops() -> Vec<Op> {
    let store = Store::load();
    let items = catalog::all();
    let mut ops: Vec<Op> = items
        .iter()
        .filter(|i| store.items.contains_key(i.id.as_ref()) && i.undoable() && !i.one_way)
        .map(|i| Op::Undo(i.id.to_string()))
        .collect();
    ops.extend(startup::restore_all_changes(&store).into_iter().map(Op::Startup));
    ops
}

/// The recommended items that are not applied yet on this PC (what "Optimize all" does with nothing unchecked).
/// The recommended cleanups (temporary files, update delivery cache) are part of it, as in the window.
pub fn recommended_ops() -> Vec<Op> {
    catalog::all()
        .iter()
        .filter(|i| i.recommended)
        .filter(|i| matches!(engine::check(i), State::NotApplied | State::Partial))
        .map(|i| Op::Apply(i.id.to_string()))
        .collect()
}

/// Runs a batch here, in this process. Used by the window (no admin needed) and by the elevated worker.
pub fn run(job: &Job) -> JobResult {
    if !job.user_sid.is_empty() && crate::shell::is_admin() && job.user_sid != crate::shell::current_sid() {
        // the worker runs as another account: point HKCU at the person's own registry
        reg::redirect_current_user(&job.user_sid);
    }
    if !job.user_name.is_empty() {
        let _ = TARGET_USER.set(job.user_name.clone());
    }
    if !job.data_dir.is_empty() {
        crate::paths::set_data_dir(job.data_dir.clone().into());
    }
    let mut res = JobResult::default();
    if job.enable_protection {
        res.protection = Some(restore::enable_protection());
    }
    if job.restore_point {
        res.restore_point = Some(restore::create("Afinador: antes de otimizar"));
    }
    let items = catalog::all();
    let mut store = Store::load();
    for op in &job.ops {
        let r = match op {
            Op::Apply(id) => match items.iter().find(|i| i.id == id.as_str()) {
                Some(item) => engine::apply(item, &mut store).map(|_| match engine::check(item) {
                    State::Applied => Txt::new("Aplicado.", "Applied."),
                    State::Partial => Txt::new("Aplicado em parte (o Windows recusou um dos valores).", "Partly applied (Windows refused one of the values)."),
                    _ => Txt::new("Aplicado (confere de novo depois de reiniciar).", "Applied (check again after restarting)."),
                }),
                None => Err(format!("unknown item {id}")),
            },
            Op::Undo(id) => match items.iter().find(|i| i.id == id.as_str()) {
                Some(item) => engine::undo(item, &mut store).map(|_| Txt::new("Desfeito.", "Undone.")),
                None => Err(format!("unknown item {id}")),
            },
            Op::Startup(c) => startup::apply(c, &mut store).map(|_| Txt::new("Feito.", "Done.")),
            Op::Background { family, allow } => {
                startup::set_background_permission(family, *allow).map(|_| Txt::new("Feito.", "Done."))
            }
        };
        res.results.push(match r {
            Ok(m) => OpResult { ok: true, message: m },
            Err(e) => OpResult { ok: false, message: Txt::new(e.clone(), e) },
        });
    }
    res
}

/// Elevated side: `--worker <job.json>` reads, runs and writes `<job.json>.result.json`.
pub fn worker_main(path: &str) -> i32 {
    let Ok(bytes) = std::fs::read(path) else { return 2 };
    let Ok(job) = serde_json::from_slice::<Job>(&bytes) else { return 3 };
    let res = run(&job);
    let out = format!("{path}.result.json");
    match std::fs::write(&out, serde_json::to_vec_pretty(&res).unwrap_or_default()) {
        Ok(_) => 0,
        Err(_) => 4,
    }
}

/// Window side: runs the batch here or through the elevated worker. Err(Txt) when the person cancelled the UAC
/// prompt or the worker failed.
pub fn execute(job: &Job, exe: &str) -> Result<JobResult, Txt> {
    if !job.needs_admin() || crate::shell::is_admin() {
        return Ok(run(job));
    }
    let dir = crate::paths::data_dir().join("jobs");
    let _ = std::fs::create_dir_all(&dir);
    let file = dir.join(format!("job-{}.json", crate::backup::now()));
    std::fs::write(&file, serde_json::to_vec_pretty(job).unwrap_or_default())
        .map_err(|e| Txt::new(format!("Não deu para gravar o pedido: {e}"), format!("Could not write the request: {e}")))?;
    let f = file.to_string_lossy().to_string();
    let code = crate::shell::run_elevated_and_wait(exe, &format!("--worker \"{f}\"")).map_err(|e| {
        if e == "cancelled" {
            Txt::new("Cancelado na janela do administrador: nada foi mudado.", "Cancelled at the administrator prompt: nothing was changed.")
        } else {
            Txt::new(format!("Não abriu como administrador: {e}"), format!("Could not start as administrator: {e}"))
        }
    })?;
    let out = format!("{f}.result.json");
    let res = std::fs::read(&out)
        .ok()
        .and_then(|b| serde_json::from_slice::<JobResult>(&b).ok())
        .ok_or_else(|| Txt::new(format!("O processo de administrador terminou sem resposta (código {code})."), format!("The administrator process ended without an answer (code {code}).")))?;
    let _ = std::fs::remove_file(&file);
    let _ = std::fs::remove_file(&out);
    Ok(res)
}
