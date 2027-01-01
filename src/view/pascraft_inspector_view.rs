//! View: propriedades do componente selecionado.

use std::collections::HashSet;

use eframe::egui::{
    self, Align2, Color32, Key, Rect, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, TextStyle, Ui, vec2,
};

use super::pascraft_database_view::{PasCraftDatabaseView, editor_name, has_fields_window};
use super::pascraft_font_view::{Answer, PasCraftFontView};
use super::pascraft_theme as theme;
use super::pascraft_widgets::tab;
use crate::controller::pascraft_designer::{Action, PasCraftDesigner};
use crate::model::pascraft_design::{Component, Design, NamedColor, Property};
use crate::model::pascraft_fields::is_field;
use crate::model::pascraft_missing_password::missing_passwords;

/// Números de gesto daqui, longe dos que o formulário usa.
const GESTURES: u64 = 1 << 32;

/// Para clDefault, que não é uma cor certa: um cinza próximo do fundo.
const NO_COLOR: [u8; 3] = [58, 62, 68];

/// Uma cor sendo escolhida: vai para o designer conforme ele responde.
struct ColorEdit {
    component: String,
    prop: String,
    color: [u8; 3],
    sent: [u8; 3],
    gesture: u64,
}

/// Uma lista de textos aberta para edição.
struct LinesEdit {
    component: String,
    prop: String,
    text: String,
    hint: &'static str,
}

#[derive(Default)]
pub struct PasCraftInspectorView {
    /// Texto sendo digitado: componente, propriedade e valor.
    editing: Option<(String, String, String)>,
    color: Option<ColorEdit>,
    lines: Option<LinesEdit>,
    pub font: Option<PasCraftFontView>,
    pub database: PasCraftDatabaseView,
    /// Grupos abertos, como Font.
    open: HashSet<String>,
    gestures: u64,
    filter: String,
    events: bool,
}

/// A ordem entre os irmãos aparece no programa.
pub(super) fn is_ordered(class: &str) -> bool {
    matches!(class, "TMenuItem" | "TTabSheet" | "TAction") || is_field(class)
}

/// Botões que criam itens dentro ou ao lado do selecionado: texto, classe e pai.
fn new_items(component: &Component) -> Vec<(&'static str, &'static str, String)> {
    let inside = component.name.clone();
    let beside = component.parent.clone();
    match component.class.as_str() {
        "TPageControl" => vec![("Nova página", "TTabSheet", inside)],
        "TTabSheet" => vec![("Nova página", "TTabSheet", beside)],
        "TToolBar" => vec![("Novo botão", "TToolButton", inside)],
        "TToolButton" => vec![("Novo botão", "TToolButton", beside)],
        "TMainMenu" | "TPopupMenu" => vec![("Novo item", "TMenuItem", inside)],
        "TMenuItem" => {
            vec![("Novo item", "TMenuItem", beside), ("Novo subitem", "TMenuItem", inside)]
        }
        "TActionList" => vec![("Nova ação", "TAction", inside)],
        "TAction" => vec![("Nova ação", "TAction", beside)],
        _ => Vec::new(),
    }
}

/// Textos de várias linhas: o que cada linha é, e como preencher.
fn lines_kind(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "tree" => ("nó", "Um nó por linha. Um Tab no começo põe o nó dentro do anterior."),
        "items" => ("item", "Um item por linha. Um Tab separa o texto das outras colunas."),
        _ => ("linha", ""),
    }
}

fn parse_color(hex: &str) -> Option<[u8; 3]> {
    // O processo manda como a LCL guarda: azul, verde e vermelho
    let [_, b, g, r] = u32::from_str_radix(hex, 16).ok()?.to_be_bytes();
    Some([r, g, b])
}

/// Um conjunto como o Pascal escreve: [akTop,akLeft]
fn set_items(value: &str) -> Vec<&str> {
    let inside = value.trim_start_matches('[').trim_end_matches(']');
    inside.split(',').map(str::trim).filter(|item| !item.is_empty()).collect()
}

fn toggle_item(prop: &Property, item: &str) -> String {
    let current = set_items(&prop.value);
    let on = |option: &&String| current.contains(&option.as_str()) != (*option == item);
    let list: Vec<&str> = prop.options.iter().filter(on).map(String::as_str).collect();
    format!("[{}]", list.join(","))
}

