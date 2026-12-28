//! View: o formulário em edição.

use eframe::egui::{
    self, Color32, ColorImage, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};

use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};

const MARGIN: f32 = 24.0;
const TITLE_HEIGHT: f32 = 28.0;
const GRID: f32 = 8.0;
/// Metade do alcance de uma alça.
const HANDLE: f32 = 5.0;

/// Lados que uma alça puxa. Todos falsos: move o componente inteiro.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Edges {
    left: bool,
    top: bool,
    right: bool,
    bottom: bool,
}

impl Edges {
    fn cursor(self) -> egui::CursorIcon {
        match (self.left || self.right, self.top || self.bottom) {
            (true, false) => egui::CursorIcon::ResizeHorizontal,
            (false, true) => egui::CursorIcon::ResizeVertical,
            (true, true) if self.left == self.top => egui::CursorIcon::ResizeNwSe,
            (true, true) => egui::CursorIcon::ResizeNeSw,
            (false, false) => egui::CursorIcon::Default,
        }
    }
}

struct Drag {
    /// Vazio: o formulário.
    name: String,
    edges: Edges,
    gesture: u64,
    /// left, top, width e height quando o arrasto começou.
    start: [i32; 4],
    /// Os últimos enviados.
    sent: [i32; 4],
}

#[derive(Default)]
pub struct PasCraftDesignerView {
    texture: Option<TextureHandle>,
    texture_version: u64,
    drag: Option<Drag>,
    gestures: u64,
    /// Quando uma seta moveu algo pela última vez.
    last_key: f64,
    /// Canto do formulário na janela, no último quadro.
    pub origin: Option<Pos2>,
}

/// Encaixa na grade. Com Alt, move livremente.
fn snap(value: f32, free: bool) -> i32 {
    if free { value.round() as i32 } else { ((value / GRID).round() * GRID) as i32 }
}

/// Alças em volta do retângulo. O formulário só cresce para a direita e para baixo.
fn handles(frame: Rect, form: bool) -> Vec<(Pos2, Edges)> {
    let mut result = Vec::new();
    for (x, left, right) in
        [(frame.left(), true, false), (frame.center().x, false, false), (frame.right(), false, true)]
    {
        for (y, top, bottom) in [
            (frame.top(), true, false),
            (frame.center().y, false, false),
            (frame.bottom(), false, true),
        ] {
            let edges = Edges { left, top, right, bottom };
            if edges != Edges::default() && !(form && (left || top)) {
                result.push((pos2(x, y), edges));
            }
        }
    }
    result
}

