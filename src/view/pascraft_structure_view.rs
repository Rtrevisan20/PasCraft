//! View: a árvore do formulário, com cada componente dentro do que o contém.

use std::collections::HashSet;

use eframe::egui::{self, Align, Align2, CursorIcon, EventFilter, Key, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

use super::pascraft_icons as icons;
use super::pascraft_inspector_view::is_ordered;
use super::pascraft_theme as theme;
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::{Component, Design};

const ROW: f32 = 22.0;
const STEP: f32 = 14.0;

#[derive(Default)]
pub struct PasCraftStructureView {
    /// Os que a pessoa fechou: o formulário e o componente.
    closed: HashSet<(String, String)>,
    /// O selecionado do último quadro. Quando muda, a árvore vai até ele.
    last: Option<(String, String)>,
    /// Os que estão sendo arrastados para dentro de outro.
    dragged: Option<Vec<String>>,
}

/// Uma linha da árvore. Sem componente, é o próprio formulário.
struct Row<'a> {
    depth: usize,
    component: Option<&'a Component>,
    parent: bool,
}

impl Row<'_> {
    fn name(&self) -> &str {
        self.component.map_or("", |c| &c.name)
    }
}

/// Em ordem alfabética, menos onde a ordem existe no programa, como nas abas e nos menus.
fn children<'a>(design: &'a Design, parent: &str) -> Vec<&'a Component> {
    let inside = |c: &&Component| {
        if parent.is_empty() { design.find(&c.parent).is_none() } else { c.parent == parent }
    };
    let mut list: Vec<_> = design.components.iter().filter(inside).collect();
    list.sort_by_cached_key(|c| {
        if is_ordered(&c.class) { (0, c.index, String::new()) } else { (1, 0, c.name.to_lowercase()) }
    });
    list
}

impl PasCraftStructureView {
    fn is_closed(&self, design: &Design, name: &str) -> bool {
        self.closed.contains(&(design.form.clone(), name.to_owned()))
    }

    fn set_closed(&mut self, design: &Design, name: &str, closed: bool) {
        let key = (design.form.clone(), name.to_owned());
        if closed { self.closed.insert(key) } else { self.closed.remove(&key) };
    }