/// O que fazer com o texto digitado em uma propriedade.
/// Se o valor é uma senha, que aparece como bolinhas. Vale para os componentes de qualquer pacote.
fn is_password(prop: &str) -> bool {
    let name = prop.to_lowercase();
    name.ends_with("password") || name.ends_with("senha")
}

fn typed(component: &str, prop: &Property, text: String) -> Action {
    let (name, prop_name) = (component.to_owned(), prop.name.clone());
    // Sem nome, o evento só é desligado; o método fica no código
    if prop.kind == "event" && !text.trim().is_empty() {
        Action::LinkEvent { name, prop: prop_name, method: text }
    } else {
        Action::SetProperty { name, prop: prop_name, value: text, gesture: 0 }
    }
}

impl PasCraftInspectorView {
    pub fn is_editing(&self) -> bool {
        self.editing.is_some()
    }

    /// Confirma o texto digitado quando o painel deixa de aparecer.
    pub fn confirm(&mut self, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let Some((component, name, text)) = self.editing.take() else { return };
        let design = &controller.design;
        let prop = design.props.iter().find(|p| p.name == name && p.value != text);
        if let Some(prop) = prop.filter(|_| design.selected == component) {
            actions.push(typed(&component, prop, text));
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        controller: &PasCraftDesigner,
        actions: &mut Vec<Action>,
    ) {
        let design = &controller.design;
        ui.add_space(6.0);
        selector(ui, design, actions);
        let selected = design.find(&design.selected);
        let alone = selected.filter(|_| design.selection.len() == 1);
        let items = alone.map(new_items).unwrap_or_default();
        if let Some((class, text)) = alone.and_then(|c| Some((&c.class, editor_name(&c.class)?))) {
            ui.horizontal(|ui| {
                if ui.button(text).clicked() {
                    self.database.open(controller);
                }
                if has_fields_window(class) && ui.button("Campos...").clicked() {
                    self.database.open_fields(controller);
                }
            });
        }
        if let Some(alone) = alone.filter(|c| editor_name(&c.class).is_some()) {
            let list = missing_passwords(controller.shown_lfm());
            if let Some(missing) = list.iter().find(|m| m.opener == alone.name) {
                ui.label(egui::RichText::new(missing.text()).color(theme::warning()));
            }
        }
        if !items.is_empty() {
            ui.horizontal(|ui| {
                for (text, class, parent) in items {
                    if ui.button(text).clicked() {
                        let class = class.to_owned();
                        actions.push(Action::Add { class, parent, left: 0, top: 0 });
                    }
                }
                // A ordem não aparece em nenhuma propriedade
                for (text, step, hint) in [("↑", "up", "Antes"), ("↓", "down", "Depois")] {
                    let ordered =
                        matches!(design.find(&design.selected), Some(c) if is_ordered(&c.class));
                    if ordered && ui.small_button(text).on_hover_text(hint).clicked() {
                        actions.push(Action::Reorder { name: design.selected.clone(), step });
                    }
                }
            });
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (events, title) in [(false, "Propriedades"), (true, "Eventos")] {
                if tab(ui, self.events == events, title, false).0.clicked() {
                    self.events = events;
                }
            }
        });
        ui.add(
            TextEdit::singleline(&mut self.filter)
                .hint_text("Filtrar")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(4.0);

        let filter = self.filter.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.spacing_mut().interact_size.y = 22.0;
            ui.spacing_mut().button_padding.y = 2.0;
            let name_width = (ui.available_width() * 0.42).floor();
            for prop in &design.props {
                if (prop.kind == "event") != self.events {
                    continue;
                }
                let depth = prop.name.matches('.').count();
                // Procurando, tudo o que combina aparece; senão, só o que está em grupos abertos
                let visible = if filter.is_empty() {
                    prop.name.match_indices('.').all(|(at, _)| self.open.contains(&prop.name[..at]))
                } else {
                    prop.name.to_lowercase().contains(&filter)
                };
                if !visible {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        vec2(name_width, ui.spacing().interact_size.y),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.set_min_width(name_width);
                            let item_name;
                            let name = if filter.is_empty() {
                                ui.add_space(depth as f32 * 12.0);
                                let last = prop.name.rsplit('.').next().unwrap_or_default();
                                // Os itens de uma coleção, contados a partir de 1
                                let number = last.parse().map(|n: usize| (n + 1).to_string());
                                item_name = number.unwrap_or_else(|_| last.to_owned());
                                &item_name
                            } else {
                                &prop.name
                            };
                            self.name(ui, prop, name);
                        },
                    );
                    self.value(ui, controller, prop, actions);
                });
            }
        });
        self.edit_lines(ui, actions);
        self.edit_font(ui, actions);
        self.send_color(ui, controller, actions);
    }

    fn name(&mut self, ui: &mut Ui, prop: &Property, name: &str) {
        ui.spacing_mut().item_spacing.x = 2.0;
        if !matches!(prop.kind.as_str(), "group" | "collection" | "item") {
            ui.add_space(14.0);
            ui.add(egui::Label::new(name).truncate()).on_hover_text(&prop.name);
            return;
        }
        let open = self.open.contains(&prop.name);
        let (_, arrow) = ui.allocate_exact_size(vec2(12.0, 12.0), egui::Sense::click());
        egui::collapsing_header::paint_default_icon(ui, if open { 1.0 } else { 0.0 }, &arrow);
        let label = ui.add(egui::Label::new(name).truncate().sense(egui::Sense::click()));
        if (arrow.clicked() || label.clicked()) && !self.open.remove(&prop.name) {
            self.open.insert(prop.name.clone());
        }
    }

    fn value(
        &mut self,
        ui: &mut Ui,
        controller: &PasCraftDesigner,
        prop: &Property,
        actions: &mut Vec<Action>,
    ) {
        let component = &controller.design.selected_names();
        let component = component.as_str();
        let set = |value: String| Action::SetProperty {
            name: component.to_owned(),
            prop: prop.name.clone(),
            value,
            gesture: 0,
        };
        match prop.kind.as_str() {
            "choice" => {
                egui::ComboBox::from_id_salt((component, &prop.name))
                    .selected_text(&prop.value)
                    .width(ui.available_width())
                    .truncate()
                    .show_ui(ui, |ui| {
                        for option in &prop.options {
                            let text = if option.is_empty() { "(nenhum)" } else { option };
                            if ui.selectable_label(*option == prop.value, text).clicked()
                                && *option != prop.value
                            {
                                actions.push(set(option.clone()));
                            }
                        }
                    });
            }
            "set" => {
                egui::ComboBox::from_id_salt((component, &prop.name))
                    .selected_text(&prop.value)
                    .width(ui.available_width())
                    .truncate()
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show_ui(ui, |ui| {
                        for option in &prop.options {
                            let mut on = set_items(&prop.value).contains(&option.as_str());
                            if ui.checkbox(&mut on, option).changed() && !controller.busy() {
                                actions.push(set(toggle_item(prop, option)));
                            }
                        }
                    });
            }
            "color" => {
                self.color_button(ui, component, prop);
                self.text(ui, component, prop, ui.available_width() - 30.0, actions);
                color_list(ui, &controller.colors, &prop.value, |name| actions.push(set(name)));
            }
            "collection" => {
                if ui.button("Novo item").clicked() {
                    // Já mostra o que acabou de criar
                    self.open.insert(prop.name.clone());
                    self.open.insert(format!("{}.{}", prop.name, prop.value));
                    actions.push(Action::EditItem {
                        name: component.to_owned(),
                        prop: prop.name.clone(),
                        step: "add",
                        index: 0,
                    });
                }
                ui.label(egui::RichText::new(&prop.value).color(theme::weak_text()));
            }
            "item" => {
                let Some((list, index)) = prop.name.rsplit_once('.') else { return };
                for (text, step, hint) in
                    [("↑", "up", "Antes"), ("↓", "down", "Depois"), ("×", "delete", "Apagar")]
                {
                    if ui.small_button(text).on_hover_text(hint).clicked() {
                        actions.push(Action::EditItem {
                            name: component.to_owned(),
                            prop: list.to_owned(),
                            step,
                            index: index.parse().unwrap_or_default(),
                        });
                    }
                }
                let text = egui::RichText::new(&prop.value).color(theme::weak_text());
                ui.add(egui::Label::new(text).truncate());
            }
            "lines" | "tree" | "items" => {
                let (one, hint) = lines_kind(&prop.kind);
                let count = prop.value.lines().count();
                let plural = match one {
                    "item" => "itens".into(),
                    one => format!("{one}s"),
                };
                let text = format!("{count} {}...", if count == 1 { one } else { &plural });
                let class = controller.design.find(component).map(|c| c.class.as_str());
                if ui.button(text).clicked() {
                    if prop.name == "SQL" && class.is_some_and(|c| editor_name(c).is_some()) {
                        self.database.open(controller);
                        return;
                    }
                    self.lines = Some(LinesEdit {
                        component: component.to_owned(),
                        prop: prop.name.clone(),
                        text: prop.value.replace('\r', "").trim_end_matches('\n').to_owned(),
                        hint,
                    });
                }
            }
            "picture" => {
                let empty = prop.value.is_empty();
                let text = if empty { "Escolher..." } else { &prop.value };
                if ui.button(text).on_hover_text("Escolher uma imagem").clicked() {
                    let file = rfd::FileDialog::new()
                        .add_filter(
                            "Imagens",
                            &["png", "jpg", "jpeg", "bmp", "gif", "ico", "xpm", "tif", "tiff"],
                        )
                        .pick_file();
                    actions.extend(file.map(|f| set(f.to_string_lossy().into_owned())));
                }
                if !empty && ui.small_button("×").on_hover_text("Tirar a imagem").clicked() {
                    actions.push(set(String::new()));
                }
            }
            "event" => {
                let hint = if prop.value.is_empty() { "Criar o método" } else { "Ir para o código" };
                // O botão vem primeiro: o campo fica só com o que sobra, e a linha nunca alarga o painel
                let right = egui::Layout::right_to_left(egui::Align::Center);
                ui.with_layout(right, |ui| {
                    if ui.small_button("...").on_hover_text(hint).clicked() {
                        actions.push(Action::LinkEvent {
                            name: component.to_owned(),
                            prop: prop.name.clone(),
                            method: String::new(),
                        });
                    }
                    self.text(ui, component, prop, ui.available_width(), actions);
                });
            }
            "text" => self.text(ui, component, prop, ui.available_width(), actions),
            "group" if PasCraftFontView::is_font(&controller.design.props, &prop.name) => {
                let props = &controller.design.props;
                let part = |last: &str| {
                    let name = format!("{}.{last}", prop.name);
                    props.iter().find(|p| p.name == name)
                };
                let value = |last: &str| part(last).map_or("", |p| p.value.as_str());
                let name = if value("Name") == "default" { "Padrão" } else { value("Name") };
                let text = format!("{name}, {}", value("Size"));
                // Como nos eventos: o botão à direita e o texto no que sobra
                let right = egui::Layout::right_to_left(egui::Align::Center);
                let button = ui.with_layout(right, |ui| {
                    let button = ui.small_button("...").on_hover_text("Escolher a fonte");
                    let size = egui::vec2(ui.available_width(), ui.spacing().interact_size.y);
                    let left = egui::Layout::left_to_right(egui::Align::Center);
                    ui.allocate_ui_with_layout(size, left, |ui| {
                        let text = egui::RichText::new(text).color(theme::weak_text());
                        ui.add(egui::Label::new(text).truncate());
                    });
                    button
                });
                if button.inner.clicked() {
                    // clDefault aparece preto, como em um formulário comum
                    let color = part("Color").and_then(|p| parse_color(&p.color)).unwrap_or_default();
                    self.font = Some(PasCraftFontView::open(ui.ctx(), component, &prop.name, props, color));
                }
            }
            _ => {
                let text = egui::RichText::new(&prop.value).color(theme::weak_text());
                ui.add(egui::Label::new(text).truncate());
            }
        }
    }

    fn text(
        &mut self,
        ui: &mut Ui,
        component: &str,
        prop: &Property,
        width: f32,
        actions: &mut Vec<Action>,
    ) {
        let is_editing =
            matches!(&self.editing, Some((c, p, _)) if c == component && *p == prop.name);
        let mut text = match &self.editing {
            Some((_, _, text)) if is_editing => text.clone(),
            _ => prop.value.clone(),
        };
        let response = ui.add(
            TextEdit::singleline(&mut text)
                .id_salt((component, &prop.name))
                .password(is_password(&prop.name))
                .desired_width(width),
        );
        if response.lost_focus() {
            // Esc desiste; Enter ou sair do campo confirma
            if is_editing {
                self.editing = None;
                if text != prop.value && !ui.input(|i| i.key_pressed(Key::Escape)) {
                    actions.push(typed(component, prop, text));
                }
            }
        } else if response.changed() {
            self.editing = Some((component.to_owned(), prop.name.clone(), text));
        }
    }

    fn color_button(&mut self, ui: &mut Ui, component: &str, prop: &Property) {
        let current = parse_color(&prop.color).unwrap_or(NO_COLOR);
        let editing = self.color.as_ref().filter(|c| c.component == component && c.prop == prop.name);
        let mut color = editing.map_or(current, |c| c.color);
        ui.spacing_mut().interact_size.x = 24.0;
        if !egui::color_picker::color_edit_button_srgb(ui, &mut color).changed() {
            return;
        }
        match &mut self.color {
            Some(c) if c.component == component && c.prop == prop.name => c.color = color,
            _ => {
                self.gestures += 1;
                self.color = Some(ColorEdit {
                    component: component.to_owned(),
                    prop: prop.name.clone(),
                    color,
                    sent: current,
                    gesture: GESTURES + self.gestures,
                });
            }
        }
    }

    /// Arrastar no seletor de cores é um passo só de desfazer.
    fn send_color(&mut self, ui: &Ui, controller: &PasCraftDesigner, actions: &mut Vec<Action>) {
        let Some(edit) = &mut self.color else { return };
        if controller.busy() {
            return;
        }
        if edit.color != edit.sent {
            edit.sent = edit.color;
            let [r, g, b] = edit.color;
            actions.push(Action::SetProperty {
                name: edit.component.clone(),
                prop: edit.prop.clone(),
                value: format!("$00{b:02X}{g:02X}{r:02X}"),
                gesture: edit.gesture,
            });
        } else if !ui.input(|i| i.pointer.any_down()) {
            self.color = None;
        }
    }

    /// Tudo o que mudou na janela é um passo só de desfazer.
    fn edit_font(&mut self, ui: &Ui, actions: &mut Vec<Action>) {
        let Some(edit) = &mut self.font else { return };
        let answer = edit.show(ui.ctx());
        if let Answer::Chosen(changes) = &answer {
            self.gestures += 1;
            actions.extend(changes.iter().map(|(prop, value)| Action::SetProperty {
                name: edit.component.clone(),
                prop: prop.clone(),
                value: value.clone(),
                gesture: GESTURES + self.gestures,
            }));
        }
        if !matches!(answer, Answer::Waiting) {
            self.font = None;
        }
    }

    /// As janelas da conexão e do SQL. Fora de `show`: abrem também com o Inspetor escondido.
    pub fn edit_database(
        &mut self,
        ctx: &egui::Context,
        controller: &PasCraftDesigner,
        actions: &mut Vec<Action>,
    ) {
        self.database.show_fields(ctx, controller, actions);
        let changes = self.database.show(ctx, controller);
        if !changes.is_empty() {
            self.gestures += 1;
        }
        let gesture = GESTURES + self.gestures;
        actions.extend(
            changes.into_iter().map(|(name, prop, value)| Action::SetProperty { name, prop, value, gesture }),
        );
    }

    fn edit_lines(&mut self, ui: &Ui, actions: &mut Vec<Action>) {
        let Some(edit) = &mut self.lines else { return };
        let mut close = false;
        let modal = egui::Modal::new(egui::Id::unique("lines")).show(ui.ctx(), |ui| {
            ui.set_width(420.0);
            ui.strong(format!("{}.{}", edit.component, edit.prop));
            if !edit.hint.is_empty() {
                ui.label(egui::RichText::new(edit.hint).color(theme::weak_text()));
            }
            ui.add_space(6.0);
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.add(
                    TextEdit::multiline(&mut edit.text)
                        .lock_focus(true)
                        .desired_rows(14)
                        .desired_width(f32::INFINITY),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("OK").clicked() {
                    close = true;
                    actions.push(Action::SetProperty {
                        name: edit.component.clone(),
                        prop: edit.prop.clone(),
                        value: edit.text.clone(),
                        gesture: 0,
                    });
                }
                close |= ui.button("Cancelar").clicked();
            });
        });
        if close || modal.should_close() {
            self.lines = None;
        }
    }
}

