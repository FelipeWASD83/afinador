//! Measurements kept over time: benchmark runs (`bench.json`, written by afinador-bench.exe) and memory at sign-in
//! (`bootram.json`, written by the one-shot task "Measure boot RAM").

use crate::{paths, procs, startup, tasks};
use serde::{Deserialize, Serialize};

/// One phase of the benchmark (the GPU-heavy or the CPU-heavy part).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Phase {
    pub avg_fps: f64,
    /// 1% low: the average of the slowest 1% of frames, as FPS
    pub low1_fps: f64,
    pub frametime_p50_ms: f64,
    pub frametime_p99_ms: f64,
    pub frames: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Round {
    pub score: f64,
    pub gpu: Phase,
    pub cpu: Phase,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Run {
    /// unix seconds
    pub at: u64,
    pub version: String,
    pub adapter: String,
    pub driver: String,
    /// the round with the median score
    pub score: f64,
    pub gpu: Phase,
    pub cpu: Phase,
    /// spread of the round scores, in percent of the median: a difference smaller than this is noise
    pub noise_pct: f64,
    pub rounds: Vec<Round>,
    /// what was applied at the time (item ids), to tell "before" from "after"
    #[serde(default)]
    pub applied: Vec<String>,
    #[serde(default)]
    pub note: String,
}

pub fn score_of(gpu: &Phase, cpu: &Phase) -> f64 {
    (gpu.avg_fps.max(0.0) * cpu.avg_fps.max(0.0)).sqrt() * 10.0
}

/// Median of the rounds by score, and the spread.
pub fn summarize(rounds: Vec<Round>) -> (Round, f64) {
    let mut r = rounds.clone();
    r.sort_by(|a, b| a.score.total_cmp(&b.score));
    let mid = r.get(r.len() / 2).cloned().unwrap_or_default();
    let spread = match (r.first(), r.last()) {
        (Some(a), Some(b)) if mid.score > 0.0 => (b.score - a.score) / mid.score * 100.0,
        _ => 0.0,
    };
    // a single round has no measured spread: assume 2%, the usual run-to-run noise of a busy desktop
    let noise = if r.len() < 2 { 2.0 } else { spread.max(1.0) };
    (mid, noise)
}

#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    /// percent, positive is better
    Better(f64),
    Worse(f64),
    /// inside the noise of either run
    Same(f64),
}

/// The smallest margin a comparison uses. The spread of three rounds in a row underestimates how much a whole run
/// moves from one run to the next: on a Core Ultra desktop with nothing changed, three runs a few minutes
/// apart scored 1732, 1812 and 1842 (up to 6.3% apart) while each had a spread of 1 to 3.5% (11/12/2026). Below this,
/// a difference is not called a gain.
pub const RUN_TO_RUN_FLOOR: f64 = 7.0;

/// The margin a comparison between these two runs uses.
pub fn margin(before: &Run, after: &Run) -> f64 {
    before.noise_pct.max(after.noise_pct).max(RUN_TO_RUN_FLOOR)
}

pub fn compare(before: &Run, after: &Run) -> Verdict {
    if before.score <= 0.0 {
        return Verdict::Same(0.0);
    }
    let pct = (after.score - before.score) / before.score * 100.0;
    let noise = margin(before, after);
    if pct.abs() <= noise {
        Verdict::Same(pct)
    } else if pct > 0.0 {
        Verdict::Better(pct)
    } else {
        Verdict::Worse(pct)
    }
}

