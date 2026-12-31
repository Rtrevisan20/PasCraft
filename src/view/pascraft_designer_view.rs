//! View: o formulário em edição.

use eframe::egui::{
    self, Color32, ColorImage, FontId, Key, Pos2, Rect, Sense, Stroke, StrokeKind, TextureHandle,
    TextureOptions, Ui, Vec2, pos2, vec2,
};

use super::pascraft_database_view::editor_name;
use super::pascraft_palette_view::on_screen;
use super::{pascraft_icons as icons, pascraft_theme as theme};
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::{Arrange, Component, Design, Placement};

const MARGIN: f32 = 24.0;
const TITLE_HEIGHT: f32 = 28.0;
const GRID: f32 = 8.0;
const RULER: f32 = 18.0;
/// A que distância um lado encosta no alinhamento de um vizinho.
const MAGNET: i32 = 5;
/// Altura da barra e de cada linha dos menus.
const MENU: f32 = 22.0;
const NEW_ITEM: &str = "Novo item";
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
    /// Onde estavam todos os que se movem juntos. Vazio: só `name`.
    group: Vec<Placement>,
    /// Soltar sem mover deixa só `name` selecionado.
    picks_one: bool,
}

#[derive(Default)]
pub struct PasCraftDesignerView {
    texture: Option<TextureHandle>,
    texture_version: u64,
    drag: Option<Drag>,
    /// Onde começou o retângulo que seleciona vários.
    band: Option<Pos2>,
    gestures: u64,
    /// Quando uma seta moveu algo pela última vez.
    last_key: f64,
    /// Canto do formulário na janela, no último quadro.
    pub origin: Option<Pos2>,
    /// Um componente arrastado da paleta, e o ponto da tela em que foi solto.
    pub dropped: Option<(String, Pos2)>,
    /// O componente que recebeu um duplo clique e tem uma janela própria.
    pub edited: Option<String>,
    /// Mostra o nome embaixo de cada ícone.
    pub icon_names: bool,
    /// Pediu a janela dos componentes que faltam.
    pub wants_missing: bool,
}

const ICON_BORDER: Color32 = Color32::from_gray(150);
pub const ICON_NAMES: &str = "Nomes embaixo dos ícones do formulário";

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

/// O alinhamento mais perto, se algum estiver ao alcance.
fn magnet(value: f32, free: bool, places: impl Iterator<Item = i32>) -> Option<i32> {
    let value = value.round() as i32;
    let near = places.filter(|place| !free && (place - value).abs() <= MAGNET);
    near.min_by_key(|place| (place - value).abs())
}

/// `others`: os vizinhos, que atraem os lados do que está sendo arrastado. Sem nenhum por
/// perto vale a grade.
fn drag_target(drag: &Drag, delta: Vec2, free: bool, others: &[[i32; 4]]) -> [i32; 4] {
    let [left, top, width, height] = drag.start;
    let edges = drag.edges;
    if edges == Edges::default() {
        let place = |start: i32, size: i32, delta: f32, axis: usize| {
            let to = start as f32 + delta;
            // Os dois lados procuram o lado igual do vizinho
            let sides = others.iter().flat_map(|o| [o[axis], o[axis] + o[axis + 2] - size]);
            magnet(to, free, sides).unwrap_or_else(|| snap(to, free))
        };
        return [place(left, width, delta.x, 0), place(top, height, delta.y, 1), width, height];
    }
    // Cada lado encaixa na grade; o oposto fica parado
    let side = |start: i32, size: i32, first: bool, last: bool, delta: f32, axis: usize| {
        let (mut from, mut to) = (start, start + size);
        if first {
            let place = from as f32 + delta;
            let near = magnet(place, free, others.iter().map(|o| o[axis]));
            from = near.unwrap_or_else(|| snap(place, free)).min(to - 1);
        }
        if last {
            let place = to as f32 + delta;
            let near = magnet(place, free, others.iter().map(|o| o[axis] + o[axis + 2]));
            to = near.unwrap_or_else(|| snap(place, free)).max(from + 1);
        }
        (from, to - from)
    };
    let (left, width) = side(left, width, edges.left, edges.right, delta.x, 0);
    let (top, height) = side(top, height, edges.top, edges.bottom, delta.y, 1);
    [left, top, width, height]
}

/// Os que estão no mesmo lugar que `item` e não se movem com ele.
fn neighbours<'a>(design: &'a Design, item: &'a Component) -> impl Iterator<Item = &'a Component> {
    let still = |c: &&Component| c.name != item.name && !design.selection.contains(&c.name);
    let siblings = design.components.iter().filter(|c| c.parent == item.parent);
    siblings.filter(|c| c.shown && !c.icon && !item.icon).filter(still)
}

