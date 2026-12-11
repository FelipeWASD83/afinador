//! afinador-bench: the Afinador's own benchmark. Draws a Vulkan scene into an off-screen image (no window, never
//! takes the focus), in two parts:
//!   GPU part: 2560 x 1440, a ray-marched scene drawn several times per frame (the graphics card is the limit);
//!   CPU part: a small image with thousands of draw calls fed by a CPU simulation (processor and driver are the limit).
//! Each round measures both parts; three rounds, the median is the result and the spread is the noise margin.
//!
//!   afinador-bench [--rounds 3] [--seconds 6] [--warmup 1.5] [--adapter <part of the name>] [--quick]
//!                  [--save] [--out <file.json>] [--list]
//!
//! Progress goes to stdout as `progress <0..1> <phase>`; the result as one line `result <json>`.

use afinador_core::measure::{self, Phase, Round, Run};
use bytemuck::{Pod, Zeroable};
use std::io::Write;
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    color: [f32; 4],
    offset: [f32; 2],
    scale: f32,
    iters: u32,
}

const GPU_W: u32 = 2560;
const GPU_H: u32 = 1440;
const GPU_PASSES: u32 = 4;
const GPU_ITERS: u32 = 96;
const CPU_DRAWS: usize = 12_000;
const CPU_SIZE: u32 = 256;

struct Cfg {
    rounds: usize,
    seconds: f64,
    warmup: f64,
    adapter: Option<String>,
    save: bool,
    out: Option<String>,
}

fn say(s: &str) {
    let mut o = std::io::stdout();
    let _ = writeln!(o, "{s}");
    let _ = o.flush();
}

/// A process with no window that is not in front is "background work" to Windows: on a CPU with P and E cores
/// (Core Ultra, Core 12th gen and later) it gets EcoQoS and drifts to the E cores, so the CPU part fell round after
/// round (measured: 200, 177, 128 fps). A game in front never gets that; asking Windows not to slow this process
/// down measures what a game would get. Process and main thread both, since the thread setting wins for the thread.
fn full_speed() {
    use windows::Win32::System::Threading::*;
    unsafe {
        let p = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        let _ = SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            &p as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        );
        let t = THREAD_POWER_THROTTLING_STATE {
            Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        let _ = SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            &t as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
        );
    }
}

fn main() {
    full_speed();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |f: &str| args.iter().any(|a| a == f);
    let val = |f: &str| args.iter().position(|a| a == f).and_then(|i| args.get(i + 1)).cloned();
    if has("--list") {
        let inst = instance();
        for a in pollster::block_on(inst.enumerate_adapters(wgpu::Backends::VULKAN)) {
            let i = a.get_info();
            say(&format!("{:?} | {} | {}", i.device_type, i.name, i.driver_info));
        }
        return;
    }
    let quick = has("--quick");
    let cfg = Cfg {
        rounds: val("--rounds").and_then(|v| v.parse().ok()).unwrap_or(if quick { 1 } else { 3 }).clamp(1, 9),
        seconds: val("--seconds").and_then(|v| v.parse().ok()).unwrap_or(if quick { 1.0 } else { 6.0 }),
        warmup: val("--warmup").and_then(|v| v.parse().ok()).unwrap_or(if quick { 0.3 } else { 1.5 }),
        adapter: val("--adapter"),
        save: has("--save"),
        out: val("--out"),
    };
    match run(&cfg) {
        Ok(r) => {
            if cfg.save {
                if let Err(e) = measure::add_run(r.clone()) {
                    say(&format!("error could not save: {e}"));
                }
            }
            if let Some(o) = &cfg.out {
                let _ = std::fs::write(o, serde_json::to_vec_pretty(&r).unwrap_or_default());
            }
            say(&format!("result {}", serde_json::to_string(&r).unwrap_or_default()));
        }
        Err(e) => {
            say(&format!("error {e}"));
            std::process::exit(1);
        }
    }
}

fn instance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::VULKAN, ..wgpu::InstanceDescriptor::new_without_display_handle() })
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bind: wgpu::BindGroup,
    uniforms: wgpu::Buffer,
    stride: u64,
    big: wgpu::TextureView,
    small: wgpu::TextureView,
}