fn drag_target(drag: &Drag, delta: Vec2, free: bool) -> [i32; 4] {
    let [left, top, width, height] = drag.start;
    let edges = drag.edges;
    if edges == Edges::default() {
        let x = snap(left as f32 + delta.x, free);
        return [x, snap(top as f32 + delta.y, free), width, height];
    }
    // Cada lado encaixa na grade; o oposto fica parado
    let side = |start: i32, size: i32, first: bool, last: bool, delta: f32| {
        let (mut from, mut to) = (start, start + size);
        if first {
            from = snap(from as f32 + delta, free).min(to - 1);
        }
        if last {
            to = snap(to as f32 + delta, free).max(from + 1);
        }
        (from, to - from)
    };
    let (left, width) = side(left, width, edges.left, edges.right, delta.x);
    let (top, height) = side(top, height, edges.top, edges.bottom, delta.y);
    [left, top, width, height]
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
        tool: &mut Option<String>,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        if let Some(error) = &controller.load_error {
            self.origin = None;
            let text = format!("Não foi possível abrir o formulário.\n{error}");
            ui.centered_and_justified(|ui| ui.colored_label(theme::warning(), text));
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
        painter.rect_filled(title, 0.0, theme::field());
        painter.with_clip_rect(title.intersect(ui.clip_rect())).text(
            title.left_center() + vec2(10.0, 0.0),
            egui::Align2::LEFT_CENTER,
            caption,
            FontId::proportional(13.0),
            theme::text(),
        );
        if let Some(texture) = &self.texture {
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            painter.image(texture.id(), form, uv, Color32::WHITE);
        }
        painter.rect_stroke(
            title.union(form),
            0.0,
            Stroke::new(1.0, theme::border()),
            StrokeKind::Outside,
        );
    }

    fn interact(
        &mut self,
        ui: &Ui,
        form: Rect,
        controller: &PasCraftDesigner,
        tool: &mut Option<String>,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        // Um pouco maior, para alcançar as alças da borda
        let area = form.expand(HANDLE);
        let response = ui.interact(area, ui.scope_id().with("form"), Sense::click_and_drag());
        let selected = design.find(&design.selected);
        let frame = selected.map_or(form, |c| {
            Rect::from_min_size(
                form.min + vec2(c.x as f32, c.y as f32),
                vec2(c.width as f32, c.height as f32),
            )
        });
        // Um ícone não muda de tamanho, e o que está escondido não tem onde mostrar alças
        let fixed = selected.is_some_and(|c| c.icon || !c.shown);
        let handles = if fixed { Vec::new() } else { handles(frame, selected.is_none()) };
        let handle_at = |pos: Pos2| {
            let near = |at: Pos2| Rect::from_center_size(at, Vec2::splat(HANDLE * 2.0)).contains(pos);
            handles.iter().find(|(at, _)| near(*at)).map(|(_, edges)| *edges)
        };
        let local = |pos: Pos2| (pos - form.min) as Vec2;
        let free = ui.input(|i| i.modifiers.alt);

        if let Some(class) = tool.clone() {
            if response.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
            }
            if response.clicked()
                && let Some(pos) = response.interact_pointer_pos()
            {
                let point = local(pos);
                let (parent, left, top) = design.drop_target(point.x as i32, point.y as i32);
                actions.push(Action::Add {
                    class,
                    parent,
                    left: snap(left as f32, free),
                    top: snap(top as f32, free),
                });
                *tool = None;
                response.request_focus();
            }
            return;
        }

        if response.double_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let point = local(pos);
            let hit = design.component_at(point.x as i32, point.y as i32);
            self.drag = None;
            actions.push(Action::LinkEvent {
                name: hit.map_or(String::new(), |c| c.name.clone()),
                prop: String::new(),
                method: String::new(),
            });
            return;
        }

        let press = ui.input(|i| i.pointer.press_origin());
        if response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(pos) = press
        {
            response.request_focus();
            self.gestures += 1;
            let mut begin = |name: &str, edges: Edges, start: [i32; 4]| {
                self.drag = Some(Drag {
                    name: name.to_owned(),
                    edges,
                    gesture: self.gestures,
                    start,
                    sent: start,
                });
            };
            let form_size = [0, 0, design.width as i32, design.height as i32];
            if let Some(edges) = handle_at(pos) {
                let start = selected.map_or(form_size, |c| [c.left, c.top, c.width, c.height]);
                begin(&design.selected, edges, start);
            } else {
                let point = local(pos);
                let hit = design.component_at(point.x as i32, point.y as i32);
                if let Some(c) = hit {
                    begin(&c.name, Edges::default(), [c.left, c.top, c.width, c.height]);
                }
                let name = hit.map_or("", |c| &c.name);
                if name != design.selected {
                    actions.push(Action::Select(name.to_owned()));
                }
                if let Some(c) = hit.filter(|c| c.class == "TPageControl") {
                    let (x, y) = (point.x as i32, point.y as i32);
                    actions.push(Action::ShowPage { name: c.name.clone(), x, y });
                }
            }
        }

        if let Some(drag) = &mut self.drag {
            ui.ctx().set_cursor_icon(drag.edges.cursor());
            let released = !ui.input(|i| i.pointer.primary_down());
            if (response.dragged() || response.drag_stopped())
                && let (Some(start), Some(now)) = (press, response.interact_pointer_pos())
            {
                let target = drag_target(drag, now - start, free);
                // Um passo por vez: o próximo parte de onde o mouse estiver
                if target != drag.sent && (released || !controller.busy()) {
                    drag.sent = target;
                    let [left, top, width, height] = target;
                    let resizing = drag.edges != Edges::default();
                    actions.push(Action::Move {
                        name: drag.name.clone(),
                        left,
                        top,
                        size: resizing.then_some((width, height)),
                        gesture: drag.gesture,
                    });
                }
            }
            if released {
                self.drag = None;
            }
        } else if let Some(edges) = response.hover_pos().and_then(handle_at) {
            ui.ctx().set_cursor_icon(edges.cursor());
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

        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        for c in design.components.iter().filter(|c| c.icon) {
            let place = Rect::from_min_size(
                form.min + vec2(c.x as f32, c.y as f32),
                vec2(c.width as f32, c.height as f32),
            );
            painter.rect_filled(place, 3.0, theme::field());
            painter.rect_stroke(place, 3.0, Stroke::new(1.0, theme::border()), StrokeKind::Inside);
            icons::component(&painter, place.shrink(5.0), &c.class);
        }
        if selected.is_some_and(|c| c.shown) {
            painter.rect_stroke(frame, 0.0, Stroke::new(1.5, theme::accent()), StrokeKind::Outside);
        }
        for (at, _) in handles {
            painter.rect_filled(Rect::from_center_size(at, Vec2::splat(6.0)), 0.0, theme::accent());
        }
    }

    fn keyboard(&mut self, ui: &Ui, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let design = &controller.design;
        if controller.busy() {
            return;
        }
        let ctrl = |key| ui.input(|i| i.modifiers.command && i.key_pressed(key));
        let shift = ui.input(|i| i.modifiers.shift);
        if ctrl(Key::Y) || (ctrl(Key::Z) && shift) {
            actions.push(Action::Redo);
            return;
        }
        if ctrl(Key::Z) {
            actions.push(Action::Undo);
            return;
        }
        let Some(selected) = design.find(&design.selected) else { return };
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
            // Setas seguidas são um passo só de desfazer
            let now = ui.input(|i| i.time);
            if now - self.last_key > 1.0 {
                self.gestures += 1;
            }
            self.last_key = now;
            // Com Shift, muda o tamanho, como no Lazarus
            let size = (selected.width + dx, selected.height + dy);
            let (dx, dy) = if shift { (0, 0) } else { (dx, dy) };
            actions.push(Action::Move {
                name: selected.name.clone(),
                left: selected.left + dx,
                top: selected.top + dy,
                size: shift.then_some((size.0.max(1), size.1.max(1))),
                gesture: self.gestures,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizing_keeps_the_other_side() {
        let drag = |edges| Drag {
            name: String::new(),
            edges,
            gesture: 0,
            start: [10, 10, 75, 25],
            sent: [0; 4],
        };
        let right = Edges { right: true, ..Default::default() };
        assert_eq!(drag_target(&drag(right), vec2(20.0, 50.0), false), [10, 10, 94, 25]);
        let corner = Edges { left: true, top: true, ..Default::default() };
        assert_eq!(drag_target(&drag(corner), vec2(-5.0, 4.0), true), [5, 14, 80, 21]);
        // Passar do outro lado não inverte o componente
        assert_eq!(drag_target(&drag(corner), vec2(500.0, 500.0), true), [84, 34, 1, 1]);
        assert_eq!(drag_target(&drag(right), vec2(-500.0, 0.0), true), [10, 10, 1, 25]);
    }
}