/// As linhas que mostram com quem `item` está alinhado, na imagem do formulário. Cada uma vai
/// de um componente ao outro.
fn guides(item: [i32; 4], others: &[[i32; 4]], edges: Edges) -> Vec<[Pos2; 2]> {
    let all = edges == Edges::default();
    let mut lines = Vec::new();
    for other in others {
        for (axis, first, last) in [(0, edges.left, edges.right), (1, edges.top, edges.bottom)] {
            let across = 1 - axis;
            let from = item[across].min(other[across]) as f32;
            let to = (item[across] + item[across + 2]).max(other[across] + other[across + 2]) as f32;
            let ends = |r: &[i32; 4]| [r[axis], r[axis] + r[axis + 2]];
            for (mine, its, on) in [
                (ends(&item)[0], ends(other)[0], all || first),
                (ends(&item)[1], ends(other)[1], all || last),
            ] {
                if on && mine == its {
                    let at = mine as f32;
                    lines.push(if axis == 0 {
                        [pos2(at, from), pos2(at, to)]
                    } else {
                        [pos2(from, at), pos2(to, at)]
                    });
                }
            }
        }
    }
    lines
}

/// O formulário com a grade de pontos nas áreas livres.
fn to_image(design: &Design, bgra: &[u8]) -> ColorImage {
    let (width, height) = (design.width, design.height);
    let mut rgb: Vec<u8> = bgra.as_chunks::<4>().0.iter().flat_map(|p| [p[2], p[1], p[0]]).collect();
    let placed: Vec<_> =
        design.components.iter().filter(|c| c.shown && !c.parent.is_empty()).collect();
    let step = GRID as usize;
    for y in (step..height).step_by(step) {
        for x in (step..width).step_by(step) {
            let inside = |c: &&Component| {
                let (dx, dy) = (x as i32 - c.x, y as i32 - c.y);
                dx >= 0 && dy >= 0 && dx < c.width && dy < c.height
            };
            if !placed.iter().any(inside) {
                let at = (y * width + x) * 3;
                let pixel = &mut rgb[at..at + 3];
                let ink = if pixel[1] > 127 { 0 } else { 255 };
                for channel in pixel {
                    *channel = ((u32::from(*channel) * 7 + ink * 3) / 10) as u8;
                }
            }
        }
    }
    ColorImage::from_rgb([width, height], &rgb)
}

fn rect_of(c: &Component) -> [i32; 4] {
    [c.left, c.top, c.width, c.height]
}

/// Onde estão os selecionados.
fn places(design: &Design) -> Vec<Placement> {
    design.movable().into_iter().map(|c| (c.name.clone(), rect_of(c))).collect()
}

fn moved(items: &[Placement], dx: i32, dy: i32) -> Vec<Placement> {
    let shift = |(name, [x, y, w, h]): &Placement| (name.clone(), [x + dx, y + dy, *w, *h]);
    items.iter().map(shift).collect()
}

/// Os mesmos lados de todos andam o que andou o do que foi puxado, de `start` para `target`.
fn resized(items: &[Placement], edges: Edges, start: [i32; 4], target: [i32; 4]) -> Vec<Placement> {
    let side = |from: i32, size: i32, first: bool, last: bool, axis: usize| {
        let (mut from, mut to) = (from, from + size);
        if first {
            from = (from + target[axis] - start[axis]).min(to - 1);
        }
        if last {
            let grown = target[axis] + target[axis + 2] - start[axis] - start[axis + 2];
            to = (to + grown).max(from + 1);
        }
        (from, to - from)
    };
    let change = |(name, [x, y, w, h]): &Placement| {
        let (x, w) = side(*x, *w, edges.left, edges.right, 0);
        let (y, h) = side(*y, *h, edges.top, edges.bottom, 1);
        (name.clone(), [x, y, w, h])
    };
    items.iter().map(change).collect()
}

/// O texto de um item como ele aparece: sem o & da tecla de acesso.
fn menu_text(item: &Component) -> String {
    let text = item.caption.replace("&&", "\u{0}").replace('&', "").replace('\u{0}', "&");
    if text.is_empty() { item.name.clone() } else { text }
}

