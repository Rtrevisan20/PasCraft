//! View: a paleta de componentes. Dá para clicar em um e no formulário, arrastar até lá, ou usar
//! só o teclado.

use eframe::egui::{self, Align, CursorIcon, EventFilter, Id, Key, Layout, Modifiers, Pos2, RichText, Sense, Ui, vec2};

use super::pascraft_icons as icons;
use super::pascraft_theme as theme;
use super::pascraft_widgets::{clear_button, icon_button, icon_button_with};
use crate::model::pascraft_design::PaletteItem;

/// O que fazer com um componente escolhido.
#[derive(Debug, Clone, PartialEq)]
pub enum Placing {
    /// Em um lugar livre, dentro do que está selecionado.
    Free(String),
    /// Solto com o mouse, em um ponto da tela.
    At(String, Pos2),
}

#[derive(Default)]
pub struct PasCraftPaletteView {
    filter: String,
    /// Leva o teclado para a busca, assim que ela o aceitar.
    pub focus: bool,
    /// O escolhido pelas setas.
    row: usize,
    scroll: bool,
    /// Os que estavam à vista no último quadro, na ordem.
    shown: Vec<String>,
    /// Alguma página estava aberta no último quadro.
    any_open: bool,
}

/// Do ponto na janela para o ponto na tela: a paleta pode estar em outra janela.
pub fn on_screen(ui: &Ui, pos: Pos2) -> Pos2 {
    pos + ui.input(|i| i.viewport().inner_rect).map_or(egui::Vec2::ZERO, |r| r.min.to_vec2())
}

