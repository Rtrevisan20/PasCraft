//! View: a janela que escolhe a fonte de um componente, com uma amostra.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use eframe::egui::{
    self, FontData, FontDefinitions, FontFamily, FontId, RichText, ScrollArea, TextEdit, Ui, vec2,
};

use super::pascraft_theme as theme;
use super::pascraft_widgets::primary_button;
use crate::model::pascraft_design::Property;
use crate::model::pascraft_fonts::{Face, system_fonts};

const SIZES: [i32; 16] = [8, 9, 10, 11, 12, 14, 16, 18, 20, 22, 24, 26, 28, 36, 48, 72];
/// Como o Pascal chama a fonte do Windows.
const DEFAULT: &str = "default";
const FACES: [(&str, bool, bool); 4] = [
    ("Normal", false, false),
    ("Itálico", false, true),
    ("Negrito", true, false),
    ("Negrito itálico", true, true),
];
const LIST: f32 = 190.0;

pub struct PasCraftFontView {
    pub component: String,
    /// A propriedade, como Font ou Title.Font.
    prop: String,
    name: String,
    size: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
    color: [u8; 3],
    /// Os valores ao abrir: só muda o que for diferente.
    before: Vec<(&'static str, String)>,
    color_before: [u8; 3],
    filter: String,
    faces: Vec<Face>,
    loading: Option<Receiver<Vec<Face>>>,
    /// As fontes da IDE, que voltam ao fechar.
    usual: FontDefinitions,
    /// A amostra que está carregada.
    sample: Option<(String, usize)>,
    scroll: bool,
}

pub enum Answer {
    Waiting,
    Closed,
    /// As propriedades que mudaram, com o nome inteiro.
    Chosen(Vec<(String, String)>),
}

impl PasCraftFontView {
    pub fn is_font(props: &[Property], name: &str) -> bool {
        let has = |last: &str| props.iter().any(|p| p.name.strip_prefix(name) == Some(last));
        has(".Name") && has(".Size") && has(".Style")
    }

    pub fn open(ctx: &egui::Context, component: &str, prop: &str, props: &[Property], color: [u8; 3]) -> Self {
        let value = |last: &str| {
            let name = format!("{prop}.{last}");
            props.iter().find(|p| p.name == name).map(|p| p.value.clone()).unwrap_or_default()
        };
        let style = value("Style");
        let (sender, receiver) = channel();
        let context = ctx.clone();
        thread::spawn(move || {
            let _ = sender.send(system_fonts());
            context.request_repaint();
        });
        let mut view = Self {
            component: component.to_owned(),
            prop: prop.to_owned(),
            name: value("Name"),
            size: value("Size"),
            bold: style.contains("fsBold"),
            italic: style.contains("fsItalic"),
            underline: style.contains("fsUnderline"),
            strike: style.contains("fsStrikeOut"),
            color,
            before: Vec::new(),
            color_before: color,
            filter: String::new(),
            faces: Vec::new(),
            loading: Some(receiver),
            usual: ctx.fonts(|f| f.definitions().clone()),
            sample: None,
            scroll: true,
        };
        view.before = view.values();
        view
    }

    fn values(&self) -> Vec<(&'static str, String)> {
        let styles = [
            (self.bold, "fsBold"),
            (self.italic, "fsItalic"),
            (self.underline, "fsUnderline"),
            (self.strike, "fsStrikeOut"),
        ];
        let styles: Vec<&str> = styles.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
        vec![
            ("Name", self.name.clone()),
            ("Size", self.size.trim().to_owned()),
            ("Style", format!("[{}]", styles.join(","))),
        ]
    }

    fn changes(&self) -> Vec<(String, String)> {
        let new = self.values().into_iter().zip(&self.before).filter(|(new, old)| new != *old);
        let mut result: Vec<_> =
            new.map(|((last, value), _)| (format!("{}.{last}", self.prop), value)).collect();
        if self.color != self.color_before {
            let [r, g, b] = self.color;
            result.push((format!("{}.Color", self.prop), format!("$00{b:02X}{g:02X}{r:02X}")));
        }
        result
    }