/// A barra de menus e os menus abertos. A imagem do formulário não os tem.
///
/// O que está aberto depende só da seleção, então clicar em outro lugar fecha tudo.
fn menus(
    ui: &Ui,
    form: Rect,
    bar_height: f32,
    design: &Design,
    focus: &egui::Response,
    actions: &mut Vec<Action>,
) {
    let path = design.menu_path();
    let font = FontId::proportional(13.0);
    let width_of = |text: &str| {
        ui.painter().layout_no_wrap(text.to_owned(), font.clone(), theme::text()).size().x
    };
    // Um item, ou o lugar de criar um. Devolve se ele está aberto
    let mut row = |rect: Rect, item: Option<&Component>, parent: &str| {
        let id = egui::Id::unique(("menu item", parent, item.map(|i| &i.name)));
        // Só com o clique, o arrasto iria para o formulário, que está embaixo
        let response = ui.interact(rect, id, Sense::click_and_drag());
        let open = item.is_some_and(|i| path.iter().any(|p| p.name == i.name));
        let painter = ui.painter();
        if open {
            painter.rect_filled(rect, 0.0, theme::accent().gamma_multiply(0.35));
        } else if response.hovered() {
            painter.rect_filled(rect, 0.0, theme::accent().gamma_multiply(0.15));
        }
        if item.is_some_and(|i| i.caption == "-") {
            let line = Stroke::new(1.0, theme::border());
            painter.hline(rect.x_range().shrink(6.0), rect.center().y, line);
        } else {
            let (text, color) = match item {
                Some(item) => (menu_text(item), theme::text()),
                None => (NEW_ITEM.to_owned(), theme::weak_text()),
            };
            let at = rect.left_center() + vec2(8.0, 0.0);
            painter.text(at, egui::Align2::LEFT_CENTER, text, font.clone(), color);
        }
        // Na barra não há lugar para o atalho
        if let Some(item) = item.filter(|i| !i.shortcut.is_empty() && parent != design.menu) {
            let at = rect.right_center() - vec2(20.0, 0.0);
            let align = egui::Align2::RIGHT_CENTER;
            painter.text(at, align, &item.shortcut, font.clone(), theme::weak_text());
        }
        if response.clicked() || response.double_clicked() {
            focus.request_focus();
        }
        match item {
            Some(item) if response.double_clicked() => actions.push(Action::LinkEvent {
                name: item.name.clone(),
                prop: String::new(),
                method: String::new(),
            }),
            Some(item) if response.clicked() => actions.push(Action::Select(item.name.clone())),
            None if response.clicked() => actions.push(Action::Add {
                class: "TMenuItem".into(),
                parent: parent.to_owned(),
                left: 0,
                top: 0,
            }),
            _ => {}
        }
        open
    };

    // Onde o próximo menu abre, e de quem são os itens
    let mut next: Option<(Pos2, &Component)> = None;
    if !design.menu.is_empty() {
        let bar = Rect::from_min_max(form.min - vec2(0.0, bar_height), form.right_top());
        ui.painter().rect_filled(bar, 0.0, theme::panel());
        ui.painter().hline(bar.x_range(), bar.bottom(), Stroke::new(1.0, theme::border()));
        let mut x = bar.left();
        for item in design.menu_items(&design.menu).into_iter().map(Some).chain([None]) {
            let width = width_of(&item.map_or(NEW_ITEM.into(), menu_text)) + 16.0;
            let rect = Rect::from_min_size(pos2(x, bar.top()), vec2(width, bar_height));
            if row(rect, item, &design.menu) {
                next = item.map(|item| (rect.left_bottom(), item));
            }
            x += width;
        }
    }
    if let Some(menu) = path.first().filter(|m| m.name != design.menu) {
        let at = form.min + vec2(menu.x as f32, (menu.y + menu.height) as f32);
        next = Some((at, menu));
    }
    let mut depth = 0;
    while let Some((at, parent)) = next.take() {
        let items = design.menu_items(&parent.name);
        depth += 1;
        // Um item sem filhos só abre na barra; nos outros, o Inspetor cria o primeiro subitem
        if items.is_empty() && depth > 1 || depth > 20 {
            break;
        }
        let width = |c: &&Component| {
            let shortcut = if c.shortcut.is_empty() { 0.0 } else { width_of(&c.shortcut) + 20.0 };
            width_of(&menu_text(c)) + shortcut
        };
        let width = items.iter().map(width).fold(width_of(NEW_ITEM), f32::max) + 40.0;
        let size = vec2(width, MENU * (items.len() + 1) as f32);
        let area = Rect::from_min_size(at, size);
        ui.painter().rect_filled(area, 2.0, theme::panel());
        ui.painter().rect_stroke(
            area,
            2.0,
            Stroke::new(1.0, theme::border()),
            StrokeKind::Outside,
        );
        for (index, item) in items.into_iter().map(Some).chain([None]).enumerate() {
            let top = at + vec2(0.0, index as f32 * MENU);
            let rect = Rect::from_min_size(top, vec2(width, MENU));
            let has_more = item.is_some_and(|i| !design.menu_items(&i.name).is_empty());
            if row(rect, item, &parent.name) {
                next = item.map(|item| (rect.right_top(), item));
            }
            if has_more {
                let at = rect.right_center() - vec2(6.0, 0.0);
                let align = egui::Align2::RIGHT_CENTER;
                ui.painter().text(at, align, ">", font.clone(), theme::weak_text());
            }
        }
    }
}

