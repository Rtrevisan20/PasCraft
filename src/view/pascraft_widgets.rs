//! View: as peças visuais que se repetem nas telas.

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Frame, Margin, Rect, Response, RichText, Role, Sense,
    Stroke, StrokeKind, Ui, WidgetInfo, pos2, vec2,
};

use super::pascraft_theme as theme;

/// Um painel com borda, solto sobre o fundo da janela.
pub fn card() -> Frame {
    Frame::new()
        .fill(theme::panel())
        .stroke(Stroke::new(1.0, theme::border()))
        .corner_radius(8)
        .outer_margin(Margin::same(3))
        .inner_margin(Margin::symmetric(8, 6))
}

/// As barras de cima e de baixo, direto no fundo da janela.
pub fn bar() -> Frame {
    Frame::new().fill(theme::chrome()).inner_margin(Margin::symmetric(8, 5))
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(theme::BOLD.into()))
}

/// O título de um painel.
pub fn section(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).font(bold(12.0)).color(theme::weak_text()));
}

/// Um botão sem moldura com um ícone nosso antes do texto.
pub fn icon_button(
    ui: &mut Ui,
    selected: bool,
    text: &str,
    draw: impl FnOnce(&egui::Painter, Rect),
) -> Response {
    icon_button_with(ui, selected, text, egui::Sense::click(), draw)
}

/// O mesmo, para um que também se arrasta.
pub fn icon_button_with(
    ui: &mut Ui,
    selected: bool,
    text: &str,
    sense: egui::Sense,
    draw: impl FnOnce(&egui::Painter, Rect),
) -> Response {
    let icon = egui::IdSalt::new("icon");
    let atom = egui::Atom::custom(icon, egui::Vec2::splat(16.0));
    let button = egui::Button::selectable(selected, (atom, text)).sense(sense).atom_ui(ui);
    if let Some(rect) = button.rect(icon) {
        draw(ui.painter(), rect);
    }
    button.response
}

/// O botão da ação principal: só um por tela.
pub fn primary_button(ui: &mut Ui, text: &str, play: bool) -> Response {
    let ink = theme::on_primary();
    let icon = egui::IdSalt::new("icon");
    let text = RichText::new(text).font(bold(13.0)).color(ink);
    let button = |atoms: egui::Atoms<'static>, ui: &mut Ui| {
        egui::Button::new(atoms).fill(theme::primary()).stroke(Stroke::NONE).atom_ui(ui)
    };
    if !play {
        return button(egui::IntoAtoms::into_atoms(text), ui).response;
    }
    let atom = egui::Atom::custom(icon, egui::Vec2::splat(12.0));
    let button = button(egui::IntoAtoms::into_atoms((atom, text)), ui);
    if let Some(rect) = button.rect(icon) {
        let rect = rect.shrink(1.0);
        let points = vec![rect.left_top(), rect.right_center(), rect.left_bottom()];
        ui.painter().add(egui::Shape::convex_polygon(points, ink, Stroke::NONE));
    }
    button.response
}

/// Uma aba com sublinhado. Com `close`, traz o botão de fechar; o segundo valor é o clique nele.
pub fn tab(ui: &mut Ui, active: bool, title: &str, close: bool) -> (Response, bool) {
    let font = egui::TextStyle::Button.resolve(ui.style());
    let color = if active { theme::text() } else { theme::weak_text() };
    let galley = ui.painter().layout_no_wrap(title.to_owned(), font, color);
    let extra = if close { 40.0 } else { 20.0 };
    // As que fecham também mudam de lugar
    let sense = if close { Sense::click_and_drag() } else { Sense::click() };
    let (rect, response) = ui.allocate_exact_size(vec2(galley.size().x + extra, 28.0), sense);
    response.widget_info(|| {
        WidgetInfo::selected(Role::Tab, ui.is_enabled(), active, title)
    });
    let cross = Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), vec2(16.0, 16.0));
    let closing = close.then(|| {
        let id = response.id.with("close");
        ui.interact(cross, id, Sense::click()).on_hover_text("Fechar")
    });
    let over = response.hovered() || closing.as_ref().is_some_and(Response::hovered);
    let painter = ui.painter();
    if close && active {
        painter.rect_filled(rect, 5.0, theme::background());
    } else if over {
        painter.rect_filled(rect, 5.0, theme::raised());
    }
    painter.galley(pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, color);
    if active {
        let line = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 2.0), rect.max);
        painter.rect_filled(line, 1.0, theme::accent());
    }
    if let Some(closing) = &closing {
        if closing.hovered() {
            painter.rect_filled(cross, 3.0, theme::border());
        }
        if active || over {
            let color = if closing.hovered() { theme::text() } else { theme::weak_text() };
            let x = cross.shrink(4.5);
            painter.line_segment([x.left_top(), x.right_bottom()], Stroke::new(1.2, color));
            painter.line_segment([x.right_top(), x.left_bottom()], Stroke::new(1.2, color));
        }
    }
    (response, closing.is_some_and(|c| c.clicked()))
}

/// O × que limpa um campo, no canto direito dele.
pub fn clear_button(ui: &mut Ui, field: Rect) -> bool {
    let area = Rect::from_center_size(field.right_center() - vec2(12.0, 0.0), vec2(18.0, 18.0));
    let id = ui.scope_id().with("clear");
    let button = ui.interact(area, id, Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
    button.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), "Limpar"));
    // Por cima do que foi escrito, se chegar até aqui
    ui.painter().rect_filled(area, 3.0, if button.hovered() { theme::border() } else { theme::field() });
    let color = if button.hovered() { theme::text() } else { theme::weak_text() };
    let x = area.shrink(5.5);
    ui.painter().line_segment([x.left_top(), x.right_bottom()], Stroke::new(1.2, color));
    ui.painter().line_segment([x.right_top(), x.left_bottom()], Stroke::new(1.2, color));
    button.on_hover_text("Limpar").clicked()
}

/// Uma linha de lista que ocupa toda a largura, com ícone.
pub fn list_row(
    ui: &mut Ui,
    selected: bool,
    text: &str,
    draw: impl FnOnce(&egui::Painter, Rect),
) -> Response {
    let size = vec2(ui.available_width(), 24.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    response.widget_info(|| {
        WidgetInfo::selected(Role::ListBoxOption, ui.is_enabled(), selected, text)
    });
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    if selected {
        painter.rect_filled(rect, 5.0, theme::selected());
        let stroke = Stroke::new(1.0, theme::accent().gamma_multiply(0.6));
        painter.rect_stroke(rect, 5.0, stroke, StrokeKind::Inside);
    } else if response.hovered() {
        painter.rect_filled(rect, 5.0, theme::raised());
    }
    let icon = Rect::from_center_size(rect.left_center() + vec2(16.0, 0.0), vec2(16.0, 16.0));
    draw(&painter, icon);
    let font = egui::TextStyle::Button.resolve(ui.style());
    let at = rect.left_center() + vec2(30.0, 0.0);
    painter.text(at, Align2::LEFT_CENTER, text, font, theme::text());
    response
}

/// O ícone de um arquivo de código: uma folha com linhas.
pub fn file_icon(painter: &egui::Painter, rect: Rect, color: Color32) {
    let page = rect.shrink2(vec2(3.0, 1.5));
    painter.rect_stroke(page, 1.5, Stroke::new(1.2, color), StrokeKind::Inside);
    for (y, width) in [(4.0, 5.0), (6.5, 3.5), (9.0, 5.0)] {
        let from = page.min + vec2(2.5, y);
        painter.line_segment([from, from + vec2(width, 0.0)], Stroke::new(1.0, color));
    }
}