    pub fn show(&mut self, ctx: &egui::Context) -> Answer {
        if let Some(faces) = self.loading.as_ref().and_then(|r| r.try_recv().ok()) {
            (self.faces, self.loading, self.scroll) = (faces, None, true);
        }
        let mut answer = Answer::Waiting;
        let modal = egui::Modal::new(egui::Id::unique("font")).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.strong(format!("Fonte de {}", self.component.replace(',', ", ")));
            ui.add_space(6.0);
            let wrong = self.size.trim().parse::<i32>().ok().is_none_or(|n| n == 0 || n.abs() > 500);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(230.0);
                    self.families(ui);
                });
                ui.vertical(|ui| {
                    ui.set_width(150.0);
                    ui.label("Estilo");
                    for (text, bold, italic) in FACES {
                        let on = (self.bold, self.italic) == (bold, italic);
                        if ui.selectable_label(on, text).clicked() {
                            (self.bold, self.italic) = (bold, italic);
                        }
                    }
                    ui.add_space(8.0);
                    ui.checkbox(&mut self.underline, "Sublinhado");
                    ui.checkbox(&mut self.strike, "Riscado");
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.color_edit_button_srgb(&mut self.color);
                        ui.label("Cor");
                    });
                });
                ui.vertical(|ui| {
                    ui.label("Tamanho");
                    ui.add(TextEdit::singleline(&mut self.size).desired_width(90.0));
                    let area = ScrollArea::vertical().id_salt("font sizes").auto_shrink(false);
                    area.max_height(LIST).max_width(98.0).show(ui, |ui| {
                        for size in SIZES {
                            let text = size.to_string();
                            if ui.selectable_label(self.size.trim() == text, &text).clicked() {
                                self.size = text;
                            }
                        }
                    });
                });
            });
            ui.add_space(8.0);
            self.preview(ui);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let ok = ui.add_enabled_ui(!wrong, |ui| primary_button(ui, "OK", false)).inner.clicked();
                let enter = !wrong && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ok || enter {
                    answer = Answer::Chosen(self.changes());
                } else if ui.button("Cancelar").clicked() {
                    answer = Answer::Closed;
                }
                if wrong {
                    ui.colored_label(theme::error(), "O tamanho precisa ser um número.");
                }
            });
        });
        if matches!(answer, Answer::Waiting) && modal.should_close() {
            answer = Answer::Closed;
        }
        if !matches!(answer, Answer::Waiting) && self.sample.is_some() {
            ctx.set_fonts(self.usual.clone());
        }
        answer
    }

    fn families(&mut self, ui: &mut Ui) {
        ui.label("Fonte");
        let hint = if self.loading.is_some() { "Lendo as fontes..." } else { "Procurar" };
        let field = TextEdit::singleline(&mut self.filter).hint_text(hint).desired_width(f32::INFINITY);
        ui.add(field);
        let filter = self.filter.trim().to_lowercase();
        // A atual aparece mesmo se não foi achada, como as fontes antigas em .fon
        let mut names = vec![DEFAULT, self.name.as_str()];
        names.extend(self.faces.iter().map(|f| f.family.as_str()));
        names.retain(|name| name.to_lowercase().contains(&filter) || *name == DEFAULT && filter.is_empty());
        names.sort_by_key(|name| (*name != DEFAULT, name.to_lowercase()));
        names.dedup();
        let mut chosen = None;
        let area = ScrollArea::vertical().id_salt("font names").auto_shrink(false).max_height(LIST);
        area.show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for name in names {
                let text = if name == DEFAULT { "Padrão do Windows" } else { name };
                let on = name == self.name;
                let row = ui.selectable_label(on, text);
                if on && self.scroll && self.loading.is_none() {
                    row.scroll_to_me(Some(egui::Align::Center));
                    self.scroll = false;
                }
                if row.clicked() {
                    chosen = Some(name.to_owned());
                }
            }
        });
        self.name = chosen.unwrap_or_else(|| std::mem::take(&mut self.name));
    }

    /// A fonte da amostra: a mais próxima do estilo escolhido.
    fn face(&self) -> Option<&Face> {
        let name = if self.name == DEFAULT { "Segoe UI" } else { &self.name };
        let same = self.faces.iter().filter(|f| f.family.eq_ignore_ascii_case(name));
        same.max_by_key(|f| (f.bold == self.bold, f.italic == self.italic))
    }

    fn preview(&mut self, ui: &mut Ui) {
        let mut family = FontFamily::Proportional;
        if let Some(face) = self.face() {
            let key = (face.path.display().to_string(), face.index as usize);
            let name = FontFamily::Name(format!("{}#{}", key.0, key.1).into());
            if ui.fonts(|f| f.definitions().families.contains_key(&name)) {
                family = name;
            } else if self.sample.as_ref() != Some(&key) {
                // Vale a partir do próximo quadro. A anterior sai, para a memória não crescer
                if let Ok(data) = std::fs::read(&face.path) {
                    let mut fonts = self.usual.clone();
                    let mut data = FontData::from_owned(data);
                    data.index = face.index;
                    let id = format!("sample {}#{}", key.0, key.1);
                    fonts.font_data.insert(id.clone(), Arc::new(data));
                    let others = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
                    fonts.families.insert(name, std::iter::once(id).chain(others).collect());
                    ui.ctx().set_fonts(fonts);
                    ui.ctx().request_repaint();
                }
                self.sample = Some(key);
            }
        }
        let points = self.size.trim().parse::<f32>().unwrap_or(9.0);
        // Negativo é a altura em pontos da tela, sem a folga
        let height = if points < 0.0 { -points } else { points * 96.0 / 72.0 };
        let [r, g, b] = self.color;
        let mut text = RichText::new("AaBbYyZz 123 ção")
            .font(FontId::new(height.clamp(6.0, 96.0), family))
            .color(egui::Color32::from_rgb(r, g, b));
        if self.underline {
            text = text.underline();
        }
        if self.strike {
            text = text.strikethrough();
        }
        let frame = egui::Frame::new().fill(egui::Color32::from_gray(240)).corner_radius(4.0);
        frame.show(ui, |ui| {
            let size = vec2(ui.available_width(), 96.0);
            ui.allocate_ui_with_layout(size, egui::Layout::centered_and_justified(egui::Direction::TopDown), |ui| {
                ui.set_min_size(size);
                ui.add(egui::Label::new(text).truncate());
            });
        });
    }
}