    /// As linhas à vista, na ordem da tela.
    fn rows<'a>(&self, design: &'a Design) -> Vec<Row<'a>> {
        let mut rows = vec![Row { depth: 0, component: None, parent: !design.components.is_empty() }];
        if self.is_closed(design, "") {
            return rows;
        }
        let mut stack: Vec<_> = children(design, "").into_iter().rev().map(|c| (1, c)).collect();
        // O limite evita um laço sem fim se o processo mandar pais circulares
        while let Some((depth, component)) = stack.pop().filter(|_| rows.len() <= design.components.len()) {
            let inside = children(design, &component.name);
            rows.push(Row { depth, component: Some(component), parent: !inside.is_empty() });
            if !self.is_closed(design, &component.name) {
                stack.extend(inside.into_iter().rev().map(|c| (depth + 1, c)));
            }
        }
        rows
    }

    /// Abre tudo o que contém este componente.
    fn reveal(&mut self, design: &Design, name: &str) {
        if name.is_empty() {
            return;
        }
        self.set_closed(design, "", false);
        let mut parent = design.find(name).map(|c| c.parent.clone());
        for _ in 0..design.components.len() {
            let Some(found) = parent.and_then(|p| design.find(&p)) else { return };
            self.set_closed(design, &found.name, false);
            parent = Some(found.parent.clone());
        }
    }

    pub fn show(&mut self, ui: &mut Ui, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let design = &controller.design;
        let current = (design.form.clone(), design.selected.clone());
        let moved = self.last.as_ref() != Some(&current);
        if moved {
            self.reveal(design, &design.selected);
            self.last = Some(current);
        }
        let rows = self.rows(design);
        let focus = ui.make_persistent_id("structure");
        ui.interact(ui.available_rect_before_wrap(), focus, Sense::focusable_noninteractive());
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let places: Vec<(Rect, &str)> = rows
                .iter()
                .map(|row| (self.row(ui, row, controller, moved, focus, actions), row.name()))
                .collect();
            self.drag(ui, design, &places, actions);
        });
        if ui.memory(|m| m.has_focus(focus)) {
            // Sem isto, as setas levariam o foco para outro lugar
            let filter = EventFilter { horizontal_arrows: true, vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(focus, filter));
            self.keyboard(ui, design, &rows, actions);
        }
    }

    /// Mostra onde os arrastados vão cair e, ao soltar, os põe lá.
    fn drag(&mut self, ui: &mut Ui, design: &Design, places: &[(Rect, &str)], actions: &mut Vec<Action>) {
        let Some(names) = &self.dragged else { return };
        let (pos, down) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down()));
        let Some(pos) = pos.filter(|_| !ui.input(|i| i.key_pressed(Key::Escape))) else {
            self.dragged = None;
            return;
        };
        let clip = ui.clip_rect();
        // Abaixo da última linha é o formulário
        let over = places.iter().find(|(rect, _)| rect.y_range().contains(pos.y)).map_or("", |(_, name)| name);
        let parent = if clip.contains(pos) { design.drop_parent(names, over) } else { None };
        if !down {
            if let Some(parent) = parent {
                let names: Vec<_> = design.carried(names).iter().map(|c| c.name.clone()).collect();
                self.set_closed(design, &parent, false);
                actions.push(Action::Reparent { names: names.join(","), parent });
            }
            self.dragged = None;
            return;
        }
        if let Some((rect, _)) = places.iter().find(|(_, name)| parent.as_deref() == Some(*name)) {
            ui.painter().rect_filled(*rect, 4.0, theme::accent().gamma_multiply(0.25));
            ui.painter().rect_stroke(*rect, 4.0, Stroke::new(1.5, theme::accent()), StrokeKind::Inside);
        }
        let text = if let [name] = &names[..] { name.clone() } else { format!("{} componentes", names.len()) };
        let layer = egui::LayerId::new(egui::Order::Tooltip, ui.scope_id().with("dragged"));
        let painter = ui.ctx().layer_painter(layer);
        let font = egui::TextStyle::Button.resolve(ui.style());
        let text = painter.layout_no_wrap(text, font, theme::text());
        let label = Rect::from_min_size(pos + vec2(14.0, 10.0), text.size() + vec2(12.0, 6.0));
        painter.rect_filled(label, 4.0, theme::raised());
        painter.rect_stroke(label, 4.0, Stroke::new(1.0, theme::accent()), StrokeKind::Inside);
        painter.galley(label.min + vec2(6.0, 3.0), text, theme::text());
        ui.ctx().set_cursor_icon(if parent.is_some() { CursorIcon::Grabbing } else { CursorIcon::NotAllowed });
        // Perto da borda, a árvore rola
        let edge = if pos.y < clip.top() + ROW { 1.0 } else if pos.y > clip.bottom() - ROW { -1.0 } else { 0.0 };
        ui.scroll_with_delta(vec2(0.0, edge * 6.0));
        ui.ctx().request_repaint();
    }

    /// Devolve o lugar da linha.
    fn row(
        &mut self,
        ui: &mut Ui,
        row: &Row,
        controller: &PasCraftDesigner,
        moved: bool,
        focus: egui::Id,
        actions: &mut Vec<Action>,
    ) -> Rect {
        let design = &controller.design;
        let (name, class) = match row.component {
            Some(c) => (c.name.as_str(), c.class.as_str()),
            None => (design.form.as_str(), design.form_class.as_str()),
        };
        let selected = if row.component.is_some() { design.is_selected(name) } else { design.selection.is_empty() };
        let font = egui::TextStyle::Button.resolve(ui.style());
        let text = ui.painter().layout_no_wrap(name.to_owned(), font.clone(), theme::text());
        let left = row.depth as f32 * STEP;
        let width = (left + 44.0 + text.size().x).max(ui.available_width());
        let (rect, response) = ui.allocate_exact_size(vec2(width, ROW), Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::TreeItem, true, selected, name));
        if moved && selected && row.name() == design.selected {
            ui.scroll_to_rect(rect, None::<Align>);
        }
        let arrow = Rect::from_min_size(rect.min + vec2(left, 0.0), vec2(18.0, ROW));
        let over_arrow = |pos: Option<egui::Pos2>| row.parent && pos.is_some_and(|p| arrow.contains(p));
        if ui.is_rect_visible(rect) {
            let painter = ui.painter();
            if selected {
                painter.rect_filled(rect, 4.0, theme::selected());
                let line = Stroke::new(1.0, theme::accent().gamma_multiply(0.6));
                painter.rect_stroke(rect, 4.0, line, StrokeKind::Inside);
            } else if response.hovered() {
                painter.rect_filled(rect, 4.0, theme::raised());
            }
            if row.parent {
                let color = if over_arrow(response.hover_pos()) { theme::text() } else { theme::weak_text() };
                let at = |x: f32, y: f32| arrow.center() + vec2(x, y);
                let points = if self.is_closed(design, row.name()) {
                    vec![at(-2.0, -4.0), at(2.0, 0.0), at(-2.0, 4.0)]
                } else {
                    vec![at(-4.0, -2.0), at(0.0, 2.0), at(4.0, -2.0)]
                };
                painter.add(Shape::line(points, Stroke::new(1.4, color)));
            }
            let icon = Rect::from_center_size(pos2(arrow.right() + 8.0, rect.center().y), vec2(16.0, 16.0));
            icons::component(painter, icon, if row.component.is_some() { class } else { "TForm" });
            let at = pos2(icon.right() + 6.0, rect.center().y);
            painter.text(at, Align2::LEFT_CENTER, name, font, theme::text());
        }
        if response.clicked() || response.secondary_clicked() {
            ui.memory_mut(|m| m.request_focus(focus));
        }
        if response.clicked() && over_arrow(response.interact_pointer_pos()) {
            self.set_closed(design, row.name(), !self.is_closed(design, row.name()));
            ui.ctx().request_repaint();
        } else if response.clicked() {
            let several = ui.input(|i| i.modifiers.command) && row.component.is_some();
            actions.push(Action::Select(if several { design.toggled(name) } else { row.name().to_owned() }));
        } else if response.secondary_clicked() && !selected {
            actions.push(Action::Select(row.name().to_owned()));
        }
        if response.drag_started_by(egui::PointerButton::Primary) && row.component.is_some() {
            // Um dos selecionados leva os outros
            let names = if selected { design.selection.clone() } else { vec![name.to_owned()] };
            self.dragged = Some(names).filter(|names| !design.carried(names).is_empty());
        }
        response.context_menu(|ui| menu(ui, controller, actions));
        let inherited = row.component.is_some_and(|c| c.inherited);
        let hint = if inherited { "\nVem do formulário de origem" } else { "" };
        if self.dragged.is_none() {
            response.on_hover_text(format!("{name}: {class}{hint}"));
        }
        rect
    }

    fn keyboard(&mut self, ui: &Ui, design: &Design, rows: &[Row], actions: &mut Vec<Action>) {
        let pressed = |key| ui.input(|i| i.key_pressed(key));
        if pressed(Key::Delete) && !design.selection.is_empty() {
            actions.push(Action::Delete(design.selected_names()));
            return;
        }
        let Some(index) = rows.iter().position(|r| r.name() == design.selected) else { return };
        let row = &rows[index];
        let closed = self.is_closed(design, row.name());
        let parent = || rows[..index].iter().rposition(|r| r.depth < row.depth);
        let next = if pressed(Key::ArrowDown) {
            Some(index + 1)
        } else if pressed(Key::ArrowUp) {
            index.checked_sub(1)
        } else if pressed(Key::ArrowRight) && row.parent {
            // Primeiro abre; depois entra
            self.set_closed(design, row.name(), false);
            (!closed).then_some(index + 1)
        } else if pressed(Key::ArrowLeft) {
            if row.parent && !closed {
                self.set_closed(design, row.name(), true);
                None
            } else {
                parent()
            }
        } else {
            None
        };
        if let Some(row) = next.and_then(|i| rows.get(i)) {
            actions.push(Action::Select(row.name().to_owned()));
        }
        ui.ctx().request_repaint();
    }
}