pub fn runs() -> Vec<Run> {
    std::fs::read(paths::file("bench.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

pub fn add_run(r: Run) -> Result<(), String> {
    let mut v = runs();
    v.push(r);
    paths::write_atomic(&paths::file("bench.json"), &serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())
}

pub fn remove_run(at: u64) -> Result<(), String> {
    let mut v = runs();
    v.retain(|r| r.at != at);
    paths::write_atomic(&paths::file("bench.json"), &serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------- memory at sign-in

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BootRam {
    pub at: u64,
    /// minutes between sign-in and the measurement
    pub minutes_after_logon: f64,
    pub in_use: u64,
    pub total: u64,
    pub windows: u64,
    /// the heaviest programs then (name, bytes)
    pub top: Vec<(String, u64)>,
    #[serde(default)]
    pub applied: Vec<String>,
}

const BOOT_TASK: &str = "Measure boot RAM";

pub fn boot_runs() -> Vec<BootRam> {
    std::fs::read(paths::file("bootram.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The one-shot task exists (a measurement is waiting for the next sign-in).
pub fn boot_pending() -> Option<String> {
    tasks::ours().into_iter().find(|t| t.path.ends_with(BOOT_TASK)).map(|t| t.path)
}

/// Creates the one-shot task: at the next sign-in, `minutes` later, `exe --measure-boot-ram` records memory and
/// deletes the task.
pub fn schedule_boot(exe: &str, minutes: u32) -> Result<String, String> {
    let wd = std::path::Path::new(exe).parent().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    tasks::create_logon_task(
        BOOT_TASK,
        &tasks::current_user(),
        exe,
        "--measure-boot-ram",
        &format!("PT{}M", minutes.max(1)),
        &wd,
        "Afinador: measures memory once after the next sign-in, then deletes itself.",
    )
}

pub fn cancel_boot() -> Result<(), String> {
    match boot_pending() {
        Some(p) => tasks::delete(&p),
        None => Ok(()),
    }
}

/// Runs from the task: records memory now and removes the task, whatever happens.
pub fn measure_boot(applied: Vec<String>) -> Result<BootRam, String> {
    let inv = startup::inventory(1000);
    let (in_use, total) = procs::memory_in_use();
    let now = procs::now_filetime();
    let minutes = if inv.logon_filetime > 0 { (now - inv.logon_filetime) as f64 / 600_000_000.0 } else { 0.0 };
    let mut progs: Vec<(String, u64)> = inv
        .programs
        .iter()
        .filter(|p| p.class != startup::Class::Windows && p.running)
        .map(|p| (p.name.clone(), p.ram))
        .collect();
    progs.sort_by(|a, b| b.1.cmp(&a.1));
    progs.truncate(12);
    let m = BootRam {
        at: crate::backup::now(),
        minutes_after_logon: (minutes * 10.0).round() / 10.0,
        in_use,
        total,
        windows: inv.windows_ram,
        top: progs,
        applied,
    };
    let mut v = boot_runs();
    v.push(m.clone());
    let saved = paths::write_atomic(&paths::file("bootram.json"), &serde_json::to_vec_pretty(&v).unwrap_or_default()).map_err(|e| e.to_string());
    let _ = cancel_boot();
    saved.map(|_| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(score: f64, noise: f64) -> Run {
        Run { score, noise_pct: noise, ..Default::default() }
    }

    #[test]
    fn verdicts() {
        assert!(matches!(compare(&run(1000.0, 2.0), &run(1015.0, 1.0)), Verdict::Same(_)));
        // the 4.6% and 6.3% seen between runs with nothing changed are not gains
        assert!(matches!(compare(&run(1732.0, 2.9), &run(1812.5, 3.5)), Verdict::Same(_)));
        assert!(matches!(compare(&run(1732.0, 2.9), &run(1842.0, 1.2)), Verdict::Same(_)));
        assert!(matches!(compare(&run(1000.0, 2.0), &run(1080.0, 1.0)), Verdict::Better(p) if (p - 8.0).abs() < 1e-9));
        assert!(matches!(compare(&run(1000.0, 1.0), &run(900.0, 1.0)), Verdict::Worse(_)));
        assert!(matches!(compare(&run(1000.0, 9.0), &run(1080.0, 1.0)), Verdict::Same(_)));
    }

    #[test]
    fn median_and_noise() {
        let r = |s| Round { score: s, ..Default::default() };
        let (m, n) = summarize(vec![r(100.0), r(104.0), r(102.0)]);
        assert_eq!(m.score, 102.0);
        assert!((n - 4.0 / 102.0 * 100.0).abs() < 1e-9);
        let (_, n1) = summarize(vec![r(100.0), r(100.1), r(100.2)]);
        assert_eq!(n1, 1.0);
    }
}