fn setup(cfg: &Cfg) -> Result<(Gpu, wgpu::AdapterInfo), String> {
    let inst = instance();
    let adapters = pollster::block_on(inst.enumerate_adapters(wgpu::Backends::VULKAN));
    if adapters.is_empty() {
        return Err("no Vulkan graphics card found (driver without Vulkan?)".into());
    }
    let pick = match &cfg.adapter {
        Some(want) => adapters.into_iter().find(|a| a.get_info().name.to_lowercase().contains(&want.to_lowercase())),
        None => {
            // the dedicated card with the most memory, else whatever is there (never the software renderer)
            let mut v: Vec<wgpu::Adapter> = adapters.into_iter().filter(|a| a.get_info().device_type != wgpu::DeviceType::Cpu).collect();
            v.sort_by_key(|a| match a.get_info().device_type {
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::IntegratedGpu => 1,
                _ => 2,
            });
            v.into_iter().next()
        }
    }
    .ok_or("the chosen graphics card was not found")?;
    let info = pick.get_info();
    let (device, queue) = pollster::block_on(pick.request_device(&wgpu::DeviceDescriptor {
        label: Some("afinador-bench"),
        required_limits: wgpu::Limits::default().using_resolution(pick.limits()),
        ..Default::default()
    }))
    .map_err(|e| e.to_string())?;
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("scene"), source: wgpu::ShaderSource::Wgsl(include_str!("scene.wgsl").into()) });
    let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(32) },
            count: None,
        }],
    });
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bgl)], immediate_size: 0 });
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("scene"),
        layout: Some(&layout),
        vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let align = device.limits().min_uniform_buffer_offset_alignment as u64;
    let stride = 32u64.div_ceil(align) * align;
    let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("params"),
        size: stride * (CPU_DRAWS as u64 + GPU_PASSES as u64),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &bgl,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &uniforms, offset: 0, size: wgpu::BufferSize::new(32) }),
        }],
    });
    let tex = |w: u32, h: u32| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    let big = tex(GPU_W, GPU_H);
    let small = tex(CPU_SIZE, CPU_SIZE);
    Ok((Gpu { device, queue, pipeline, bind, uniforms, stride, big, small }, info))
}

/// Frame times of one part, measured as the time between frames with up to two frames in flight.
fn measure_part(g: &Gpu, cpu_part: bool, warmup: f64, seconds: f64, on_progress: &mut dyn FnMut(f64)) -> Phase {
    let mut times: Vec<f64> = Vec::with_capacity(20_000);
    let mut sim: Vec<[f32; 4]> = (0..CPU_DRAWS).map(|i| [i as f32 * 0.37, (i % 97) as f32 * 0.11, 0.0, 0.0]).collect();
    let mut staging: Vec<u8> = vec![0; g.stride as usize * CPU_DRAWS];
    let start = Instant::now();
    let mut last = Instant::now();
    let mut prev: Option<wgpu::SubmissionIndex> = None;
    let mut frame = 0u64;
    let total = warmup + seconds;
    loop {
        let t = start.elapsed().as_secs_f64();
        if t >= total {
            break;
        }
        let mut enc = g.device.create_command_encoder(&Default::default());
        if cpu_part {
            // a little physics per object, written as one uniform block each: the processor's share of a frame
            for (i, s) in sim.iter_mut().enumerate() {
                let mut x = s[0];
                let mut y = s[1];
                for _ in 0..12 {
                    let nx = x + 0.004 * (y * 1.7 + frame as f32 * 0.001).sin();
                    let ny = y + 0.004 * (x * 1.3).cos();
                    x = nx;
                    y = ny;
                }
                s[0] = x;
                s[1] = y;
                let p = Params {
                    color: [0.3 + 0.7 * (i % 7) as f32 / 7.0, 0.5, 0.9, 1.0],
                    offset: [x.sin() * 0.95, y.cos() * 0.95],
                    scale: 0.01,
                    iters: 0,
                };
                let o = i * g.stride as usize;
                staging[o..o + 32].copy_from_slice(bytemuck::bytes_of(&p));
            }
            g.queue.write_buffer(&g.uniforms, 0, &staging);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &g.small,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&g.pipeline);
            for i in 0..CPU_DRAWS {
                pass.set_bind_group(0, &g.bind, &[(i as u64 * g.stride) as u32]);
                pass.draw(0..3, 0..1);
            }
        } else {
            let base = CPU_DRAWS as u64 * g.stride;
            let mut data = vec![0u8; (g.stride * GPU_PASSES as u64) as usize];
            for k in 0..GPU_PASSES as usize {
                let p = Params {
                    color: [0.4 + 0.15 * k as f32, 0.7, 1.0 - 0.1 * k as f32, frame as f32 * 0.01 + k as f32],
                    offset: [0.0, 0.0],
                    scale: 1.0,
                    iters: GPU_ITERS,
                };
                let o = k * g.stride as usize;
                data[o..o + 32].copy_from_slice(bytemuck::bytes_of(&p));
            }
            g.queue.write_buffer(&g.uniforms, base, &data);
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &g.big,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&g.pipeline);
            for k in 0..GPU_PASSES as u64 {
                pass.set_bind_group(0, &g.bind, &[(base + k * g.stride) as u32]);
                pass.draw(0..3, 0..1);
            }
        }
        let idx = g.queue.submit(Some(enc.finish()));
        // keep at most two frames in flight, like a game with double buffering
        if let Some(p) = prev.take() {
            let _ = g.device.poll(wgpu::PollType::Wait { submission_index: Some(p), timeout: Some(Duration::from_secs(10)) });
        }
        prev = Some(idx);
        let now = Instant::now();
        let ft = now.duration_since(last).as_secs_f64() * 1000.0;
        last = now;
        if t >= warmup {
            times.push(ft);
        }
        frame += 1;
        if frame % 16 == 0 {
            on_progress((t / total).min(1.0));
        }
    }
    let _ = g.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) });
    phase(&times)
}