/// Os botões de ordem, no título do painel. Só aparecem onde a ordem importa.
pub fn order_buttons(ui: &mut Ui, design: &Design, actions: &mut Vec<Action>) {
    let selected = design.find(&design.selected).filter(|c| design.selection.len() == 1 && is_ordered(&c.class));
    let Some(selected) = selected else { return };
    // O título é montado da direita para a esquerda
    for (text, step, hint) in [("↓", "down", "Depois"), ("↑", "up", "Antes")] {
        if ui.small_button(text).on_hover_text(hint).clicked() {
            actions.push(Action::Reorder { name: selected.name.clone(), step });
        }
    }
}

fn menu(ui: &mut Ui, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
    let design = &controller.design;
    let some = !design.selection.is_empty();
    let one = design.find(&design.selected).filter(|_| design.selection.len() == 1);
    let item = |ui: &mut Ui, on: bool, text: &str| ui.add_enabled(on, egui::Button::new(text)).clicked();
    for (text, cut) in [("Recortar", true), ("Copiar", false)] {
        if item(ui, some, text)
            && let Some(copied) = controller.copy()
        {
            ui.ctx().copy_text(copied);
            if cut {
                actions.push(Action::Delete(design.selected_names()));
            }
        }
    }
    if item(ui, some, "Apagar") {
        actions.push(Action::Delete(design.selected_names()));
    }
    ui.separator();
    let steps = if one.is_some_and(|c| is_ordered(&c.class)) {
        [("Mover para antes", "up"), ("Mover para depois", "down")]
    } else {
        [("Trazer para a frente", "last"), ("Enviar para trás", "first")]
    };
    // Um componente sem lugar na tela, como um TTimer, não tem frente nem trás
    let movable = one.filter(|c| is_ordered(&c.class) || !c.icon);
    for (text, step) in steps {
        if item(ui, movable.is_some(), text) {
            actions.push(Action::Reorder { name: design.selected.clone(), step });
        }
    }
}
