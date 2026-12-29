//! View: os painéis em volta do editor, que a pessoa arrasta, junta em abas e fecha.

use eframe::egui::{
    self, Align, Color32, CursorIcon, Id, Layout as Direction, Order, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

use super::pascraft_theme as theme;
use super::pascraft_widgets::{bold, card};
use crate::model::pascraft_layout::{Arranged, Layout, Panel, Place, Split};

/// O que desenhar neste pedaço da janela.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Center,
    Panel(Panel),
    /// Os botões do painel, à direita do título.
    Header(Panel),
}

#[derive(Default)]
pub struct PasCraftDockView {
    /// O painel que está sendo arrastado.
    pub dragging: Option<Panel>,
    /// Onde tudo ficou no último quadro.
    pub arranged: Arranged,
}

const HEADER: f32 = 24.0;

fn rect(place: Place) -> Rect {
    Rect::from_min_max(pos2(place.left, place.top), pos2(place.right, place.bottom))
}

fn close_button(ui: &mut Ui, panel: Panel) -> bool {
    let (place, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let response = response.on_hover_text(format!("Fechar {}. Volta pelo menu Exibir", panel.title()));
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Fechar {}", panel.title()))
    });
    if response.hovered() {
        ui.painter().rect_filled(place, 3.0, theme::border());
    }
    let color = if response.hovered() { theme::text() } else { theme::weak_text() };
    let x = place.shrink(5.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], Stroke::new(1.2, color));
    ui.painter().line_segment([x.right_top(), x.left_bottom()], Stroke::new(1.2, color));
    response.clicked()
}

