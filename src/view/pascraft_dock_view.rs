//! View: os painéis em volta do editor, que a pessoa arrasta, junta em abas e fecha.

use std::time::{Duration, Instant};

use eframe::egui::{
    self, Align, Color32, CursorIcon, Id, Layout as Direction, Order, Pos2, Rect, Sense, Stroke, StrokeKind, Ui,
    UiBuilder, ViewportBuilder, ViewportCommand, ViewportId, pos2, vec2,
};

use super::pascraft_main_view::tab_target;
use super::pascraft_theme as theme;
use super::pascraft_widgets::{bold, card};
use super::pascraft_windows::{keep_above, on_a_monitor};
use crate::model::pascraft_layout::{Arranged, Frame, Layout, Panel, Place, Region, Split, Target};

/// O que desenhar neste pedaço da janela.
#[derive(Clone, Copy, PartialEq)]
pub enum Part {
    Center,
    Panel(Panel),
    /// Os botões do painel, à direita do título.
    Header(Panel),
    /// Uma janela solta, antes do painel dela: o teclado vai para quem está na frente.
    Window,
}

/// De que jeito um painel está na tela.
#[derive(Clone, Copy, PartialEq)]
enum Way {
    Fixed,
    /// Oculto na borda, aberto por cima do editor.
    Over,
    Floating,
}

/// Uma janela solta que está na tela.
struct Floating {
    id: u32,
    /// Como ela foi aberta. O egui a mexeria de novo se isto mudasse.
    start: Frame,
    /// Quadros desde que abriu: no começo o lugar ainda não é o pedido.
    age: u8,
    owned: bool,
    dark: Option<bool>,
    /// O último lugar, e desde quando ela está parada nele.
    last: (Frame, Instant),
    /// A moldura inteira, nas coordenadas da janela principal.
    place: Rect,
    seen: bool,
}

/// Onde uma janela está na mesa do Windows: o canto da área dela, e pixels por ponto.
#[derive(Clone, Copy)]
struct Screen {
    corner: Pos2,
    scale: f32,
}

impl Screen {
    fn of(ctx: &egui::Context) -> Self {
        let corner = ctx.input(|i| i.viewport().inner_rect).map_or(Pos2::ZERO, |r| r.min);
        Self { corner, scale: ctx.pixels_per_point() }
    }

    fn to_pixels(self, at: Pos2) -> Pos2 {
        ((self.corner + at.to_vec2()).to_vec2() * self.scale).to_pos2()
    }

    fn at_pixels(self, at: Pos2) -> Pos2 {
        (at.to_vec2() / self.scale).to_pos2() - self.corner.to_vec2()
    }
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
    floats: Vec<Floating>,
    /// A janela onde o arraste começou: é ela que recebe o mouse até o fim.
    source: ViewportId,
    /// O mouse e o botão dele, quando o arraste começou em uma janela solta.
    outside: Option<(Option<Pos2>, bool)>,
    /// O grupo solto que vai receber o painel arrastado.
    aim: Option<usize>,
}

