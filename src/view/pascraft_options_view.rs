//! View: a janela de opções. Cada mudança vale na hora.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::thread;

use eframe::egui::{self, RichText, Slider, Ui};

use super::pascraft_designer_view::ICON_NAMES;
use super::pascraft_paths_view::path_list;
use super::pascraft_shortcuts_view::PasCraftShortcutsView;
use super::pascraft_templates_view::PasCraftTemplatesView;
use super::pascraft_theme as theme;
use crate::controller::pascraft_lazarus::{bundled, lazarus_dir};
use crate::controller::pascraft_options_manager::{export_theme, import_theme};
use crate::model::pascraft_uses_order::{UsesOptions, UsesOrder};
use crate::model::pascraft_format::FormatOptions;
use crate::model::pascraft_fonts::{FontFile, code_fonts, font_info};
use crate::model::pascraft_options::{
    EditorOptions, FONT_SIZE, INDENT, LINE_HEIGHT, MARGIN, MINIMAP_WIDTH, Options, Rgb, THEMES, Theme,
    ZOOM,
};

const BUILT_IN_FONT: &str = "JetBrains Mono (padrão)";

#[derive(Default, Clone, Copy, PartialEq)]
pub enum Page {
    #[default]
    Appearance,
    Editor,
    Shortcuts,
    Uses,
    Library,
    Templates,
    Format,
}

#[derive(Default)]
pub struct PasCraftOptionsView {
    pub open: bool,
    pub shortcuts: PasCraftShortcutsView,
    pub page: Page,
    pub templates: PasCraftTemplatesView,
    /// A pasta escolhida, até a janela principal usar.
    pub lazarus: Option<std::path::PathBuf>,
    /// As fontes do Windows, lidas na primeira vez que a página do editor aparece.
    fonts: Vec<FontFile>,
    loading: Option<Receiver<Vec<FontFile>>>,
    asked: bool,
    /// O nome do tema enquanto é digitado.
    name: Option<String>,
    error: String,
}

/// Como o "Organizar o uses" escreve.
fn uses(ui: &mut Ui, options: &mut UsesOptions) {
    let weak = |ui: &mut Ui, text: &str| {
        ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).wrap());
    };
    ui.label("Ordem das units");
    ui.radio_value(&mut options.order, UsesOrder::Level, "Por nível: FPC, Lazarus, outros pacotes e projeto");
    ui.radio_value(&mut options.order, UsesOrder::Alphabetical, "Alfabética");
    ui.add_space(6.0);
    ui.checkbox(&mut options.one_per_line, "Uma unit por linha");
    ui.add_enabled_ui(options.order == UsesOrder::Level, |ui| {
        ui.checkbox(&mut options.blank_line, "Linha em branco entre os níveis");
    });
    ui.checkbox(&mut options.after_adding, "Organizar também ao adicionar uma unit");
    ui.add_space(6.0);
    weak(ui, "Quando duas units têm um mesmo nome que o código usa, vale o da última. Essas não trocam \
              de ordem entre si, para o programa continuar igual.");
    ui.separator();
    let mut show = !options.hide_unused;
    ui.checkbox(&mut show, "Sublinhar as units não usadas");
    options.hide_unused = !show;
    if options.ignored.is_empty() {
        weak(ui, "Para manter uma delas sem aviso, use o botão direito sobre ela no código.");
        return;
    }
    ui.label("Sem aviso para estas. Clique em uma para voltar a avisar:");
    ui.horizontal_wrapped(|ui| {
        options.ignored.retain(|unit| !ui.button(format!("{unit}  ×")).clicked());
    });
}

/// Como o "Formatar o código" deixa o arquivo.
fn format(ui: &mut Ui, options: &mut FormatOptions, indent: usize) {
    ui.checkbox(&mut options.lower_keywords, "Palavras reservadas em minúsculas, como em begin");
    ui.checkbox(&mut options.spaces, "Espaços em volta dos operadores e depois das vírgulas");
    ui.checkbox(&mut options.begin_line, "O begin e o else em uma linha só deles");
    ui.checkbox(&mut options.blank_lines, "No máximo uma linha vazia seguida");
    ui.add_space(6.0);
    let text = format!(
        "O recuo é o Espaços do Tab da página Editor: {indent}. Só mudam os espaços, as quebras de linha e as \
         maiúsculas. Se a estrutura do código estiver incompleta, o arquivo fica como está."
    );
    ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).wrap());
    ui.separator();
    ui.checkbox(&mut options.ask, "Perguntar antes de formatar");
}