/// As réguas, em pixels do formulário. O trecho que ele ocupa fica mais claro.
fn rulers(ui: &Ui, whole: Rect, origin: Pos2, size: Vec2) {
    let painter = ui.painter().with_clip_rect(whole.intersect(ui.clip_rect()));
    let top = Rect::from_min_max(whole.min, pos2(whole.right(), whole.top() + RULER));
    let left = Rect::from_min_max(whole.min, pos2(whole.left() + RULER, whole.bottom()));
    let font = FontId::proportional(9.0);
    let line = Stroke::new(1.0, theme::border());
    for (strip, across) in [(left, false), (top, true)] {
        painter.rect_filled(strip, 0.0, theme::panel());
        let form = Rect::from_min_size(origin, size);
        let used = if across {
            Rect::from_x_y_ranges(form.x_range(), strip.y_range())
        } else {
            Rect::from_x_y_ranges(strip.x_range(), form.y_range())
        };
        let clip = painter.with_clip_rect(strip.intersect(painter.clip_rect()));
        clip.rect_filled(used, 0.0, theme::raised());
        let (zero, from, to) = if across {
            (origin.x, strip.left() + RULER, strip.right())
        } else {
            (origin.y, strip.top() + RULER, strip.bottom())
        };
        let first = ((from - zero) / 10.0).ceil() as i32;
        let last = ((to - zero) / 10.0).floor() as i32;
        for mark in first..=last {
            let at = zero + mark as f32 * 10.0;
            let length = if mark % 10 == 0 { RULER } else if mark % 5 == 0 { 7.0 } else { 4.0 };
            let ends = if across {
                [pos2(at, strip.bottom() - length), pos2(at, strip.bottom())]
            } else {
                [pos2(strip.right() - length, at), pos2(strip.right(), at)]
            };
            clip.line_segment(ends, line);
            if mark % 10 == 0 && mark >= 0 {
                let text = (mark * 10).to_string();
                let galley = clip.layout_no_wrap(text, font.clone(), theme::weak_text());
                if across {
                    clip.galley(pos2(at + 3.0, strip.top() + 1.0), galley, theme::weak_text());
                } else {
                    // Deitado, como nas réguas de papel: na faixa estreita não cabem três algarismos
                    let shape = egui::epaint::TextShape::new(
                        pos2(strip.left() + 1.0, at - 3.0),
                        galley,
                        theme::weak_text(),
                    );
                    clip.add(shape.with_angle(-std::f32::consts::FRAC_PI_2));
                }
            }
        }
    }
    painter.rect_filled(Rect::from_min_size(whole.min, Vec2::splat(RULER)), 0.0, theme::panel());
    painter.line_segment([top.left_bottom(), top.right_bottom()], line);
    painter.line_segment([left.right_top(), left.right_bottom()], line);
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
            if !error.contains("não está instalado") {
                ui.centered_and_justified(|ui| ui.colored_label(theme::warning(), text));
                return;
            }
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() / 2.0 - 40.0).max(0.0));
                ui.colored_label(theme::warning(), text);
                ui.add_space(8.0);
                self.wants_missing = ui.button("Instalar ou remover...").clicked();
            });
            return;
        }
        if controller.image.is_empty() {
            self.origin = None;
            ui.centered_and_justified(|ui| ui.label("Preparando o designer..."));
            return;
        }
        if self.texture.is_none() || self.texture_version != controller.image_version {
            let image = to_image(design, &controller.image);
            match &mut self.texture {
                Some(texture) => texture.set(image, TextureOptions::LINEAR),
                None => {
                    let texture = ui.ctx().load_texture("form", image, TextureOptions::LINEAR);
                    self.texture = Some(texture);
                }
            }
            self.texture_version = controller.image_version;
        }

        let whole = ui.available_rect_before_wrap();
        let inner = Rect::from_min_max(whole.min + Vec2::splat(RULER), whole.max);
        let mut content = ui.new_child(egui::UiBuilder::new().max_rect(inner));
        theme::scroll_over(&mut content);
        egui::ScrollArea::both().auto_shrink(false).show(&mut content, |ui| {
            let size = vec2(design.width as f32, design.height as f32);
            let menu = if design.menu.is_empty() { 0.0 } else { MENU };
            let above = TITLE_HEIGHT + menu;
            let total = size + vec2(MARGIN * 2.0, MARGIN * 2.0 + above);
            let (area, _) = ui.allocate_exact_size(total.max(ui.available_size()), Sense::hover());
            let form = Rect::from_min_size(
                area.min + vec2(MARGIN, MARGIN + above),
                size,
            );
            self.origin = Some(form.min);
            self.paint_form(ui, form, menu, &design.caption);
            let response = self.interact(ui, form, controller, tool, actions);
            menus(ui, form, menu, design, &response, actions);
        });
        if let Some(origin) = self.origin {
            rulers(ui, whole, origin, vec2(design.width as f32, design.height as f32));
            // Onde o mouse está, nas duas réguas
            if let Some(pos) = ui.input(|i| i.pointer.latest_pos())
                && ui.rect_contains_pointer(inner)
            {
                let mark = Stroke::new(1.5, theme::accent());
                ui.painter().vline(pos.x, whole.top()..=inner.top(), mark);
                ui.painter().hline(whole.left()..=inner.left(), pos.y, mark);
            }
        }
        ui.advance_cursor_after_rect(whole);
    }

    fn paint_form(&self, ui: &Ui, form: Rect, menu: f32, caption: &str) {
        let painter = ui.painter();
        let title = Rect::from_min_max(
            form.min - vec2(0.0, TITLE_HEIGHT + menu),
            form.right_top() - vec2(0.0, menu),
        );
        let shadow = egui::Shadow {
            offset: [0, 6],
            blur: 22,
            spread: 0,
            color: Color32::from_black_alpha(if theme::is_dark() { 120 } else { 50 }),
        };
        painter.add(shadow.as_shape(title.union(form), 7.0));
        let round = egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 };
        painter.rect_filled(title, round, theme::field());
        // Minimizar, maximizar e fechar: só o desenho
        let stroke = Stroke::new(1.0, theme::weak_text());
        let at = |i: f32| pos2(title.right() - 18.0 - i * 26.0, title.center().y);
        if title.width() > 160.0 {
            painter.line_segment([at(2.0) - vec2(4.0, 0.0), at(2.0) + vec2(4.0, 0.0)], stroke);
            let square = Rect::from_center_size(at(1.0), Vec2::splat(8.0));
            painter.rect_stroke(square, 1.0, stroke, StrokeKind::Inside);
            let cross = Rect::from_center_size(at(0.0), Vec2::splat(8.0));
            painter.line_segment([cross.left_top(), cross.right_bottom()], stroke);
            painter.line_segment([cross.right_top(), cross.left_bottom()], stroke);
        }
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
            round,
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
    ) -> egui::Response {
        let design = &controller.design;
        // Um pouco maior, para alcançar as alças da borda
        let area = form.expand(HANDLE);
        let response = ui.interact(area, ui.scope_id().with("form"), Sense::click_and_drag());
        let selected = design.find(&design.selected);
        let several = design.selection.len() > 1;
        let frame = |c: &Component| {
            Rect::from_min_size(
                form.min + vec2(c.x as f32, c.y as f32),
                vec2(c.width as f32, c.height as f32),
            )
        };
        // Um ícone não muda de tamanho, e o que está escondido não tem onde mostrar alças
        let chosen = design.selection.iter().filter_map(|name| design.find(name));
        let resizable: Vec<_> = chosen.filter(|c| !c.icon && c.shown).collect();
        let mut grips: Vec<(Pos2, Edges, Option<&Component>)> = Vec::new();
        if selected.is_none() {
            grips.extend(handles(form, true).into_iter().map(|(at, edges)| (at, edges, None)));
        }
        for c in &resizable {
            grips.extend(handles(frame(c), false).into_iter().map(|(at, edges)| (at, edges, Some(*c))));
        }
        let grip_at = |pos: Pos2| {
            let near = |at: Pos2| Rect::from_center_size(at, Vec2::splat(HANDLE * 2.0)).contains(pos);
            grips.iter().find(|(at, ..)| near(*at)).map(|(_, edges, item)| (*edges, *item))
        };
        let local = |pos: Pos2| (pos - form.min) as Vec2;
        let free = ui.input(|i| i.modifiers.alt);

        // Antes de tratar o mouse: ícones e seleção ficam à vista em qualquer situação
        let painter = ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        for c in design.components.iter().filter(|c| c.icon) {
            let place = Rect::from_min_size(
                form.min + vec2(c.x as f32, c.y as f32),
                vec2(c.width as f32, c.height as f32),
            );
            // Sempre branco, como no Delphi: o formulário pode ter qualquer cor
            painter.rect_filled(place, 3.0, Color32::WHITE);
            painter.rect_stroke(place, 3.0, Stroke::new(1.0, ICON_BORDER), StrokeKind::Inside);
            icons::component_on_white(&painter, place.shrink(5.0), &c.class);
            if self.icon_names {
                let font = egui::FontId::proportional(11.0);
                let name = painter.layout_no_wrap(c.name.clone(), font, Color32::from_gray(30));
                let top = place.center_bottom() + vec2(0.0, 3.0);
                let label = Rect::from_min_size(
                    pos2((top.x - name.size().x / 2.0 - 3.0).round(), top.y),
                    name.size() + vec2(6.0, 2.0),
                );
                painter.rect_filled(label, 0.0, Color32::WHITE);
                painter.rect_stroke(label, 0.0, Stroke::new(1.0, ICON_BORDER), StrokeKind::Inside);
                painter.galley(label.min + vec2(3.0, 1.0), name, Color32::from_gray(30));
            }
        }
        for c in design.selection.iter().filter_map(|name| design.find(name)).filter(|c| c.shown) {
            let frame = Rect::from_min_size(
                form.min + vec2(c.x as f32, c.y as f32),
                vec2(c.width as f32, c.height as f32),
            );
            // O primeiro é a referência para alinhar
            let first = c.name == design.selected;
            let stroke = Stroke::new(if first { 1.5 } else { 1.0 }, theme::accent());
            painter.rect_stroke(frame, 0.0, stroke, StrokeKind::Outside);
        }

        if let Some((class, pos)) = self.dropped.take() {
            let pos = pos - (on_screen(ui, Pos2::ZERO) - Pos2::ZERO);
            if area.intersect(ui.clip_rect()).contains(pos) {
                let point = local(pos);
                let (parent, left, top) = design.drop_target(point.x as i32, point.y as i32);
                let (left, top) = (snap(left as f32, free), snap(top as f32, free));
                actions.push(Action::Add { class, parent, left, top });
                response.request_focus();
            }
            return response;
        }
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
            return response;
        }

        if response.double_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            let point = local(pos);
            let hit = design.component_at(point.x as i32, point.y as i32);
            (self.drag, self.band) = (None, None);
            if let Some(component) = hit.filter(|c| editor_name(&c.class).is_some()) {
                actions.push(Action::Select(component.name.clone()));
                self.edited = Some(component.name.clone());
                return response;
            }
            actions.push(Action::LinkEvent {
                name: hit.map_or(String::new(), |c| c.name.clone()),
                prop: String::new(),
                method: String::new(),
            });
            return response;
        }
        self.context_menu(&response, form, controller, actions);

        let press = ui.input(|i| i.pointer.press_origin());
        if response.is_pointer_button_down_on()
            && ui.input(|i| i.pointer.primary_pressed())
            && let Some(pos) = press
        {
            response.request_focus();
            self.gestures += 1;
            let mut begin = |name: &str, edges: Edges, start: [i32; 4], group: Vec<Placement>| {
                self.drag = Some(Drag {
                    name: name.to_owned(),
                    edges,
                    gesture: self.gestures,
                    start,
                    sent: start,
                    picks_one: !group.is_empty() && edges == Edges::default(),
                    group,
                });
            };
            let form_size = [0, 0, design.width as i32, design.height as i32];
            if let Some((edges, item)) = grip_at(pos) {
                let all = || resizable.iter().map(|c| (c.name.clone(), rect_of(c))).collect();
                let group = if several { all() } else { Vec::new() };
                begin(item.map_or("", |c| &c.name), edges, item.map_or(form_size, rect_of), group);
            } else {
                let point = local(pos);
                let hit = design.component_at(point.x as i32, point.y as i32);
                let name = hit.map_or("", |c| &c.name);
                let toggle = ui.input(|i| i.modifiers.command || i.modifiers.shift);
                let together = several && design.is_selected(name);
                match hit {
                    Some(c) if toggle => actions.push(Action::Select(design.toggled(&c.name))),
                    Some(c) => {
                        let group = if together { places(design) } else { Vec::new() };
                        begin(&c.name, Edges::default(), rect_of(c), group);
                    }
                    None => self.band = Some(pos),
                }
                if !toggle && !together && (name != design.selected || several) {
                    actions.push(Action::Select(name.to_owned()));
                }
                let alone = !toggle && !together;
                if let Some(c) = hit.filter(|c| alone && c.class == "TPageControl") {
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
                let item = design.find(&drag.name);
                let others: Vec<_> =
                    item.into_iter().flat_map(|c| neighbours(design, c)).map(rect_of).collect();
                let target = drag_target(drag, now - start, free, &others);
                // Um passo por vez: o próximo parte de onde o mouse estiver
                if target != drag.sent && (released || !controller.busy()) {
                    drag.sent = target;
                    drag.picks_one = false;
                    if !drag.group.is_empty() {
                        let (dx, dy) = (target[0] - drag.start[0], target[1] - drag.start[1]);
                        actions.push(Action::Place {
                            items: match drag.edges == Edges::default() {
                                true => moved(&drag.group, dx, dy),
                                false => resized(&drag.group, drag.edges, drag.start, target),
                            },
                            selected: design.selected_names(),
                            gesture: drag.gesture,
                        });
                        return response;
                    }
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
                if drag.picks_one {
                    actions.push(Action::Select(drag.name.clone()));
                }
                self.drag = None;
            }
        } else if let Some((edges, _)) = response.hover_pos().and_then(grip_at) {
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
        self.select_with_band(ui, form, design, actions);

        // Com quem ele está alinhado: ao arrastar, logo depois de uma seta, ou segurando Ctrl
        let (since, ctrl) = ui.input(|i| (i.time - self.last_key, i.modifiers.ctrl));
        let nudged = self.last_key > 0.0 && since < 1.0;
        if nudged {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(200));
        }
        let moving = self.drag.as_ref().filter(|drag| !drag.picks_one || drag.sent != drag.start);
        if let Some(c) = selected.filter(|c| c.shown && (moving.is_some() || nudged || ctrl)) {
            let place = |c: &Component| [c.x, c.y, c.width, c.height];
            let others: Vec<_> = neighbours(design, c).map(place).collect();
            let edges = moving.map_or(Edges::default(), |drag| drag.edges);
            for line in guides(place(c), &others, edges) {
                let line = line.map(|p| form.min + p.to_vec2());
                painter.line_segment(line, Stroke::new(1.0, theme::accent()));
            }
        }
        for (at, ..) in grips {
            painter.rect_filled(Rect::from_center_size(at, Vec2::splat(6.0)), 0.0, theme::accent());
        }
        response
    }

    fn select_with_band(
        &mut self,
        ui: &Ui,
        form: Rect,
        design: &Design,
        actions: &mut Vec<Action>,
    ) {
        let Some(start) = self.band else { return };
        let (now, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let band = Rect::from_two_pos(start, now.unwrap_or(start));
        let real = band.width().max(band.height()) > 4.0;
        if down {
            if real {
                let painter = ui.painter().with_clip_rect(form.intersect(ui.clip_rect()));
                painter.rect_filled(band, 0.0, theme::accent().gamma_multiply(0.15));
                let stroke = Stroke::new(1.0, theme::accent());
                painter.rect_stroke(band, 0.0, stroke, StrokeKind::Inside);
            }
            return;
        }
        self.band = None;
        if real {
            let (from, to) = (band.min - form.min, band.max - form.min);
            let names = design.inside(from.x as i32, from.y as i32, to.x as i32, to.y as i32);
            actions.push(Action::Select(names.join(",")));
        }
    }

    fn context_menu(
        &mut self,
        response: &egui::Response,
        form: Rect,
        controller: &PasCraftDesigner,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        if response.secondary_clicked()
            && let Some(pos) = response.interact_pointer_pos()
        {
            response.request_focus();
            let point = pos - form.min;
            let hit = design.component_at(point.x as i32, point.y as i32);
            let name = hit.map_or("", |c| &c.name);
            if !design.is_selected(name) {
                actions.push(Action::Select(name.to_owned()));
            }
        }
        response.context_menu(|ui| {
            let some = !design.selection.is_empty();
            let item = |ui: &mut Ui, on: bool, text: &str| {
                ui.add_enabled(on, egui::Button::new(text)).clicked()
            };
            if item(ui, some, "Recortar") {
                self.copy(ui, controller, true, actions);
            }
            if item(ui, some, "Copiar") {
                self.copy(ui, controller, false, actions);
            }
            if item(ui, true, "Colar") {
                // O texto chega como se fosse um Ctrl+V
                response.request_focus();
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            if item(ui, some, "Apagar") {
                actions.push(Action::Delete(design.selected_names()));
            }
            ui.separator();
            let one = design.selection.len() == 1;
            for (text, step) in [("Trazer para a frente", "last"), ("Enviar para trás", "first")] {
                if item(ui, one, text) {
                    actions.push(Action::Reorder { name: design.selected.clone(), step });
                }
            }
            let several = design.movable().len() > 1;
            ui.add_enabled_ui(several, |ui| {
                ui.menu_button("Alinhar", |ui| {
                    for (text, how) in [
                        ("Pela esquerda", Arrange::Left),
                        ("Pelo centro", Arrange::Center),
                        ("Pela direita", Arrange::Right),
                        ("Pelo topo", Arrange::Top),
                        ("Pelo meio", Arrange::Middle),
                        ("Pela base", Arrange::Bottom),
                        ("Mesma largura", Arrange::SameWidth),
                        ("Mesma altura", Arrange::SameHeight),
                        ("Espaços iguais na horizontal", Arrange::SpaceAcross),
                        ("Espaços iguais na vertical", Arrange::SpaceDown),
                    ] {
                        if ui.button(text).clicked() {
                            self.gestures += 1;
                            actions.push(Action::Place {
                                items: design.arrange(how),
                                selected: design.selected_names(),
                                gesture: self.gestures,
                            });
                            ui.close();
                        }
                    }
                });
            });
            ui.separator();
            ui.checkbox(&mut self.icon_names, ICON_NAMES);
        });
    }

    fn copy(
        &self,
        ui: &Ui,
        controller: &PasCraftDesigner,
        cut: bool,
        actions: &mut Vec<Action>,
    ) {
        if let Some(text) = controller.copy() {
            ui.ctx().copy_text(text);
            if cut {
                actions.push(Action::Delete(controller.design.selected_names()));
            }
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
        let events = ui.input(|i| i.events.clone());
        for event in events {
            match event {
                egui::Event::Copy => self.copy(ui, controller, false, actions),
                egui::Event::Cut => self.copy(ui, controller, true, actions),
                egui::Event::Paste(text) => actions.push(Action::Paste(text)),
                _ => {}
            }
        }
        if ctrl(Key::A) {
            let all = design.inside(i32::MIN, i32::MIN, i32::MAX, i32::MAX);
            actions.push(Action::Select(all.join(",")));
            return;
        }
        let Some(selected) = design.find(&design.selected) else { return };
        if ui.input(|i| i.key_pressed(Key::Escape)) {
            // Um de cada vez, até o formulário
            let parent = design.find(&selected.parent).map_or("", |p| &p.name);
            actions.push(Action::Select(parent.to_owned()));
            return;
        }
        if ui.input(|i| i.key_pressed(Key::Delete)) {
            actions.push(Action::Delete(design.selected_names()));
            return;
        }
        let (dx, dy) = ui.input(|i| {
            let count = |key| i.num_presses(key) as i32;
            (
                count(Key::ArrowRight) - count(Key::ArrowLeft),
                count(Key::ArrowDown) - count(Key::ArrowUp),
            )
        });
        if (dx, dy) != (0, 0) && !design.movable().is_empty() {
            // Setas seguidas são um passo só de desfazer
            let now = ui.input(|i| i.time);
            if now - self.last_key > 1.0 {
                self.gestures += 1;
            }
            self.last_key = now;
            // Com Shift, muda o tamanho, como no Lazarus
            if design.selection.len() > 1 {
                let mut items = places(design);
                if shift {
                    for (_, [_, _, width, height]) in &mut items {
                        (*width, *height) = ((*width + dx).max(1), (*height + dy).max(1));
                    }
                } else {
                    items = moved(&items, dx, dy);
                }
                actions.push(Action::Place {
                    items,
                    selected: design.selected_names(),
                    gesture: self.gestures,
                });
                return;
            }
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
    fn sides_stick_to_the_neighbours() {
        let drag = |edges| Drag {
            name: String::new(),
            edges,
            gesture: 0,
            start: [40, 40, 75, 25],
            sent: [0; 4],
            group: Vec::new(),
            picks_one: false,
        };
        let other = [[101, 200, 90, 30]];
        let go = |edges, delta, free| drag_target(&drag(edges), delta, free, &other);
        // À esquerda, à direita (101 + 90 - 75) e longe dos dois
        assert_eq!(go(Edges::default(), vec2(57.0, 0.0), false), [101, 40, 75, 25]);
        assert_eq!(go(Edges::default(), vec2(78.0, 0.0), false), [116, 40, 75, 25]);
        assert_eq!(go(Edges::default(), vec2(8.0, 162.0), false), [48, 200, 75, 25]);
        assert_eq!(go(Edges::default(), vec2(57.0, 0.0), true), [97, 40, 75, 25]);
        let right = Edges { right: true, ..Default::default() };
        assert_eq!(go(right, vec2(74.0, 0.0), false), [40, 40, 151, 25]);

        assert_eq!(guides([101, 40, 75, 25], &other, Edges::default()), [[
            pos2(101.0, 40.0),
            pos2(101.0, 230.0)
        ]]);
        assert!(guides([101, 40, 75, 25], &other, right).is_empty());
        assert!(guides([99, 40, 75, 25], &other, Edges::default()).is_empty());
    }

    #[test]
    fn resizing_keeps_the_other_side() {
        let drag = |edges| Drag {
            name: String::new(),
            edges,
            gesture: 0,
            start: [10, 10, 75, 25],
            sent: [0; 4],
            group: Vec::new(),
            picks_one: false,
        };
        let right = Edges { right: true, ..Default::default() };
        assert_eq!(drag_target(&drag(right), vec2(20.0, 50.0), false, &[]), [10, 10, 94, 25]);
        let corner = Edges { left: true, top: true, ..Default::default() };
        assert_eq!(drag_target(&drag(corner), vec2(-5.0, 4.0), true, &[]), [5, 14, 80, 21]);
        // Passar do outro lado não inverte o componente
        assert_eq!(drag_target(&drag(corner), vec2(500.0, 500.0), true, &[]), [84, 34, 1, 1]);
        assert_eq!(drag_target(&drag(right), vec2(-500.0, 0.0), true, &[]), [10, 10, 1, 25]);
    }
}