/// O selecionado e, ao abrir, todos os componentes: há os que não se alcança com o mouse,
/// como itens de menu.
/// As cores com nome, cada uma com um quadrado da cor dela.
fn color_list(ui: &mut Ui, colors: &[NamedColor], current: &str, mut choose: impl FnMut(String)) {
    const ROW: f32 = 22.0;
    ui.menu_button("▼", |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        // Na lista aberta, a atual começa à vista
        let at = colors.iter().position(|c| c.name == current).unwrap_or(0) as f32;
        let area = ScrollArea::vertical().id_salt("named colors").max_height(320.0);
        let area = if ui.is_sizing_pass() { area } else { area.auto_shrink(false) };
        let opened = ui.scope_id().with("opened");
        let now = ui.ctx().cumulative_pass_nr();
        let first = ui.data_mut(|d| {
            let pass = d.get_temp::<u64>(opened);
            d.insert_temp(opened, now);
            pass.is_none_or(|last| now > last + 2)
        });
        let area = if first { area.vertical_scroll_offset((at - 4.0).max(0.0) * ROW) } else { area };
        ui.set_width(220.0);
        area.show(ui, |ui| {
            for item in colors {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                if !ui.is_rect_visible(rect) {
                    continue;
                }
                if response.hovered() || item.name == current {
                    let strength = if response.hovered() { 0.35 } else { 0.2 };
                    ui.painter().rect_filled(rect, 3.0, theme::accent().gamma_multiply(strength));
                }
                let square = Rect::from_min_size(rect.min + vec2(5.0, 4.0), vec2(22.0, ROW - 8.0));
                if let Some([r, g, b]) = parse_color(&item.color) {
                    ui.painter().rect_filled(square, 2.0, Color32::from_rgb(r, g, b));
                }
                ui.painter().rect_stroke(square, 2.0, Stroke::new(1.0, theme::weak_text()), StrokeKind::Inside);
                let font = TextStyle::Button.resolve(ui.style());
                ui.painter().text(rect.min + vec2(34.0, ROW / 2.0), Align2::LEFT_CENTER, &item.name, font, theme::text());
                if response.clicked() {
                    choose(item.name.clone());
                    ui.close();
                }
            }
        });
    })
    .response
    .on_hover_text("Escolher pelo nome");
}

