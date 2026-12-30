//! View: os painéis em volta do editor, que a pessoa arrasta, junta em abas e fecha.

use eframe::egui::{
    self, Align, Color32, CursorIcon, Id, Layout as Direction, Order, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, pos2, vec2,
};

use super::pascraft_main_view::tab_target;
use super::pascraft_theme as theme;
use super::pascraft_widgets::{bold, card};
use crate::model::pascraft_layout::{Arranged, Layout, Panel, Place, Region, Split, Target};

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
    /// O painel oculto que está aberto por cima do editor.
    pub over: Option<Panel>,
    /// Quadros até ele se esconder: um campo com texto digitado ainda precisa confirmar.
    leaving: Option<u8>,
    /// Os títulos à vista: a fileira inteira e onde está cada aba.
    bars: Vec<(Rect, Vec<(Panel, Rect)>)>,
}

/// O que a pessoa pediu nos botões de um painel.
#[derive(Default)]
struct Asked {
    close: Option<Panel>,
    /// O alfinete.
    pin: Option<Panel>,
    front: Option<Panel>,
}

const HEADER: f32 = 24.0;

fn rect(place: Place) -> Rect {
    Rect::from_min_max(pos2(place.left, place.top), pos2(place.right, place.bottom))
}

/// Em pé, o painel está fixo; deitado, ele se esconde sozinho.
fn pin_button(ui: &mut Ui, panel: Panel, hidden: bool) -> bool {
    let (place, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let (name, hint) = if hidden {
        ("Fixar", "Fixar o painel ao lado do editor")
    } else {
        ("Esconder", "Esconder na borda. Um clique na aba abre por cima do editor")
    };
    let response = response.on_hover_text(hint);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {}", panel.title()))
    });
    if response.hovered() {
        ui.painter().rect_filled(place, 3.0, theme::border());
    }
    let color = if response.hovered() { theme::text() } else { theme::weak_text() };
    let at = |x: f32, y: f32| place.center() + if hidden { vec2(y, x) } else { vec2(x, -y) };
    let stroke = Stroke::new(1.2, color);
    for (a, b) in [
        ((-2.0, 5.0), (2.0, 5.0)),
        ((-2.0, 5.0), (-2.0, 0.0)),
        ((2.0, 5.0), (2.0, 0.0)),
        ((-4.0, 0.0), (4.0, 0.0)),
        ((0.0, 0.0), (0.0, -5.0)),
    ] {
        ui.painter().line_segment([at(a.0, a.1), at(b.0, b.1)], stroke);
    }
    response.clicked()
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
    /// Traz o painel para a frente, mesmo que ele esteja oculto em uma borda.
    pub fn bring(&mut self, layout: &mut Layout, panel: Panel) {
        layout.open(panel);
        if layout.is_hidden(panel) {
            (self.over, self.leaving) = (Some(panel), None);
        }
    }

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
        let mut asked = Asked::default();
        self.bars.clear();
        for (group, place) in &now.groups {
            let Some(front) = layout.front(*group, ready) else { continue };
            let shown = layout.shown(*group, ready);
            self.card(ui, *place, &shown, front, false, content, &mut asked);
            if let Some(panel) = asked.front.take() {
                layout.groups[*group].active = panel;
            }
        }
        let builder = UiBuilder::new().max_rect(rect(now.center)).id_salt("center");
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(rect(now.center).intersect(ui.clip_rect()));
            content(ui, Part::Center);
        });
        self.splits(ui, layout, ready, &now);
        self.strips(ui, layout, ready, &now);
        self.show_over(ui, layout, ready, &now, content, &mut asked);
        self.drag(ui, layout, ready, &now);
        if let Some(panel) = asked.pin {
            layout.hide(panel, !layout.is_hidden(panel));
            (self.over, self.leaving) = (None, None);
        }
        if let Some(panel) = asked.close {
            layout.close(panel);
            ui.ctx().request_repaint();
        }
        self.arranged = now;
        asked.close
    }

    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &mut Ui,
        place: Place,
        shown: &[Panel],
        front: Panel,
        hidden: bool,
        content: &mut dyn FnMut(&mut Ui, Part),
        asked: &mut Asked,
    ) {
        // O estado das listas segue o painel, e não o lugar
        let builder = UiBuilder::new().max_rect(rect(place)).id_salt(("panel", front));
        ui.scope_builder(builder, |ui| {
            ui.set_clip_rect(rect(place).intersect(ui.clip_rect()));
            card().show(ui, |ui| {
                let size = ui.available_size();
                ui.set_min_size(size);
                self.header(ui, shown, front, hidden, content, asked);
                ui.add_space(2.0);
                content(ui, Part::Panel(front));
            });
        });
    }

    /// As abas dos ocultos, nas bordas da janela.
    fn strips(&mut self, ui: &mut Ui, layout: &mut Layout, ready: &[Panel], now: &Arranged) {
        for (region, strip, groups) in &now.strips {
            let side = region.is_side();
            let mut at = 4.0;
            for group in groups {
                for panel in layout.shown(*group, ready) {
                    let open = self.over == Some(panel);
                    let color = if open { theme::text() } else { theme::weak_text() };
                    let text = ui.painter().layout_no_wrap(panel.title().to_owned(), bold(12.0), color);
                    let length = text.size().x + 18.0;
                    let corner = pos2(strip.left, strip.top);
                    let place = if side {
                        Rect::from_min_size(corner + vec2(0.0, at), vec2(strip.width(), length))
                    } else {
                        Rect::from_min_size(corner + vec2(at, 0.0), vec2(length, strip.height()))
                    };
                    let place = place.shrink(2.0);
                    let tab = ui.interact(place, Id::unique(("panel edge", panel)), Sense::click());
                    tab.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, open, panel.title()));
                    if open || tab.hovered() {
                        ui.painter().rect_filled(place, 4.0, theme::raised());
                    }
                    let (width, height) = (text.size().x, text.size().y);
                    // Nas laterais o texto fica deitado: de baixo para cima na esquerda
                    let (offset, angle) = match region {
                        Region::Left => (vec2(-height, width) / 2.0, -std::f32::consts::FRAC_PI_2),
                        Region::Right => (vec2(height, -width) / 2.0, std::f32::consts::FRAC_PI_2),
                        _ => (vec2(-width, -height) / 2.0, 0.0),
                    };
                    let shape = egui::epaint::TextShape::new(place.center() + offset, text, color);
                    ui.painter().add(shape.with_angle(angle));
                    if tab.clicked() {
                        self.leaving = None;
                        self.over = if open { None } else { Some(panel) };
                        layout.groups[*group].active = panel;
                        ui.ctx().request_repaint();
                    }
                    at += length;
                }
                at += 10.0;
            }
        }
    }

    /// O painel oculto que a pessoa abriu, por cima do editor.
    fn show_over(
        &mut self,
        ui: &mut Ui,
        layout: &mut Layout,
        ready: &[Panel],
        now: &Arranged,
        content: &mut dyn FnMut(&mut Ui, Part),
        asked: &mut Asked,
    ) {
        let can = |p: &Panel| ready.contains(p) && layout.is_hidden(*p) && !layout.is_closed(*p);
        self.over = self.over.filter(can).filter(|_| self.dragging.is_none());
        let Some((panel, (place, line))) = self.over.and_then(|p| Some((p, layout.over(p, now)?))) else {
            self.leaving = None;
            return;
        };
        let area = egui::Area::new(Id::unique("panel over"))
            .fixed_pos(pos2(place.left, place.top))
            .constrain(false)
            .fade_in(false);
        area.show(ui.ctx(), |ui| {
            let whole = rect(place);
            ui.set_clip_rect(whole);
            ui.painter().rect_filled(whole, 8.0, theme::chrome());
            self.card(ui, place, &[panel], panel, true, content, asked);
            let upright = line.width() < line.height();
            let handle = rect(line).expand2(if upright { vec2(4.0, -4.0) } else { vec2(-4.0, 4.0) });
            let handle = ui.interact(handle.intersect(whole), Id::unique("panel over split"), Sense::drag());
            if handle.hovered() || handle.dragged() {
                ui.ctx().set_cursor_icon(if upright { CursorIcon::ResizeHorizontal } else { CursorIcon::ResizeVertical });
                ui.painter().rect_filled(handle.rect, 1.0, theme::accent().gamma_multiply(0.7));
            }
            if handle.dragged()
                && let Some(mouse) = handle.interact_pointer_pos()
            {
                layout.resize_over(panel, mouse.x, mouse.y, now);
                ui.ctx().request_repaint();
            }
        });
        // Um clique fora esconde. Uma lista ou janela aberta a partir dele não conta como fora
        let press = ui.input(|i| i.pointer.any_pressed().then(|| i.pointer.interact_pos()).flatten());
        if let Some(mouse) = press.filter(|m| !rect(place).contains(*m))
            && !egui::Popup::is_any_open(ui.ctx())
            && ui.ctx().layer_id_at(mouse).is_none_or(|layer| layer.order == Order::Background)
            && !now.strips.iter().any(|(_, strip, _)| rect(*strip).contains(mouse))
        {
            self.leaving = Some(3);
        }
        if let Some(left) = self.leaving
            && !ui.input(|i| i.pointer.any_down())
        {
            self.leaving = left.checked_sub(1);
            if self.leaving.is_none() {
                self.over = None;
            }
            ui.ctx().request_repaint();
        }
    }

    /// O título, ou as abas, por onde o painel é arrastado.
    fn header(
        &mut self,
        ui: &mut Ui,
        shown: &[Panel],
        front: Panel,
        hidden: bool,
        content: &mut dyn FnMut(&mut Ui, Part),
        asked: &mut Asked,
    ) {
        let size = vec2(ui.available_width(), HEADER);
        // Os botões também contam: a ponta da fileira é fácil de passar
        let bar = Rect::from_min_size(ui.cursor().min, size);
        ui.allocate_ui_with_layout(size, Direction::right_to_left(Align::Center), |ui| {
            if close_button(ui, front) {
                asked.close = Some(front);
            }
            if pin_button(ui, front, hidden) {
                asked.pin = Some(front);
            }
            content(ui, Part::Header(front));
            ui.with_layout(Direction::left_to_right(Align::Center), |ui| {
                let mut tabs = Vec::new();
                // Sem lugar para todas, elas encolhem juntas
                let font = bold(12.0);
                let width = |panel: &Panel| {
                    let text = panel.title().to_owned();
                    ui.painter().layout_no_wrap(text, font.clone(), theme::text()).size().x + 14.0
                };
                let all: f32 = shown.iter().map(|p| width(p) + 2.0).sum();
                let fit = (ui.available_width() / all).min(1.0);
                ui.set_clip_rect(ui.max_rect().intersect(ui.clip_rect()));
                ui.spacing_mut().item_spacing.x = 2.0;
                for panel in shown {
                    let alone = shown.len() == 1;
                    let color = if *panel == front && !alone { theme::text() } else { theme::weak_text() };
                    let mut job =
                        egui::text::LayoutJob::simple_singleline(panel.title().to_owned(), bold(12.0), color);
                    let full = ui.painter().layout_job(job.clone()).size().x;
                    if fit < 1.0 {
                        let room = if alone { ui.available_width() } else { (full + 14.0) * fit - 10.0 };
                        job.wrap = egui::text::TextWrapping::truncate_at_width(room.max(8.0));
                    }
                    let text = ui.painter().layout_job(job);
                    // Sozinho, a linha toda serve para arrastar
                    let width = if alone { ui.available_width() } else { (full + 14.0) * fit };
                    let (_, place) = ui.allocate_space(vec2(width, HEADER));
                    tabs.push((*panel, place));
                    let title = ui.interact(place, Id::unique(("panel title", panel)), Sense::click_and_drag());
                    title.widget_info(|| {
                        egui::WidgetInfo::selected(egui::Role::Tab, true, *panel == front, panel.title())
                    });
                    if !alone && (*panel == front || title.hovered()) {
                        ui.painter().rect_filled(place.shrink2(vec2(0.0, 1.0)), 4.0, theme::raised());
                    }
                    let left = place.left() + if alone { 0.0 } else { 7.0 * fit };
                    ui.painter().galley(pos2(left, place.center().y - text.size().y / 2.0), text, color);
                    if fit < 1.0 && self.dragging.is_none() {
                        title.clone().on_hover_text(panel.title());
                    }
                    if title.clicked() {
                        asked.front = Some(*panel);
                    }
                    if title.drag_started_by(egui::PointerButton::Primary) {
                        self.dragging = Some(*panel);
                    }
                }
                self.bars.push((bar, tabs));
            });
        });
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
        // Na fileira de abas o arraste só muda a ordem; um pouco fora dela o painel se solta
        let bar = mouse.and_then(|m| self.bars.iter().find(|(bar, _)| bar.expand2(vec2(8.0, 7.0)).contains(m)));
        if let Some((mouse, (_, tabs))) = mouse.zip(bar)
            && down
            && tabs.len() > 1
            && let Some(from) = tabs.iter().position(|(p, _)| *p == panel)
        {
            let places: Vec<Rect> = tabs.iter().map(|(_, place)| *place).collect();
            if let Some(to) = tab_target(&places, from, mouse.x) {
                layout.reorder(panel, tabs[to].0);
            }
            layout.open(panel);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            ui.ctx().request_repaint();
            return;
        }
        let own_bar = bar.is_some_and(|(_, tabs)| tabs.iter().any(|(p, _)| *p == panel));
        let target = mouse.filter(|_| !own_bar).and_then(|m| layout.target(panel, m.x, m.y, now, ready));
        // Solto na fileira de outro grupo, entra entre as abas dele, onde o mouse está
        let between = bar.zip(mouse).filter(|_| matches!(target, Some((Target::Tabs(_), _))));
        let next = between.and_then(|((_, tabs), m)| tabs.iter().find(|(_, tab)| m.x < tab.center().x).copied());
        if !down || !ready.contains(&panel) {
            self.dragging = None;
            if let Some((target, _)) = target.filter(|_| ready.contains(&panel)) {
                layout.move_to(panel, target);
                if let Some((next, _)) = next {
                    layout.reorder(panel, next);
                }
            }
            ui.ctx().request_repaint();
            return;
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("panel drag")));
        if let Some((_, place)) = target {
            let place = rect(place).shrink(3.0);
            painter.rect_filled(place, 8.0, theme::accent().gamma_multiply(0.25));
            painter.rect_stroke(place, 8.0, Stroke::new(2.0, theme::accent()), StrokeKind::Inside);
            if let Some(((bar, tabs), _)) = between {
                let last = tabs.last().map_or(bar.left(), |(_, tab)| tab.right().min(bar.right()));
                let x = next.map_or(last, |(_, tab)| tab.left());
                painter.vline(x, bar.y_range(), Stroke::new(3.0, theme::accent()));
            }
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