/// As pastas que valem para todos os projetos.
fn library(ui: &mut Ui, options: &mut Options) {
    let text = "Onde procurar units e includes em todos os projetos deste computador, como o Library \
                Path do Delphi. O Lazarus não lê esta lista: se o projeto também for aberto nele, \
                use as pastas das opções do projeto.";
    ui.add(egui::Label::new(RichText::new(text).color(theme::weak_text())).wrap());
    ui.add_space(6.0);
    let mut list: Vec<String> = options.library.iter().map(|p| p.display().to_string()).collect();
    path_list(ui, &mut list, Path::new(""), 220.0, |folder| folder.display().to_string());
    options.library = list.into_iter().map(PathBuf::from).collect();
}

impl PasCraftOptionsView {
    pub fn show(&mut self, ctx: &egui::Context, options: &mut Options) {
        if !self.open {
            return;
        }
        let mut open = true;
        // Sem bloquear a janela: dá para ver o código mudando
        egui::Window::new("Opções da IDE")
            .id(egui::Id::unique("options"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(600.0);
                ui.horizontal(|ui| {
                    for (page, text) in [
                        (Page::Appearance, "Aparência"),
                        (Page::Editor, "Editor"),
                        (Page::Format, "Formatação"),
                        (Page::Templates, "Templates"),
                        (Page::Shortcuts, "Atalhos"),
                        (Page::Uses, "Uses"),
                        (Page::Library, "Library Path"),
                    ] {
                        let text = RichText::new(text).heading();
                        if ui.selectable_value(&mut self.page, page, text).clicked() {
                            self.shortcuts.cancel();
                        }
                    }
                });
                ui.separator();
                match self.page {
                    Page::Appearance => self.appearance(ui, options),
                    Page::Editor => self.editor(ui, &mut options.editor),
                    Page::Shortcuts => self.shortcuts.show(ui, &mut options.shortcuts),
                    Page::Format => format(ui, &mut options.format, options.editor.indent),
                    Page::Templates => self.templates.show(ui, &mut options.templates),
                    Page::Uses => uses(ui, &mut options.uses),
                    Page::Library => library(ui, options),
                }
                if !self.error.is_empty() {
                    ui.colored_label(theme::error(), &self.error);
                }
            });
        if !open {
            self.close();
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.shortcuts.cancel();
        self.name = None;
        self.error.clear();
    }

    fn appearance(&mut self, ui: &mut Ui, options: &mut Options) {
        egui::Grid::new("appearance").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Tema");
            let before = options.theme.clone();
            egui::ComboBox::from_id_salt("theme").width(220.0).selected_text(&before).show_ui(
                ui,
                |ui| {
                    let own = options.themes.iter().map(|t| t.name.as_str());
                    for name in THEMES.iter().map(|t| t.0).chain(own) {
                        ui.selectable_value(&mut options.theme, name.to_owned(), name);
                    }
                },
            );
            if options.theme != before {
                self.name = None;
                self.error.clear();
            }
            ui.end_row();

            ui.label("Tamanho da interface");
            // Aplicar durante o arraste moveria o controle debaixo do mouse
            let id = ui.scope_id().with("zoom");
            let current = (options.zoom * 100.0).round();
            let mut zoom = ui.data(|d| d.get_temp(id)).unwrap_or(current);
            let range = ZOOM.start() * 100.0..=ZOOM.end() * 100.0;
            let slider = ui.add(Slider::new(&mut zoom, range).step_by(5.0).suffix("%"));
            if slider.dragged() || slider.has_focus() && ui.input(|i| i.pointer.any_down()) {
                ui.data_mut(|d| d.insert_temp(id, zoom));
            } else {
                ui.data_mut(|d| d.remove::<f32>(id));
                options.zoom = zoom / 100.0;
            }
            ui.end_row();
        });
        ui.checkbox(&mut options.one_line_bar, "Menu e botões em uma linha só, como no Delphi")
            .on_hover_text("Se a janela ficar estreita, voltam a ser duas linhas");
        ui.checkbox(&mut options.icon_names, ICON_NAMES)
            .on_hover_text("Os componentes que não aparecem no programa, como um TTimer");
        ui.horizontal(|ui| {
            ui.label("Lazarus");
            ui.label(RichText::new(lazarus_dir().display().to_string()).color(theme::weak_text()));
            if ui.button("Trocar...").clicked() {
                self.lazarus = rfd::FileDialog::new().set_title("Pasta do Lazarus").pick_folder();
            }
            // O que vem com o PasCraft dispensa instalar o Lazarus
            if let Some(ours) = bundled().filter(|b| *b != lazarus_dir())
                && ui.button("Usar o do PasCraft").clicked()
            {
                self.lazarus = Some(ours);
            }
        });
        ui.checkbox(&mut options.close_compile, "Fechar sozinha a janela da compilação, no fim");
        ui.checkbox(&mut options.reopen, "Ao iniciar, abrir o que estava aberto");
        ui.add_space(8.0);
        self.theme_buttons(ui, options);
        ui.separator();
        self.colors(ui, options);
        ui.separator();
        let version = concat!("PasCraft ", env!("CARGO_PKG_VERSION"), " - GPL-3.0 ou posterior");
        ui.horizontal(|ui| {
            ui.label(RichText::new(version).color(theme::weak_text()));
            ui.hyperlink_to("Código e novas versões", "https://github.com/Rtrevisan20/PasCraft");
        });
    }

    fn theme_buttons(&mut self, ui: &mut Ui, options: &mut Options) {
        let own = options.own_theme().is_some();
        ui.horizontal(|ui| {
            if ui.button("Copiar tema").on_hover_text("Cria um tema seu a partir deste").clicked() {
                let name = format!("{} (meu)", options.theme.trim_end_matches(" (meu)"));
                options.add_theme(Theme { name, colors: options.palette() });
                self.name = None;
            }
            let remove = ui.add_enabled(own, egui::Button::new("Excluir"));
            if remove.clicked() {
                options.remove_theme();
                self.name = None;
            }
            if ui.button("Importar...").clicked() {
                let file = rfd::FileDialog::new().add_filter("Tema do PasCraft", &["json"]).pick_file();
                match file.map(|f| import_theme(&f)) {
                    Some(Ok(theme)) => {
                        options.add_theme(theme);
                        self.error.clear();
                    }
                    Some(Err(error)) => self.error = error,
                    None => {}
                }
                self.name = None;
            }
            if ui.button("Exportar...").clicked() {
                let file = rfd::FileDialog::new()
                    .add_filter("Tema do PasCraft", &["json"])
                    .set_file_name(format!("{}.json", options.theme))
                    .save_file();
                let theme = Theme { name: options.theme.clone(), colors: options.palette() };
                let result = file.map_or(Ok(()), |f| export_theme(&f, &theme));
                self.error = result.err().unwrap_or_default();
            }
        });
    }

    fn colors(&mut self, ui: &mut Ui, options: &mut Options) {
        let free = self.name.as_ref().is_some_and(|n| options.is_name_free(n.trim()));
        let mut colors = options.palette();
        let own = options.own_theme().is_some();
        if own {
            ui.horizontal(|ui| {
                ui.label("Nome");
                let name = self.name.get_or_insert_with(|| options.theme.clone());
                let field = ui.add(egui::TextEdit::singleline(name).desired_width(220.0));
                if field.lost_focus() {
                    let name = name.trim().to_owned();
                    if free && !name.is_empty() {
                        if let Some(theme) = options.own_theme() {
                            theme.name = name.clone();
                        }
                        options.theme = name;
                    }
                    self.name = None;
                }
            });
        } else {
            let help = "Para mudar as cores, copie o tema.";
            ui.label(RichText::new(help).color(theme::weak_text()));
        }
        egui::ScrollArea::vertical().max_height(330.0).show(ui, |ui| {
            let mut last = "";
            for (group, label, color) in colors.entries() {
                if group != last {
                    ui.add_space(6.0);
                    ui.label(RichText::new(group).color(theme::accent()));
                    last = group;
                }
                ui.horizontal(|ui| {
                    let mut channels = color.channels();
                    if own {
                        ui.color_edit_button_srgb(&mut channels);
                    } else {
                        // Um botão desativado sairia apagado, com outra cor
                        let [r, g, b] = channels;
                        let size = ui.spacing().interact_size;
                        egui::color_picker::show_color(ui, egui::Color32::from_rgb(r, g, b), size);
                    }
                    *color = Rgb::from_channels(channels);
                    ui.label(label);
                    let text = RichText::new(String::from(*color)).monospace();
                    ui.label(text.color(theme::weak_text()));
                });
            }
        });
        if let Some(theme) = options.own_theme() {
            theme.colors = colors;
        }
    }

    /// Procura as fontes em outra thread.
    fn load_fonts(&mut self, ctx: &egui::Context) {
        if !std::mem::replace(&mut self.asked, true) {
            let (sender, receiver) = channel();
            self.loading = Some(receiver);
            let ctx = ctx.clone();
            thread::spawn(move || {
                let _ = sender.send(code_fonts());
                ctx.request_repaint();
            });
        }
        if let Some(fonts) = self.loading.as_ref().and_then(|r| r.try_recv().ok()) {
            self.fonts = fonts;
            self.loading = None;
        }
    }

    fn editor(&mut self, ui: &mut Ui, editor: &mut EditorOptions) {
        self.load_fonts(ui.ctx());
        egui::Grid::new("editor").num_columns(2).spacing([16.0, 8.0]).show(ui, |ui| {
            ui.label("Fonte");
            ui.horizontal(|ui| self.font(ui, editor));
            ui.end_row();
            ui.label("Tamanho da letra");
            ui.add(Slider::new(&mut editor.font_size, FONT_SIZE).step_by(1.0));
            ui.end_row();
            ui.label("Altura da linha");
            ui.add(Slider::new(&mut editor.line_height, LINE_HEIGHT).step_by(0.05));
            ui.end_row();
            ui.label("Espaços do Tab");
            ui.add(Slider::new(&mut editor.indent, INDENT));
            ui.end_row();
            ui.label("Margem direita");
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut editor.margin).range(MARGIN));
                ui.checkbox(&mut editor.show_margin, "Mostrar");
                ui.checkbox(&mut editor.wrap, "Quebrar as linhas nela");
            });
            ui.end_row();
            ui.label("Minimapa");
            ui.horizontal(|ui| {
                ui.checkbox(&mut editor.minimap, "Mostrar");
                let width = Slider::new(&mut editor.minimap_width, MINIMAP_WIDTH).step_by(10.0);
                ui.add_enabled(editor.minimap, width.text("largura"));
            });
            ui.end_row();
        });
        ui.add_space(6.0);
        ui.checkbox(&mut editor.line_numbers, "Mostrar os números das linhas");
        ui.checkbox(&mut editor.current_line, "Destacar a linha do cursor");
        ui.checkbox(&mut editor.line_changes, "Marcar as linhas modificadas");
        ui.checkbox(&mut editor.inline_problems, "Mostrar os erros e avisos ao lado do código");
        ui.checkbox(&mut editor.name_info, "Mostrar a declaração do nome em que o mouse parou");
        ui.checkbox(&mut editor.guides, "Ligar cada begin ao end com uma linha colorida");
        ui.checkbox(&mut editor.jumps, "Mostrar uma seta em break, continue, exit, raise e abort")
            .on_hover_text("Verde: segue mais abaixo ou volta ao começo do laço. Vermelha: sobe como exceção");
        ui.checkbox(&mut editor.folding, "Poder recolher rotinas e classes");
        ui.checkbox(&mut editor.templates, "Completar blocos com Enter ou Tab, como em try")
            .on_hover_text("begin, try, trye, repeat; e só com Tab: if, ife, for, forin, while, case");
        ui.add_space(8.0);
        let help = "Ctrl e a roda do mouse também mudam o tamanho da letra.";
        ui.label(RichText::new(help).color(theme::weak_text()));
        ui.add_space(8.0);
        if ui.button("Restaurar o padrão do editor").clicked() {
            *editor = EditorOptions::default();
        }
    }

    fn font(&mut self, ui: &mut Ui, editor: &mut EditorOptions) {
        let selected = match &editor.font {
            None => BUILT_IN_FONT.to_owned(),
            Some(path) => match self.fonts.iter().find(|f| f.path == *path) {
                Some(font) => font.name.clone(),
                None => path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),
            },
        };
        egui::ComboBox::from_id_salt("font").width(200.0).selected_text(selected).show_ui(ui, |ui| {
            ui.selectable_value(&mut editor.font, None, BUILT_IN_FONT);
            for font in &self.fonts {
                ui.selectable_value(&mut editor.font, Some(font.path.clone()), &font.name);
            }
            if self.loading.is_some() {
                ui.spinner();
            }
        });
        if ui.button("Outra...").clicked()
            && let Some(file) = rfd::FileDialog::new().add_filter("Fonte", &["ttf", "otf"]).pick_file()
        {
            if std::fs::read(&file).ok().and_then(|data| font_info(&data)).is_some() {
                editor.font = Some(file);
                self.error.clear();
            } else {
                self.error = "Este arquivo não é uma fonte que a IDE consiga usar.".into();
            }
        }
    }
}