fn selector(ui: &mut Ui, design: &Design, actions: &mut Vec<Action>) {
    let form = format!("{}: {}", design.form, design.form_class);
    let title = |c: &Component| format!("{}: {}", c.name, c.class);
    let selected = match design.selection.len() {
        0 | 1 => design.find(&design.selected).map_or(form.clone(), title),
        count => format!("{count} componentes"),
    };
    egui::ComboBox::from_id_salt("components")
        .selected_text(egui::RichText::new(selected).strong().color(theme::text()))
        .width(ui.available_width())
        .truncate()
        .height(420.0)
        .show_ui(ui, |ui| {
            if ui.selectable_label(design.selected.is_empty(), form).clicked() {
                actions.push(Action::Select(String::new()));
            }
            for (depth, component) in design.tree() {
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 14.0);
                    let current = design.is_selected(&component.name);
                    if ui.selectable_label(current, title(component)).clicked() {
                        actions.push(Action::Select(component.name.clone()));
                        ui.close();
                    }
                });
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_values_from_the_host() {
        assert_eq!(parse_color("0000FF"), Some([255, 0, 0]));
        assert_eq!(parse_color(""), None);
        let prop = Property {
            value: "[akTop,akLeft]".into(),
            options: ["akTop", "akLeft", "akRight"].map(String::from).to_vec(),
            ..Default::default()
        };
        assert_eq!(toggle_item(&prop, "akRight"), "[akTop,akLeft,akRight]");
        assert_eq!(toggle_item(&prop, "akTop"), "[akLeft]");
        assert!(set_items("[]").is_empty());
        assert!(is_password("Password") && is_password("Proxy.UserPassword") && is_password("Senha"));
        assert!(!is_password("PasswordChar") && !is_password("UserName"));
    }
}
