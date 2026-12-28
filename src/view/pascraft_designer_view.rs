//! View: o formulário em edição.

use eframe::egui::{
    self, Color32, ColorImage, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};

use super::pascraft_theme as theme;
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};

const MARGIN: f32 = 24.0;
const TITLE_HEIGHT: f32 = 28.0;
const GRID: f32 = 8.0;

struct Drag {
    name: String,
    /// Posição do componente quando o arrasto começou.
    left: i32,
    top: i32,
    /// Última posição enviada.
    sent: (i32, i32),
}

#[derive(Default)]
pub struct PasCraftDesignerView {
    texture: Option<TextureHandle>,
    texture_version: u64,
    drag: Option<Drag>,
    /// Canto do formulário na janela, no último quadro.
    pub origin: Option<Pos2>,
}

/// Encaixa na grade. Com Alt, move livremente.
fn snap(value: f32, free: bool) -> i32 {
    if free { value.round() as i32 } else { ((value / GRID).round() * GRID) as i32 }
}

fn to_image(width: usize, height: usize, bgra: &[u8]) -> ColorImage {
    let rgb: Vec<u8> = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
    ColorImage::from_rgb([width, height], &rgb)
}

impl PasCraftDesignerView {
    pub fn show(
        &mut self,
        ui: &mut Ui,
        controller: &PasCraftDesigner,
        tool: &mut Option<&'static str>,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        if let Some(error) = &controller.load_error {
            self.origin = None;
            let text = format!("Não foi possível abrir o formulário.\n{error}");
            ui.centered_and_justified(|ui| ui.colored_label(theme::WARNING, text));
            return;
        }
        if controller.image.is_empty() {
            self.origin = None;
            ui.centered_and_justified(|ui| ui.label("Preparando o designer..."));
            return;
        }
        if self.texture.is_none() || self.texture_version != controller.image_version {
            let image = to_image(design.width, design.height, &controller.image);
            match &mut self.texture {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => {
                    let texture = ui.ctx().load_texture("form", image, TextureOptions::LINEAR);
                    self.texture = Some(texture);
                }
            }
            self.texture_version = controller.image_version;
        }

        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let size = vec2(design.width as f32, design.height as f32);
            let total = size + vec2(MARGIN * 2.0, MARGIN * 2.0 + TITLE_HEIGHT);
            let (area, _) = ui.allocate_exact_size(total.max(ui.available_size()), Sense::hover());
            let form = Rect::from_min_size(
                area.min + vec2(MARGIN, MARGIN + TITLE_HEIGHT),
                size,
            );
            self.origin = Some(form.min);
            self.paint_form(ui, form, &design.caption);
            self.interact(ui, form, controller, tool, actions);
        });
    }

    fn paint_form(&self, ui: &Ui, form: Rect, caption: &str) {
        let painter = ui.painter();
        let title = Rect::from_min_max(form.min - vec2(0.0, TITLE_HEIGHT), form.right_top());
        painter.rect_filled(title, 0.0, theme::FIELD);
        painter.with_clip_rect(title.intersect(ui.clip_rect())).text(
            title.left_center() + vec2(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            caption,
            FontId::proportional(13.0),
            theme::TEXT,
        );
        if let Some(texture) = &self.texture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), form, uv, Color32::WHITE);
        }
        painter.rect_stroke(
            title.union(form),
            0.0,
            Stroke::new(1.0, theme::BORDER),
            StrokeKind::Outside,
        );
    }

    fn interact(
        &mut self,
        ui: &Ui,
        form: Rect,
        controller: &PasCraftDesigner,
        tool: &mut Option<&'static str>,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        let response = ui.interact(form, ui.scope_id().with("form"), Sense::click_and_drag());
        let local = |pos: Pos2| (pos - form.min) as Vec2;
        let free = ui.input(|i| i.modifiers.alt);

        if let Some(class) = *tool {
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let point = local(pos);
                let (parent, left, top) = design.drop_target(point.x as i32, point.y as i32);
                actions.push(Action::Add {
                    class: class.to_owned(),
                    parent,
                    left: snap(left as f32, free),
                    top: snap(top as f32, free),
                });
                *tool = None;
            }
            return;
        }

        let press = ui.input(|i| i.pointer.press_origin());
        if response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(pos) = press
        {
            response.request_focus();
            let point = local(pos);
            let hit = design.component_at(point.x as i32, point.y as i32);
            let name = hit.map_or(String::new(), |c| c.name.clone());
            self.drag = hit.map(|c| Drag {
                name: c.name.clone(),
                left: c.left,
                top: c.top,
                sent: (c.left, c.top),
            });
            if name != design.selected {
                actions.push(Action::Select(name));
            }
        }

        if let Some(drag) = &mut self.drag {
            let released = !ui.input(|i| i.pointer.primary_down());
            if (response.dragged() || response.drag_stopped())
                && let (Some(start), Some(now)) = (press, response.interact_pointer_pos())
            {
                let delta = now - start;
                let target = (
                    snap(drag.left as f32 + delta.x, free),
                    snap(drag.top as f32 + delta.y, free),
                );
                // Um movimento por vez: o próximo parte de onde o mouse estiver
                if target != drag.sent && (released || !controller.busy()) {
                    drag.sent = target;
                    actions.push(Action::Move {
                        name: drag.name.clone(),
                        left: target.0,
                        top: target.1,
                    });
                }
            }
            if released {
                self.drag = None;
            }
        }

        if response.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    response.id,
                    egui::EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
            self.keyboard(ui, controller, actions);
        }

        if let Some(selected) = design.find(&design.selected) {
            let frame = Rect::from_min_size(
                form.min + vec2(selected.x as f32, selected.y as f32),
                vec2(selected.width as f32, selected.height as f32),
            );
            let painter = ui.painter().with_clip_rect(form.expand(3.0).intersect(ui.clip_rect()));
            painter.rect_stroke(frame, 0.0, Stroke::new(1.5, theme::ACCENT), StrokeKind::Outside);
            let corners =
                [frame.left_top(), frame.right_top(), frame.left_bottom(), frame.right_bottom()];
            for corner in corners {
                let handle = Rect::from_center_size(corner, Vec2::splat(6.0));
                painter.rect_filled(handle, 0.0, theme::ACCENT);
            }
        }
    }

    fn keyboard(&self, ui: &Ui, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let design = &controller.design;
        let Some(selected) = design.find(&design.selected) else { return };
        if controller.busy() {
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Delete)) {
            actions.push(Action::Delete(selected.name.clone()));
            return;
        }
        let (dx, dy) = ui.input(|i| {
            let count = |key| i.num_presses(key) as i32;
            (
                count(Key::ArrowRight) - count(Key::ArrowLeft),
                count(Key::ArrowDown) - count(Key::ArrowUp),
            )
        });
        if (dx, dy) != (0, 0) {
            actions.push(Action::Move {
                name: selected.name.clone(),
                left: selected.left + dx,
                top: selected.top + dy,
            });
        }
    }
}