/// O que a pessoa pediu nos botões de um painel.
#[derive(Default)]
struct Asked {
    close: Option<Panel>,
    /// O alfinete.
    pin: Option<Panel>,
    front: Option<Panel>,
    /// Sair da janela principal, ou voltar para ela.
    float: Option<Panel>,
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

/// Uma janela com a seta para fora; solta, a seta aponta para dentro.
fn float_button(ui: &mut Ui, panel: Panel, floating: bool) -> bool {
    let (place, response) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
    let (name, hint) = if floating {
        ("Encaixar", "Encaixar de volta na janela principal")
    } else {
        ("Soltar", "Soltar em uma janela própria, que pode ir para outro monitor")
    };
    let response = response.on_hover_text(hint);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {}", panel.title()))
    });
    if response.hovered() {
        ui.painter().rect_filled(place, 3.0, theme::border());
    }
    let color = if response.hovered() { theme::text() } else { theme::weak_text() };
    let stroke = Stroke::new(1.2, color);
    let at = |x: f32, y: f32| place.center() + vec2(x, y);
    let frame = [at(0.0, -4.0), at(-4.5, -4.0), at(-4.5, 4.5), at(4.0, 4.5), at(4.0, 0.0)];
    ui.painter().add(egui::Shape::line(frame.to_vec(), stroke));
    let (inner, outer) = (at(-0.5, 0.5), at(5.0, -5.0));
    ui.painter().line_segment([inner, outer], stroke);
    let (tip, side) = if floating { (inner, 3.5) } else { (outer, -3.5) };
    ui.painter().line_segment([tip, tip + vec2(side, 0.0)], stroke);
    ui.painter().line_segment([tip, tip - vec2(0.0, side)], stroke);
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

    /// Outro layout entrou no lugar: nada do que estava em curso vale para ele.
    pub fn reset(&mut self) {
        (self.over, self.leaving, self.dragging, self.aim) = (None, None, None, None);
        self.floats.clear();
    }

    /// Devolve os painéis que a pessoa mandou fechar.
    pub fn show(
        &mut self,
        ui: &mut Ui,
        layout: &mut Layout,
        ready: &[Panel],
        content: &mut dyn FnMut(&mut Ui, Part),
    ) -> Vec<Panel> {
        let area = ui.available_rect_before_wrap();
        let area = Place { left: area.left(), top: area.top(), right: area.right(), bottom: area.bottom() };
        let now = layout.arrange(area, ready);
        let mut asked = Asked::default();
        self.bars.clear();
        for (group, place) in &now.groups {
            let Some(front) = layout.front(*group, ready) else { continue };
            let shown = layout.shown(*group, ready);
            self.card(ui, *place, &shown, front, Way::Fixed, content, &mut asked);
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
        let mut closed = self.show_floats(ui, layout, ready, content, &mut asked);
        self.drag(ui, layout, ready, &now);
        if let Some(panel) = asked.float {
            if layout.is_floating(panel) {
                layout.dock(panel);
            } else {
                let group = now.groups.iter().find(|(g, _)| layout.groups[*g].panels.contains(&panel));
                let over = layout.over(panel, &now).map(|(place, _)| place);
                let place = group.map(|(_, place)| *place).or(over).map_or(Rect::ZERO, rect);
                // Um pouco para dentro, para se ver que ela saiu do lugar
                self.float(ui.ctx(), layout, panel, place.min + vec2(24.0, 24.0), Some(place.size()));
            }
            (self.over, self.leaving) = (None, None);
            ui.ctx().request_repaint();
        }
        if let Some(panel) = asked.pin {
            layout.hide(panel, !layout.is_hidden(panel));
            (self.over, self.leaving) = (None, None);
        }
        if let Some(panel) = asked.close {
            closed.push(panel);
        }
        for panel in &closed {
            layout.close(*panel);
            ui.ctx().request_repaint();
        }
        self.arranged = now;
        closed
    }

    /// Solta o painel com o canto neste ponto da janela principal.
    fn float(&mut self, ctx: &egui::Context, layout: &mut Layout, panel: Panel, at: Pos2, size: Option<egui::Vec2>) {
        let old = layout.groups.iter().find(|g| g.panels.contains(&panel)).and_then(|g| g.float);
        let size = size.or(old.map(|f| vec2(f.frame.width, f.frame.height))).unwrap_or(vec2(300.0, 360.0));
        let corner = Screen::of(ctx).to_pixels(at);
        let (width, height) = (size.x.max(Frame::SMALLEST.0), size.y.max(Frame::SMALLEST.1));
        layout.float(panel, Frame { x: corner.x, y: corner.y, width, height });
        // Ela abre de novo no lugar pedido
        let id = layout.groups.iter().find(|g| g.panels.contains(&panel)).and_then(|g| g.float).map(|f| f.id);
        self.floats.retain(|f| Some(f.id) != id);
    }

    /// As janelas soltas. Devolve os painéis das que a pessoa fechou.
    fn show_floats(
        &mut self,
        ui: &mut Ui,
        layout: &mut Layout,
        ready: &[Panel],
        content: &mut dyn FnMut(&mut Ui, Part),
        asked: &mut Asked,
    ) -> Vec<Panel> {
        let ctx = ui.ctx().clone();
        let main = Screen::of(&ctx);
        let owner = ctx.input(|i| i.viewport().title.clone());
        let mut closed = Vec::new();
        self.outside = None;
        self.floats.iter_mut().for_each(|f| f.seen = false);
        for group in 0..layout.groups.len() {
            let Some(float) = layout.groups[group].float else { continue };
            let Some(front) = layout.front(group, ready) else { continue };
            let shown = layout.shown(group, ready);
            let index = self.floats.iter().position(|f| f.id == float.id).unwrap_or_else(|| {
                let mut start = float.frame;
                // O monitor onde ela estava pode ter sido desligado
                if !on_a_monitor(start.x + 60.0, start.y + 12.0) {
                    let corner = main.to_pixels(pos2(60.0, 60.0));
                    (start.x, start.y) = (corner.x, corner.y);
                }
                self.floats.push(Floating {
                    id: float.id,
                    start,
                    age: 0,
                    owned: false,
                    dark: None,
                    last: (start, Instant::now()),
                    place: Rect::NOTHING,
                    seen: true,
                });
                self.floats.len() - 1
            });
            let start = self.floats[index].start;
            let builder = ViewportBuilder::default()
                .with_title(front.title())
                .with_position(pos2(start.x, start.y) / main.scale)
                .with_inner_size([start.width, start.height])
                .with_min_inner_size([Frame::SMALLEST.0, Frame::SMALLEST.1])
                .with_minimize_button(false)
                .with_maximize_button(false)
                .with_taskbar(false)
                // Aparecer não tira o teclado do código
                .with_active(false);
            let id = ViewportId::from_hash_of(("floating panel", float.id));
            let (frame, close) = ctx.show_viewport_immediate(id, builder, |ui, _| {
                let ctx = ui.ctx().clone();
                let screen = Screen::of(&ctx);
                let window = &mut self.floats[index];
                window.seen = true;
                window.age = window.age.saturating_add(1);
                if window.age == 1 {
                    // Em pixels, com a escala do monitor dela: a do construtor é a da principal
                    ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos2(start.x, start.y) / screen.scale));
                }
                if !window.owned {
                    window.owned = owner.as_ref().is_some_and(|owner| keep_above(front.title(), owner));
                }
                let dark = ui.visuals().dark_mode;
                if window.dark.replace(dark) != Some(dark) {
                    let theme = if dark { egui::SystemTheme::Dark } else { egui::SystemTheme::Light };
                    ctx.send_viewport_cmd(ViewportCommand::SetTheme(theme));
                }
                let (outer, inner, close) =
                    ctx.input(|i| (i.viewport().outer_rect, i.viewport().inner_rect, i.viewport().close_requested()));
                let to_main = |at: Pos2| main.at_pixels(screen.to_pixels(at));
                if let Some(outer) = outer {
                    let place = outer.translate(-screen.corner.to_vec2());
                    window.place = Rect::from_min_max(to_main(place.min), to_main(place.max));
                }
                content(ui, Part::Window);
                let whole = ui.max_rect();
                ui.painter().rect_filled(whole, 0.0, theme::chrome());
                let place = Place { left: whole.left(), top: whole.top(), right: whole.right(), bottom: whole.bottom() };
                let bars = self.bars.len();
                self.card(ui, place, &shown, front, Way::Floating, content, asked);
                for (bar, tabs) in &mut self.bars[bars..] {
                    for place in std::iter::once(bar).chain(tabs.iter_mut().map(|(_, place)| place)) {
                        *place = Rect::from_min_max(to_main(place.min), to_main(place.max));
                    }
                }
                if self.dragging.is_some() && self.source == ctx.viewport_id() {
                    let (mouse, down) = ctx.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()));
                    // Ao passar pela borda o mouse some por um instante, e o arraste continua
                    self.outside = Some((mouse.map(to_main), down));
                    ctx.set_cursor_icon(CursorIcon::Grabbing);
                }
                if self.aim == Some(group) {
                    let painter = ctx.layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("float aim")));
                    painter.rect_filled(whole.shrink(3.0), 8.0, theme::accent().gamma_multiply(0.25));
                    painter.rect_stroke(whole.shrink(3.0), 8.0, Stroke::new(2.0, theme::accent()), StrokeKind::Inside);
                }
                let frame = outer.zip(inner).filter(|(_, inner)| inner.is_positive()).map(|(outer, inner)| {
                    let corner = outer.min.to_vec2() * screen.scale;
                    Frame { x: corner.x, y: corner.y, width: inner.width(), height: inner.height() }
                });
                (frame, close)
            });
            if let Some(panel) = asked.front.take() {
                layout.groups[group].active = panel;
            }
            if close {
                closed.extend(shown);
            }
            let window = &mut self.floats[index];
            if let Some(frame) = frame.filter(|_| window.age > 3) {
                // Só parada: guardar grava em disco, e arrastar a janela muda isto a cada quadro
                if window.last.0 != frame {
                    window.last = (frame, Instant::now());
                }
                if frame != float.frame {
                    if window.last.1.elapsed() > Duration::from_millis(400) {
                        layout.set_frame(float.id, frame);
                    }
                    ctx.request_repaint_after(Duration::from_millis(450));
                }
            } else {
                ctx.request_repaint();
            }
        }
        self.floats.retain(|f| f.seen);
        closed
    }

    #[allow(clippy::too_many_arguments)]
    fn card(
        &mut self,
        ui: &mut Ui,
        place: Place,
        shown: &[Panel],
        front: Panel,
        way: Way,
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
                self.header(ui, shown, front, way, content, asked);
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
            self.card(ui, place, &[panel], panel, Way::Over, content, asked);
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
        way: Way,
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
            if way != Way::Floating && pin_button(ui, front, way == Way::Over) {
                asked.pin = Some(front);
            }
            if float_button(ui, front, way == Way::Floating) {
                asked.float = Some(front);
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
                        self.source = ui.ctx().viewport_id();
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
        let (mouse, down) = if self.source == ViewportId::ROOT {
            ui.input(|i| (i.pointer.interact_pos(), i.pointer.primary_down()))
        } else {
            self.outside.unwrap_or((None, false))
        };
        // Uma janela solta fica por cima da principal
        let on_float = mouse.and_then(|m| self.floats.iter().rev().find(|f| f.place.contains(m)));
        let on_float = on_float.map(|f| f.id);
        let floating = |id| layout.groups.iter().position(|g| g.float.is_some_and(|f| Some(f.id) == id));
        let on_float = on_float.and_then(|id| floating(Some(id)));
        // Na fileira de abas o arraste só muda a ordem; um pouco fora dela o painel se solta
        let own = |tabs: &[(Panel, Rect)]| match on_float {
            Some(group) => tabs.iter().any(|(p, _)| layout.groups[group].panels.contains(p)),
            None => true,
        };
        let bar = mouse.and_then(|m| {
            self.bars.iter().find(|(bar, tabs)| own(tabs) && bar.expand2(vec2(8.0, 7.0)).contains(m))
        });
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
        let target = match on_float {
            Some(group) if layout.groups[group].panels.contains(&panel) => None,
            Some(group) => Some((Target::Tabs(group), None)),
            None => mouse
                .filter(|_| !own_bar)
                .and_then(|m| layout.target(panel, m.x, m.y, now, ready))
                .map(|(target, place)| (target, Some(place))),
        };
        // Fora da janela principal, ele abre em uma só dele
        let whole = ui.ctx().content_rect();
        let out = mouse.filter(|m| on_float.is_none() && !whole.contains(*m));
        self.aim = on_float.filter(|_| target.is_some() && down);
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
            } else if let Some(mouse) = out.filter(|_| ready.contains(&panel)) {
                // O mouse fica no título da janela, um pouco depois do canto
                let group = now.groups.iter().find(|(g, _)| layout.groups[*g].panels.contains(&panel));
                let size = group.map(|(_, place)| rect(*place).size());
                self.float(ui.ctx(), layout, panel, mouse - vec2(60.0, 14.0), size);
            }
            ui.ctx().request_repaint();
            return;
        }
        let painter = ui.ctx().layer_painter(egui::LayerId::new(Order::Foreground, Id::unique("panel drag")));
        if let Some((_, Some(place))) = target {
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
            let name = panel.title().to_owned();
            let name = if out.is_some() { format!("Soltar {name} em outra janela") } else { name };
            let text = painter.layout_no_wrap(name, bold(12.0), color);
            let mut label = Rect::from_min_size(mouse + vec2(14.0, 12.0), text.size()).expand2(vec2(8.0, 5.0));
            if out.is_some() {
                // Fora da janela não dá para desenhar: fica na borda mais próxima
                let room = whole.shrink(4.0);
                let corner = label.min.min(room.max - label.size()).max(room.min);
                label = Rect::from_min_size(corner, label.size());
            }
            painter.rect(label, 5.0, theme::raised(), Stroke::new(1.0, theme::border()), StrokeKind::Inside);
            painter.galley(label.min + vec2(8.0, 5.0), text, color);
        }
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        ui.ctx().request_repaint();
    }
}