impl PasCraftPaletteView {
    pub fn show(&mut self, ui: &mut Ui, palette: &[PaletteItem], tool: &mut Option<String>) -> Option<Placing> {
        let (field, list) = (Id::unique("palette search"), Id::unique("palette list"));
        let mut result = None;
        if self.focus {
            ui.memory_mut(|m| m.request_focus(field));
        }
        let last = self.shown.len().saturating_sub(1);
        if ui.memory(|m| m.has_focus(field)) {
            let key = |key| ui.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            if (key(Key::Enter) || key(Key::ArrowDown)) && !self.shown.is_empty() {
                (self.row, self.scroll) = (0, true);
                ui.memory_mut(|m| m.request_focus(list));
            }
        } else if ui.memory(|m| m.has_focus(list)) {
            let count = |key| ui.input_mut(|i| i.count_and_consume_key(Modifiers::NONE, key));
            let (down, up) = (count(Key::ArrowDown), count(Key::ArrowUp));
            let pages = count(Key::PageDown) as isize - count(Key::PageUp) as isize;
            if up > self.row {
                ui.memory_mut(|m| m.request_focus(field));
            }
            self.scroll |= down + up > 0 || pages != 0;
            self.row = (self.row + down).saturating_sub(up).saturating_add_signed(pages * 10).min(last);
            if count(Key::Enter) > 0 {
                result = self.shown.get(self.row).cloned().map(Placing::Free);
            }
        }
        let mut every = None;
        let row = vec2(ui.available_width(), 24.0);
        let search = ui.allocate_ui_with_layout(row, Layout::right_to_left(Align::Center), |ui| {
            let (hint, tool) = match self.any_open {
                true => ("Fechar todas as páginas", icons::Tool::CollapseAll),
                false => ("Abrir todas as páginas", icons::Tool::ExpandAll),
            };
            let button = ui.add_enabled_ui(self.filter.trim().is_empty(), |ui| {
                icon_button(ui, false, "", |painter, rect| icons::tool(painter, rect, tool))
            });
            if button.inner.on_hover_text(hint).clicked() {
                every = Some(!self.any_open);
            }
            let search = egui::TextEdit::singleline(&mut self.filter)
                .id(field)
                .hint_text("Procurar")
                .desired_width(f32::INFINITY);
            let search = ui.add(search);
            if !self.filter.is_empty() && clear_button(ui, search.rect) {
                self.filter.clear();
                self.row = 0;
                ui.memory_mut(|m| m.request_focus(field));
            }
            search
        });
        let search = search.inner;
        if search.changed() {
            self.row = 0;
        }
        // Recolhida na borda, no primeiro quadro em que abre ela só é medida, e perde o foco
        if self.focus && search.enabled() && ui.is_visible() {
            self.focus = false;
        } else if self.focus {
            ui.ctx().request_repaint();
        }
        let active = ui.memory(|m| m.has_focus(list));

        let filter = self.filter.trim().to_lowercase();
        let mut pages: Vec<&str> = Vec::new();
        for item in palette {
            if !pages.contains(&item.page.as_str()) {
                pages.push(&item.page);
            }
        }
        // Só a lista rola: a busca fica sempre à vista, e o botão não sai de baixo do mouse
        let whole = ui.clip_rect();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            self.shown.clear();
            self.any_open = false;
            let top = ui.cursor().min;
            for (index, page) in pages.into_iter().enumerate() {
                let items: Vec<_> = palette
                    .iter()
                    .filter(|i| i.page == page && i.class.to_lowercase().contains(&filter))
                    .collect();
                if items.is_empty() {
                    continue;
                }
                let mut header = egui::CollapsingHeader::new(page).default_open(index == 0);
                if !filter.is_empty() {
                    header = header.open(Some(true));
                } else if every.is_some() {
                    header = header.open(every);
                }
                let page = header.show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.spacing_mut().button_padding.y = 3.0;
                    for item in items {
                        let here = active && self.shown.len() == self.row;
                        self.shown.push(item.class.clone());
                        let selected = tool.as_ref() == Some(&item.class);
                        let name = item.class.strip_prefix('T').unwrap_or(&item.class);
                        let button = icon_button_with(ui, selected || here, name, Sense::click_and_drag(), |painter, rect| {
                            icons::component(painter, rect, &item.class);
                        });
                        if here && std::mem::take(&mut self.scroll) {
                            button.scroll_to_me(None);
                        }
                        if let Some(placing) = drop_of(ui, whole, &button, &item.class) {
                            *tool = None;
                            result = Some(placing);
                        }
                        if button.double_clicked() {
                            *tool = None;
                            result = Some(Placing::Free(item.class.clone()));
                        } else if button.on_hover_text(&item.class).clicked() {
                            *tool = if selected { None } else { Some(item.class.clone()) };
                        }
                    }
                });
                self.any_open |= every.unwrap_or(page.openness > 0.5);
            }
            // Quem recebe as setas depois da busca
            let area = egui::Rect::from_min_size(top, vec2(1.0, 1.0));
            ui.interact(area, list, Sense::focusable_noninteractive());
            if active {
                let filter = EventFilter { vertical_arrows: true, ..Default::default() };
                ui.memory_mut(|m| m.set_focus_lock_filter(list, filter));
            }
            ui.add_space(8.0);
            let help = "Arraste para o formulário, ou escolha um e clique nele. Com dois cliques ou Enter, \
                        entra no que está selecionado.";
            ui.label(RichText::new(help).small().color(theme::weak_text()));
        });
        result
    }
}

/// O componente que o mouse leva, e onde foi solto. Soltar na própria paleta desiste.
fn drop_of(ui: &Ui, palette: egui::Rect, drag: &egui::Response, class: &str) -> Option<Placing> {
    let pos = ui.input(|i| i.pointer.latest_pos())?;
    let outside = !palette.contains(pos);
    if drag.dragged() && outside {
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        let layer = egui::LayerId::new(egui::Order::Tooltip, Id::unique("palette drag"));
        let painter = ui.ctx().layer_painter(layer);
        let font = egui::TextStyle::Button.resolve(ui.style());
        let name = class.strip_prefix('T').unwrap_or(class);
        let galley = painter.layout_no_wrap(name.to_owned(), font, theme::text());
        let place = egui::Rect::from_min_size(pos + vec2(12.0, 12.0), galley.size() + vec2(34.0, 10.0));
        let border = egui::Stroke::new(1.0, theme::accent());
        painter.rect(place, 4.0, theme::raised(), border, egui::StrokeKind::Inside);
        let icon = egui::Rect::from_min_size(place.min + vec2(6.0, 5.0), egui::Vec2::splat(16.0));
        icons::component(&painter, icon, class);
        painter.galley(place.min + vec2(28.0, 5.0), galley, theme::text());
    }
    (drag.drag_stopped() && outside).then(|| Placing::At(class.to_owned(), on_screen(ui, pos)))
}
