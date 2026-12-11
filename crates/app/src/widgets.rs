//! Small drawing helpers shared by the pages.

use crate::theme::{self, *};
use egui::{Color32, CornerRadius, FontId, Margin, Response, RichText, Stroke, Ui};

pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(SURFACE)
        .stroke(Stroke::new(1.0, Color32::from_rgb(0x1A, 0x1A, 0x1E)))
        .corner_radius(CornerRadius::same(RADIUS_CARD))
        .inner_margin(Margin::symmetric(24, 20))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            // columns hand out justified layouts, which would justify text and stretch buttons
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), add).inner
        })
        .inner
}

/// A check box that stays visible on the dark cards (round, with a rim).
pub fn check(ui: &mut Ui, enabled: bool, on: &mut bool, mixed: bool) -> Response {
    ui.scope(|ui| {
        let v = &mut ui.visuals_mut().widgets;
        v.inactive.bg_stroke = Stroke::new(1.5, INK3);
        v.inactive.bg_fill = SURFACE2;
        v.hovered.bg_stroke = Stroke::new(1.5, INK2);
        v.active.bg_stroke = Stroke::new(1.5, INK);
        v.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        ui.add_enabled(enabled, egui::Checkbox::new(on, "").indeterminate(mixed))
    })
    .inner
}

pub fn h1(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(34.0, theme::brand())).color(INK));
}

pub fn h2(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(FontId::new(21.0, theme::brand())).color(INK));
}

pub fn sub(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).size(15.0).color(INK2));
}

pub fn small(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(RichText::new(text).size(13.0).color(color));
}

pub fn icon(text: &str, size: f32, color: Color32) -> RichText {
    RichText::new(text).font(FontId::new(size, theme::icons())).color(color)
}

/// White pill with black text: the main action of a screen.
pub fn primary(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(FontId::new(15.0, theme::bold())).color(Color32::BLACK))
            .fill(INK)
            .corner_radius(CornerRadius::same(255))
            .min_size(egui::vec2(0.0, 40.0)),
    )
}

pub fn primary_enabled(ui: &mut Ui, enabled: bool, text: &str) -> Response {
    ui.add_enabled_ui(enabled, |ui| primary(ui, text)).inner
}

/// Dark pill: the other actions.
pub fn button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).font(FontId::new(14.0, theme::bold())).color(INK))
            .fill(WELL)
            .corner_radius(CornerRadius::same(255))
            .min_size(egui::vec2(0.0, 32.0)),
    )
}

pub fn button_icon(ui: &mut Ui, ic: &str, text: &str) -> Response {
    let job = {
        let mut j = egui::text::LayoutJob::default();
        j.append(ic, 0.0, egui::TextFormat { font_id: FontId::new(13.0, theme::icons()), color: INK, valign: egui::Align::Center, ..Default::default() });
        j.append(text, 8.0, egui::TextFormat { font_id: FontId::new(14.0, theme::bold()), color: INK, valign: egui::Align::Center, ..Default::default() });
        j
    };
    ui.add(egui::Button::new(job).fill(WELL).corner_radius(CornerRadius::same(255)).min_size(egui::vec2(0.0, 32.0)))
}

/// A small rounded tag.
pub fn chip(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.5).color(color));
        });
}

pub fn chip_icon(ui: &mut Ui, ic: &str, text: &str, color: Color32) {
    egui::Frame::new()
        .fill(color.gamma_multiply(0.16))
        .corner_radius(CornerRadius::same(255))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            ui.horizontal(|ui| {
                ui.label(icon(ic, 11.0, color));
                ui.label(RichText::new(text).size(12.5).color(color));
            });
        });
}

/// A thin line between rows.
pub fn divider(ui: &mut Ui) {
    let r = ui.available_rect_before_wrap();
    let y = r.top() + 1.0;
    ui.painter().hline(r.left()..=r.right(), y, Stroke::new(1.0, Color32::from_rgb(0x1C, 0x1C, 0x20)));
    ui.add_space(3.0);
}

/// A round placeholder with the first letter, for programs without an icon.
pub fn letter_icon(ui: &mut Ui, name: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    ui.painter().circle_filled(rect.center(), size / 2.0, WELL);
    let c = name.chars().next().unwrap_or('?').to_uppercase().to_string();
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, c, FontId::new(size * 0.5, theme::bold()), INK2);
}