impl PasCraftDockView {
    /// Devolve o painel que a pessoa mandou fechar.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        layout: &mut Layout,
        ready: &[Panel],
        content: &mut dyn FnMut(&mut Ui, Part),
    ) -> Option<Panel> {
        let area = ui.available_rect_before_wrap();
        let area = Place { left: area.left(), top: area.top(), right: area.right(), bottom: area.bottom() };
        let now = layout.arrange(area, ready);
        let mut closed = None;
        for (group, place) in &now.groups {
            let Some(front) = layout.front(*group, ready) else { continue };
            // O estado das listas segue o painel, e não o lugar
            let builder = UiBuilder::new().max_rect(rect(*place)).id_salt(("panel", front));
            ui.scope_builder(builder, |ui| {
                ui.set_clip_rect(rect(*place).intersect(ui.clip_rect()));
                card().show(ui, |ui| {
                    let size = ui.available_size();
                    ui.set_min_size(size);
                    let shown = layout.shown(*group, ready);
                    if let Some(panel) = self.header(ui, &shown, front, content, &mut closed) {
                        layout.groups[*group].active = panel;
                    }
                    ui.add_space(2.0);
                    content(ui, Part::Panel(front));
                });
            });
        }
        let builder = UiBuilder::new().max_rect(rect(now.center)).id_salt("center");
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(rect(now.center).intersect(ui.clip_rect()));
            content(ui, Part::Center);
        });
        self.splits(ui, layout, ready, &now);
        self.drag(ui, layout, ready, &now);
        if let Some(panel) = closed {
            layout.close(panel);
        }
        self.arranged = now;
        closed
    }

    /// O título, ou as abas, por onde o painel é arrastado. Devolve a aba escolhida.
    fn header(
        &mut self,
        ui: &mut Ui,
        shown: &[Panel],
        front: Panel,
        content: &mut dyn FnMut(&mut Ui, Part),
        closed: &mut Option<Panel>,
    ) -> Option<Panel> {
        let mut chosen = None;
        let size = vec2(ui.available_width(), HEADER);
        ui.allocate_ui_with_layout(size, Direction::right_to_left(Align::Center), |ui| {
            if close_button(ui, front) {
                *closed = Some(front);
            }
            content(ui, Part::Header(front));
            ui.with_layout(Direction::left_to_right(Align::Center), |ui| {
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.x = 2.0;
                for panel in shown {
                    let alone = shown.len() == 1;
                    let color = if *panel == front && !alone { theme::text() } else { theme::weak_text() };
                    let text = ui.painter().layout_no_wrap(panel.title().to_owned(), bold(12.0), color);
                    // Sozinho, a linha toda serve para arrastar
                    let width = if alone { ui.available_width() } else { text.size().x + 14.0 };
                    let (_, place) = ui.allocate_space(vec2(width, HEADER));
                    let title = ui.interact(place, Id::unique(("panel title", panel)), Sense::click_and_drag());
                    title.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Tab, true, *panel == front, panel.title())
                    });
                    if !alone && (*panel == front || title.hovered()) {
                        ui.painter().rect_filled(place.shrink2(vec2(0.0, 1.0)), 4.0, theme::raised());
                    }
                    let left = place.left() + if alone { 0.0 } else { 7.0 };
                    ui.painter().galley(pos2(left, place.center().y - text.size().y / 2.0), text, color);
                    if title.clicked() {
                        chosen = Some(*panel);
                    }
                    if title.drag_started_by(egui::PointerButton::Primary) {
                        self.dragging = Some(*panel);
                    }
                }
            });
        });
        chosen
    }

    fn splits(&self, ui: &mut Ui, layout: &mut Layout, ready: &[Panel], now: &Arranged) {
        for (split, line) in &now.splits {
            let upright = line.width() < line.height();
            let around = rect(*line).expand2(if upright { vec2(4.0, -4.0) } else { vec2(-4.0, 4.0) });
            let name = match split {
                Split::Region(region) => format!("{region:?}"),
                Split::Groups(a, b) => format!("{:?} {:?}", layout.groups[*a].panels[0], layout.groups[*b].panels[0]),
            };
            let response = ui.interact(around, Id::unique(("panel split", name)), Sense::drag());
            if response.hovered() || response.dragged() {
                let cursor = if upright { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical };
                ui.ctx().set_cursor_icon(cursor);
                ui.painter().rect_filled(around.shrink(3.0), 1.0, theme::accent().gamma_multiply(0.7));
            }
            if response.dragged()
                && let Some(mouse) = response.interact_pointer_pos()
            {
                layout.resize(*split, mouse.x, mouse.y, now, ready);
                ui.ctx().request_repaint();
            }
        }
    }

    fn drag(&mut self, ui: &mut Ui, layout: &mut Layout, ready: &[Panel], now: &Arranged) {
        let Some(panel) = self.dragging else { return };
        // No toque, o dedo some da tela no mesmo quadro em que solta: vale a última posição
        let (mouse, down) = ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
        let target = mouse.and_then(|m| layout.target(panel, m.x, m.y, now, ready));
        if !down || !ready.contains(&panel) {
            self.dragging = None;
            if let Some((target, _)) = target.filter(|_| ready.contains(&panel)) {
                layout.move_to(panel, target);
            }
            ui.ctx().request_repaint();
            return;
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("panel drag")));
        if let Some((_, place)) = target {
            let place = rect(place).shrink(3.0);
            painter.rect_filled(place, 8.0, theme::accent().gamma_multiply(0.25));
            painter.rect_stroke(place, 8.0, Stroke::new(2.0, theme::accent()), StrokeKind::Inside);
        }
        if let Some(mouse) = mouse {
            let color: Color32 = theme::text();
            let text = painter.layout_no_wrap(panel.title().to_owned(), bold(12.0), color);
            let label = Rect::from_min_size(mouse + vec2(14.0, 12.0), text.size()).expand2(vec2(8.0, 5.0));
            painter.rect(label, 5.0, theme::raised(), Stroke::new(1.0, theme::border()), StrokeKind::Inside);
            painter.galley(label.min + vec2(8.0, 5.0), text, color);
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        ui.ctx().request_repaint();
    }
}
