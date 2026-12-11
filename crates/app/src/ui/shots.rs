//! `--shots <folder>`: opens the window off screen at 3440 x 1440 pixels, waits for the real data of this PC
//! (read only), and saves every page in Portuguese and English as PNG. Then it closes.

use super::{App, Msg, Page};
use std::path::PathBuf;
use std::sync::Arc;

pub struct Plan {
    dir: PathBuf,
    queue: Vec<(bool, Page)>,
    current: Option<(bool, Page)>,
    frames: u32,
    waiting: bool,
    sized: bool,
    settle: u32,
}

impl Plan {
    pub fn new(dir: String) -> Plan {
        let mut queue = Vec::new();
        for en in [false, true] {
            for p in Page::ALL {
                queue.push((en, p));
            }
        }
        queue.reverse();
        let dir = PathBuf::from(dir);
        let _ = std::fs::create_dir_all(&dir);
        Plan { dir, queue, current: None, frames: 0, waiting: false, sized: false, settle: 0 }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        // the scale of the monitor the hidden window lands on is only known once it is there: resize until the
        // picture is exactly 3440 x 1440 pixels
        let ppp = ctx.pixels_per_point();
        let inner = ctx.input(|i| i.viewport().inner_rect);
        let ok = inner.is_some_and(|r| (r.width() * ppp - 3440.0).abs() < 1.5 && (r.height() * ppp - 1440.0).abs() < 1.5);
        if !ok {
            if self.settle % 10 == 0 {
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(egui::vec2(3440.0 / ppp, 1440.0 / ppp)));
            }
            self.settle += 1;
            return;
        }
        if !self.sized {
            self.sized = true;
            self.settle = 0;
        }
        let ready = app.first_check_done && !app.checking && app.inventory.is_some() && app.diags.is_some();
        if !ready {
            return;
        }
        // icons arrive a little after the list
        if self.settle < 90 {
            self.settle += 1;
            return;
        }
        if self.waiting {
            return;
        }
        match self.current {
            None => match self.queue.pop() {
                Some((en, p)) => {
                    app.en = en;
                    app.page = p;
                    self.current = Some((en, p));
                    self.frames = 0;
                }
                None => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            },
            Some(_) => {
                self.frames += 1;
                if self.frames == 8 {
                    self.waiting = true;
                    let tx = app.tx.clone();
                    let c = ctx.clone();
                    ctx.request_screenshot(move |img| {
                        let _ = tx.send(Msg::Shot(img));
                        c.request_repaint();
                    });
                }
            }
        }
    }

    pub fn save(&mut self, img: &Arc<egui::ColorImage>) {
        if let Some((en, p)) = self.current.take() {
            let name = format!("{}-{}.png", if en { "en" } else { "pt" }, p.id());
            let [w, h] = img.resolution();
            let mut bytes = Vec::with_capacity(w * h * 4);
            for c in img.pixels() {
                let [r, g, b, _] = c.to_array();
                bytes.extend_from_slice(&[r, g, b, 255]);
            }
            if let Ok(f) = std::fs::File::create(self.dir.join(&name)) {
                let mut enc = png::Encoder::new(std::io::BufWriter::new(f), w as u32, h as u32);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                if let Ok(mut wr) = enc.write_header() {
                    let _ = wr.write_image_data(&bytes);
                }
            }
            eprintln!("shot {name} {w}x{h}");
        }
        self.waiting = false;
    }
}