fn phase(times: &[f64]) -> Phase {
    if times.is_empty() {
        return Phase::default();
    }
    let total: f64 = times.iter().sum();
    let mut s = times.to_vec();
    s.sort_by(|a, b| a.total_cmp(b));
    let n = s.len();
    let worst = (n / 100).max(1);
    let worst_avg = s[n - worst..].iter().sum::<f64>() / worst as f64;
    let pct = |q: f64| s[((n as f64 - 1.0) * q).round() as usize];
    Phase {
        avg_fps: n as f64 / (total / 1000.0),
        low1_fps: 1000.0 / worst_avg,
        frametime_p50_ms: pct(0.5),
        frametime_p99_ms: pct(0.99),
        frames: n as u64,
    }
}

fn run(cfg: &Cfg) -> Result<Run, String> {
    say("progress 0 setup");
    let (g, info) = setup(cfg)?;
    let mut rounds = Vec::new();
    let steps = (cfg.rounds * 2) as f64;
    for r in 0..cfg.rounds {
        let base = (r * 2) as f64;
        let gpu = measure_part(&g, false, cfg.warmup, cfg.seconds, &mut |f| say(&format!("progress {:.3} gpu {}", (base + f) / steps, r + 1)));
        let cpu = measure_part(&g, true, cfg.warmup, cfg.seconds, &mut |f| say(&format!("progress {:.3} cpu {}", (base + 1.0 + f) / steps, r + 1)));
        let score = measure::score_of(&gpu, &cpu);
        say(&format!("round {} score {:.0} gpu {:.1} fps cpu {:.1} fps", r + 1, score, gpu.avg_fps, cpu.avg_fps));
        rounds.push(Round { score, gpu, cpu });
    }
    let (mid, noise) = measure::summarize(rounds.clone());
    Ok(Run {
        at: afinador_core::backup::now(),
        version: env!("CARGO_PKG_VERSION").into(),
        adapter: info.name.clone(),
        driver: format!("{} {}", info.driver, info.driver_info).trim().to_string(),
        score: mid.score,
        gpu: mid.gpu,
        cpu: mid.cpu,
        noise_pct: (noise * 10.0).round() / 10.0,
        rounds,
        applied: vec![],
        note: String::new(),
    })
}
