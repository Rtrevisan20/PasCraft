//! View: os ícones dos componentes e da barra de botões, desenhados em uma grade de 16 x 16.
//!
//! São formas simples em vez de imagens: ficam nítidas em qualquer escala da tela e não
//! dependem dos ícones do Lazarus.

use eframe::egui::{
    Align2, Color32, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

use super::pascraft_theme as theme;

const DIM: Color32 = Color32::from_rgb(120, 128, 136);
const BLUE: Color32 = Color32::from_rgb(86, 178, 224);
const GREEN: Color32 = Color32::from_rgb(120, 200, 120);
const YELLOW: Color32 = Color32::from_rgb(235, 195, 90);
const RED: Color32 = Color32::from_rgb(232, 110, 100);

const DARK_INK: Color32 = Color32::from_rgb(70, 78, 88);

/// O traço principal, visível no fundo do tema.
fn ink() -> Color32 {
    if theme::is_dark() { Color32::from_rgb(200, 205, 210) } else { DARK_INK }
}

struct Pen<'a> {
    painter: &'a Painter,
    origin: Pos2,
    scale: f32,
    /// O traço principal e o fundo.
    ink: Color32,
    back: Color32,
}

impl Pen<'_> {
    fn new(painter: &Painter, rect: Rect) -> Pen<'_> {
        let side = rect.width().min(rect.height());
        let origin = rect.center() - vec2(side, side) / 2.0;
        Pen { painter, origin, scale: side / 16.0, ink: ink(), back: theme::field() }
    }

    fn at(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.origin.x + x * self.scale, self.origin.y + y * self.scale)
    }

    fn stroke(&self, color: Color32) -> Stroke {
        Stroke::new((1.2 * self.scale).max(1.0), color)
    }

    fn area(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_max(self.at(x, y), self.at(x + w, y + h))
    }

    fn frame(&self, x: f32, y: f32, w: f32, h: f32, color: Color32) {
        self.painter.rect_stroke(
            self.area(x, y, w, h),
            self.scale,
            self.stroke(color),
            StrokeKind::Middle,
        );
    }

    fn fill(&self, x: f32, y: f32, w: f32, h: f32, color: Color32) {
        self.painter.rect_filled(self.area(x, y, w, h), 0.5 * self.scale, color);
    }

    fn line(&self, points: &[(f32, f32)], color: Color32) {
        let points = points.iter().map(|p| self.at(p.0, p.1)).collect();
        self.painter.add(Shape::line(points, self.stroke(color)));
    }

    fn solid(&self, points: &[(f32, f32)], color: Color32) {
        let points = points.iter().map(|p| self.at(p.0, p.1)).collect();
        self.painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
    }

    fn circle(&self, x: f32, y: f32, r: f32, color: Color32) {
        self.painter.circle_stroke(self.at(x, y), r * self.scale, self.stroke(color));
    }

    fn dot(&self, x: f32, y: f32, r: f32, color: Color32) {
        self.painter.circle_filled(self.at(x, y), r * self.scale, color);
    }

    fn text(&self, x: f32, y: f32, size: f32, text: &str, color: Color32) {
        let font = FontId::proportional(size * self.scale);
        self.painter.text(self.at(x, y), Align2::CENTER_CENTER, text, font, color);
    }

    // ---- partes que se repetem ----

    fn field(&self) {
        self.frame(1.0, 4.0, 14.0, 8.0, self.ink);
    }

    fn window(&self) {
        self.frame(1.0, 2.0, 14.0, 12.0, self.ink);
        self.fill(1.0, 2.0, 14.0, 3.0, BLUE);
    }

    fn check(&self, x: f32, y: f32) {
        self.line(&[(x, y + 2.0), (x + 1.7, y + 4.0), (x + 5.0, y)], GREEN);
    }

    fn arrow_down(&self, x: f32, y: f32) {
        self.solid(&[(x, y), (x + 4.0, y), (x + 2.0, y + 2.6)], BLUE);
    }

    fn arrow_up(&self, x: f32, y: f32) {
        self.solid(&[(x, y + 2.6), (x + 2.0, y), (x + 4.0, y + 2.6)], BLUE);
    }

    fn rows(&self, x: f32, w: f32) {
        for y in [5.0, 8.0, 11.0] {
            self.line(&[(x, y), (x + w, y)], DIM);
        }
    }

    fn list(&self) {
        self.frame(2.0, 2.0, 12.0, 12.0, self.ink);
        self.fill(3.0, 6.7, 10.0, 2.6, BLUE);
        self.rows(4.0, 7.0);
    }

    fn combo(&self) {
        self.field();
        self.line(&[(10.0, 4.0), (10.0, 12.0)], self.ink);
        self.arrow_down(10.6, 6.9);
    }

    fn grid(&self) {
        self.frame(1.0, 2.0, 14.0, 12.0, self.ink);
        self.fill(1.0, 2.0, 14.0, 3.5, BLUE);
        for y in [5.5, 9.7] {
            self.line(&[(1.0, y), (15.0, y)], DIM);
        }
        for x in [5.7, 10.3] {
            self.line(&[(x, 2.0), (x, 14.0)], DIM);
        }
    }

    fn tree(&self) {
        self.line(&[(3.5, 4.0), (3.5, 13.0), (8.0, 13.0)], DIM);
        self.line(&[(3.5, 8.5), (8.0, 8.5)], DIM);
        self.fill(2.0, 2.0, 5.0, 3.0, YELLOW);
        self.fill(8.0, 7.0, 6.0, 3.0, BLUE);
        self.fill(8.0, 11.5, 6.0, 3.0, BLUE);
    }

    fn folder(&self) {
        self.fill(1.5, 3.0, 6.0, 3.0, YELLOW);
        self.fill(1.5, 4.5, 13.0, 9.0, YELLOW);
    }

    fn page(&self) {
        self.line(
            &[(3.0, 1.5), (10.0, 1.5), (13.0, 4.5), (13.0, 14.5), (3.0, 14.5), (3.0, 1.5)],
            self.ink,
        );
        self.line(&[(10.0, 1.5), (10.0, 4.5), (13.0, 4.5)], self.ink);
    }

    fn disk(&self, x: f32, y: f32, size: f32, color: Color32) {
        self.fill(x, y, size, size, color);
        let k = size / 11.0;
        let hole = Color32::from_rgb(36, 40, 46);
        self.fill(x + 2.5 * k, y, 6.0 * k, 4.0 * k, hole);
        self.fill(x + 2.0 * k, y + 6.0 * k, 7.0 * k, 5.0 * k, self.ink);
    }

    fn picture(&self) {
        self.frame(1.0, 2.0, 14.0, 12.0, self.ink);
        self.dot(5.0, 5.8, 1.5, YELLOW);
        self.solid(&[(2.0, 13.0), (6.0, 8.0), (10.0, 13.0)], GREEN);
        self.solid(&[(7.5, 13.0), (11.0, 6.5), (14.0, 13.0)], BLUE);
    }

    fn calendar(&self) {
        self.frame(2.0, 3.0, 12.0, 11.0, self.ink);
        self.fill(2.0, 3.0, 12.0, 3.0, RED);
        self.line(&[(5.0, 1.5), (5.0, 4.0)], self.ink);
        self.line(&[(11.0, 1.5), (11.0, 4.0)], self.ink);
        for (x, y) in [(5.0, 8.5), (8.0, 8.5), (11.0, 8.5), (5.0, 11.5), (8.0, 11.5)] {
            self.dot(x, y, 0.9, DIM);
        }
    }

    fn clock(&self, color: Color32) {
        self.circle(8.0, 8.0, 6.2, self.ink);
        self.line(&[(8.0, 4.2), (8.0, 8.0), (10.8, 9.6)], color);
    }

    fn colors(&self, x: f32, y: f32) {
        for (i, color) in [RED, YELLOW, GREEN, BLUE].into_iter().enumerate() {
            let (column, row) = ((i % 2) as f32, (i / 2) as f32);
            self.fill(x + column * 3.0, y + row * 3.0, 2.6, 2.6, color);
        }
    }

    fn tabs(&self) {
        self.frame(1.0, 5.0, 14.0, 9.0, self.ink);
        self.fill(1.0, 2.0, 5.0, 3.0, BLUE);
        self.frame(6.5, 2.5, 4.0, 2.5, DIM);
    }

    fn magnifier(&self) {
        self.circle(7.0, 7.0, 4.2, self.ink);
        self.line(&[(10.0, 10.0), (14.0, 14.0)], YELLOW);
    }

    fn bolt(&self, x: f32, y: f32) {
        self.solid(&[(x + 3.0, y), (x, y + 4.4), (x + 2.6, y + 4.4)], YELLOW);
        self.solid(&[(x + 1.8, y + 3.2), (x + 4.6, y + 3.2), (x + 1.4, y + 8.0)], YELLOW);
    }

    fn gear(&self, x: f32, y: f32) {
        self.circle(x, y, 2.4, self.ink);
        for (dx, dy) in [(0.0, 1.0), (1.0, 0.0), (0.7, 0.7), (0.7, -0.7)] {
            self.line(&[(x + dx * 2.6, y + dy * 2.6), (x + dx * 4.2, y + dy * 4.2)], self.ink);
            self.line(&[(x - dx * 2.6, y - dy * 2.6), (x - dx * 4.2, y - dy * 4.2)], self.ink);
        }
    }

    fn barrel(&self, x: f32, y: f32, w: f32, h: f32) {
        self.fill(x, y, w, h, YELLOW);
        for part in [0.33, 0.66] {
            let line = Color32::from_rgb(120, 95, 30);
            self.line(&[(x, y + h * part), (x + w, y + h * part)], line);
        }
    }
}

/// Os componentes da LCL e os nossos de banco que têm um desenho aqui.
pub const COMPONENTS: &[&str] = &[
    "TMainMenu", "TPopupMenu", "TBitBtn", "TSpeedButton", "TButton", "TLabel", "TEdit", "TMemo",
    "TToggleBox", "TCheckBox", "TRadioButton", "TListBox", "TComboBox", "TScrollBar", "TGroupBox",
    "TStaticText", "TRadioGroup", "TCheckGroup", "TPanel", "TImage", "TShape", "TBevel",
    "TPaintBox", "TNotebook", "TLabeledEdit", "TSplitter", "TTrayIcon", "TControlBar",
    "TFlowPanel", "TTimer", "TIdleTimer", "TTrackBar", "TProgressBar", "TTreeView", "TListView",
    "TStatusBar", "TToolBar", "TCoolBar", "TUpDown", "TPageControl", "TTabControl",
    "THeaderControl", "TMaskEdit", "TCheckListBox", "TScrollBox", "TApplicationProperties",
    "TStringGrid", "TDrawGrid", "TImageList", "TOpenDialog", "TSaveDialog",
    "TSelectDirectoryDialog", "TColorDialog", "TFontDialog", "TFindDialog", "TReplaceDialog",
    "TTaskDialog", "TColorButton", "TSpinEdit", "TFloatSpinEdit", "TArrow", "TCalendar",
    "TPairSplitter", "TOpenPictureDialog", "TSavePictureDialog", "TCalendarDialog",
    "TCalculatorDialog", "TDBNavigator", "TDBText", "TDBEdit", "TDBMemo", "TDBImage", "TDBListBox",
    "TDBLookupListBox", "TDBComboBox", "TDBLookupComboBox", "TDBCheckBox", "TDBRadioGroup",
    "TDBCalendar", "TDBGroupBox", "TDBDateEdit", "TDBGrid", "TEditButton", "TFileNameEdit",
    "TDirectoryEdit", "TDateEdit", "TTimeEdit", "TCalcEdit", "TActionList", "TFileListBox",
    "TFilterComboBox", "TComboBoxEx", "TCheckComboBox", "TColorBox", "TColorListBox",
    "TValueListEditor", "TButtonPanel", "TLazComponentQueue", "THTMLHelpDatabase",
    "THTMLBrowserHelpViewer", "TPopupNotifier", "TAsyncProcess", "TShellTreeView",
    "TShellListView", "TXMLPropStorage", "TIniPropStorage", "TJSONPropStorage", "TDataSource",
    "TMenuItem", "TTabSheet", "TToolButton", "TAction", "TCDConnection", "TCDQuery", "TCDMemTable",
    "TCDScript", "TCDTable", "TCDMonitor", "TCDDataSource",
];

/// O ícone de um componente, pelo nome da classe. Falso se ele não tem um desenho próprio.
pub fn component(painter: &Painter, rect: Rect, class: &str) -> bool {
    component_with(Pen::new(painter, rect), class)
}

/// O mesmo ícone, com as cores para um fundo branco em qualquer tema.
pub fn component_on_white(painter: &Painter, rect: Rect, class: &str) -> bool {
    let pen = Pen { ink: DARK_INK, back: Color32::WHITE, ..Pen::new(painter, rect) };
    component_with(pen, class)
}

fn component_with(pen: Pen, class: &str) -> bool {
    let name = class.strip_prefix('T').unwrap_or(class);
    let name = name.strip_prefix("LMX").unwrap_or(name);
    // Os ligados a banco de dados são os mesmos controles com uma marca
    let base = name.strip_prefix("DB").unwrap_or(name);
    let known = draw(&pen, base);
    if !known {
        let letter: String = name.chars().take(1).collect();
        pen.frame(2.0, 2.0, 12.0, 12.0, BLUE);
        pen.text(8.0, 8.0, 10.0, &letter, pen.ink);
    }
    if base.len() < name.len() {
        pen.barrel(10.5, 9.5, 5.0, 6.0);
    }
    known
}

fn draw(p: &Pen, name: &str) -> bool {
    match name {
        "Form" => p.window(),
        // Standard
        "MainMenu" => {
            p.window();
            p.fill(3.0, 7.0, 6.0, 5.5, DIM);
            p.line(&[(4.0, 8.8), (8.0, 8.8)], p.ink);
            p.line(&[(4.0, 10.8), (8.0, 10.8)], p.ink);
        }
        "PopupMenu" => {
            p.frame(5.0, 5.0, 10.0, 9.5, p.ink);
            p.fill(6.0, 6.2, 8.0, 2.4, BLUE);
            p.line(&[(7.0, 10.3), (13.0, 10.3)], DIM);
            p.line(&[(7.0, 12.4), (13.0, 12.4)], DIM);
            p.solid(&[(1.0, 1.0), (1.0, 8.5), (6.0, 5.5)], p.ink);
        }
        "MenuItem" => {
            p.fill(1.0, 5.5, 14.0, 5.0, BLUE);
            p.line(&[(3.0, 8.0), (10.0, 8.0)], p.ink);
        }
        "Button" => {
            p.frame(1.0, 4.0, 14.0, 8.0, p.ink);
            p.fill(4.0, 7.2, 8.0, 1.6, BLUE);
        }
        "Label" => p.text(8.0, 8.0, 15.0, "A", BLUE),
        "Edit" => {
            p.field();
            p.line(&[(4.0, 5.8), (4.0, 10.2)], BLUE);
        }
        "Memo" => {
            p.frame(2.0, 2.0, 12.0, 12.0, p.ink);
            p.rows(4.0, 7.0);
            p.line(&[(4.0, 3.8), (4.0, 6.2)], BLUE);
        }
        "ToggleBox" => {
            p.fill(1.0, 4.0, 14.0, 8.0, BLUE);
            p.line(&[(4.0, 8.0), (12.0, 8.0)], p.ink);
        }
        "CheckBox" => {
            p.frame(3.0, 3.0, 10.0, 10.0, p.ink);
            p.check(5.5, 5.8);
        }
        "RadioButton" => {
            p.circle(8.0, 8.0, 5.5, p.ink);
            p.dot(8.0, 8.0, 2.6, GREEN);
        }
        "ListBox" | "LookupListBox" => p.list(),
        "ComboBox" | "LookupComboBox" => p.combo(),
        "ScrollBar" => {
            p.frame(1.0, 5.0, 14.0, 6.0, p.ink);
            p.fill(5.0, 6.2, 5.0, 3.6, BLUE);
        }
        "GroupBox" => {
            p.line(&[(2.5, 4.0), (1.0, 4.0), (1.0, 14.0), (15.0, 14.0), (15.0, 4.0), (9.0, 4.0)], p.ink);
            p.fill(3.5, 3.0, 4.5, 2.0, BLUE);
        }
        "RadioGroup" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            p.circle(5.0, 5.8, 1.6, GREEN);
            p.circle(5.0, 10.4, 1.6, DIM);
            p.line(&[(8.0, 5.8), (13.0, 5.8)], DIM);
            p.line(&[(8.0, 10.4), (13.0, 10.4)], DIM);
        }
        "CheckGroup" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            p.fill(3.5, 4.4, 2.8, 2.8, GREEN);
            p.frame(3.5, 9.0, 2.8, 2.8, DIM);
            p.line(&[(8.0, 5.8), (13.0, 5.8)], DIM);
            p.line(&[(8.0, 10.4), (13.0, 10.4)], DIM);
        }
        "Panel" => {
            p.fill(1.0, 3.0, 14.0, 10.0, DIM);
            p.frame(1.0, 3.0, 14.0, 10.0, p.ink);
        }
        "ActionList" => {
            p.frame(1.0, 2.0, 10.0, 12.0, p.ink);
            p.rows(3.0, 5.0);
            p.bolt(10.0, 6.5);
        }
        "Action" => p.bolt(5.5, 4.0),

        // Additional
        "BitBtn" => {
            p.frame(1.0, 4.0, 14.0, 8.0, p.ink);
            p.check(3.0, 6.0);
            p.line(&[(9.5, 8.0), (13.0, 8.0)], DIM);
        }
        "SpeedButton" | "ToolButton" => {
            p.frame(2.0, 2.0, 12.0, 12.0, DIM);
            p.bolt(5.5, 4.0);
        }
        "StaticText" | "Text" => {
            p.frame(1.0, 3.0, 14.0, 10.0, DIM);
            p.text(8.0, 8.0, 10.0, "A", BLUE);
        }
        "Image" => p.picture(),
        "Shape" => {
            p.circle(6.0, 6.0, 4.5, BLUE);
            p.frame(7.0, 7.0, 7.5, 7.5, YELLOW);
        }
        "Bevel" => {
            p.line(&[(1.5, 14.0), (1.5, 2.0), (14.5, 2.0)], p.ink);
            p.line(&[(14.5, 2.0), (14.5, 14.0), (1.5, 14.0)], DIM);
        }
        "PaintBox" => {
            p.frame(1.0, 2.0, 11.0, 12.0, p.ink);
            p.line(&[(14.5, 3.0), (7.5, 9.5)], YELLOW);
            p.dot(6.5, 10.5, 1.7, RED);
        }
        "Notebook" => {
            p.frame(4.0, 2.0, 11.0, 10.0, DIM);
            p.frame(1.0, 4.5, 11.0, 10.0, p.ink);
        }
        "LabeledEdit" => {
            p.fill(1.0, 2.0, 7.0, 2.0, BLUE);
            p.frame(1.0, 6.5, 14.0, 7.5, p.ink);
        }
        "Splitter" | "PairSplitter" | "PairSplitterSide" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            p.fill(7.0, 2.0, 2.0, 12.0, BLUE);
            if name != "Splitter" {
                p.line(&[(3.0, 8.0), (5.0, 8.0)], DIM);
                p.line(&[(11.0, 8.0), (13.0, 8.0)], DIM);
            }
        }
        "TrayIcon" => {
            p.fill(1.0, 10.0, 14.0, 4.0, DIM);
            p.dot(12.0, 12.0, 1.4, YELLOW);
            p.line(&[(12.0, 2.0), (12.0, 7.0)], BLUE);
            p.arrow_down(10.0, 6.0);
        }
        "ControlBar" | "CoolBar" | "ToolBar" => {
            p.frame(1.0, 3.0, 14.0, 10.0, p.ink);
            p.fill(4.0, 5.0, 2.6, 2.6, BLUE);
            p.fill(7.6, 5.0, 2.6, 2.6, GREEN);
            p.fill(11.2, 5.0, 2.6, 2.6, YELLOW);
            if name == "ToolBar" {
                p.line(&[(2.6, 10.4), (13.4, 10.4)], DIM);
            } else {
                p.line(&[(1.0, 8.6), (15.0, 8.6)], DIM);
                p.fill(4.0, 9.8, 6.0, 1.8, BLUE);
            }
        }
        "FlowPanel" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            for (x, y) in [(3.0, 4.0), (7.0, 4.0), (11.0, 4.0), (3.0, 9.0), (7.0, 9.0)] {
                p.fill(x, y, 2.6, 3.0, BLUE);
            }
        }
        "MaskEdit" => {
            p.field();
            p.text(8.0, 8.2, 7.0, "#/#", BLUE);
        }
        "CheckListBox" => {
            p.frame(2.0, 1.5, 12.0, 13.0, p.ink);
            for (y, color) in [(4.0, GREEN), (8.0, GREEN), (12.0, DIM)] {
                p.fill(4.0, y - 1.0, 2.0, 2.0, color);
                p.line(&[(7.5, y), (12.0, y)], DIM);
            }
        }
        "ScrollBox" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            p.line(&[(11.5, 2.0), (11.5, 14.0)], DIM);
            p.fill(12.3, 4.0, 1.8, 4.0, BLUE);
        }
        "ApplicationProperties" => {
            p.window();
            p.gear(8.0, 9.8);
        }
        "StringGrid" => p.grid(),
        "DrawGrid" => {
            p.grid();
            p.fill(6.3, 6.3, 3.4, 2.8, YELLOW);
        }
        "Grid" => p.grid(),
        "ColorBox" => {
            p.combo();
            p.fill(2.6, 5.7, 5.8, 4.6, RED);
        }
        "ColorListBox" => {
            p.frame(2.0, 2.0, 12.0, 12.0, p.ink);
            for (y, color) in [(4.0, RED), (7.0, GREEN), (10.0, BLUE)] {
                p.fill(3.8, y, 3.0, 2.2, color);
                p.line(&[(8.0, y + 1.1), (12.0, y + 1.1)], DIM);
            }
        }
        "ValueListEditor" => {
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            p.line(&[(7.0, 2.0), (7.0, 14.0)], DIM);
            for y in [5.0, 8.0, 11.0] {
                p.line(&[(2.8, y), (5.4, y)], BLUE);
                p.line(&[(8.8, y), (13.0, y)], DIM);
            }
        }

        // System
        "Timer" => p.clock(BLUE),
        "IdleTimer" => p.clock(YELLOW),
        "LazComponentQueue" => {
            for x in [1.0, 6.0, 11.0] {
                p.frame(x, 6.0, 4.0, 4.0, BLUE);
            }
        }
        "HTMLHelpDatabase" | "HTMLBrowserHelpViewer" => {
            p.page();
            p.text(8.0, 9.0, 9.0, "?", if name == "HTMLHelpDatabase" { YELLOW } else { BLUE });
        }
        "AsyncProcess" => {
            p.window();
            p.line(&[(3.5, 7.5), (6.0, 9.5), (3.5, 11.5)], GREEN);
            p.line(&[(7.5, 11.5), (12.0, 11.5)], p.ink);
        }

        // Common Controls
        "TrackBar" => {
            p.line(&[(1.5, 8.0), (14.5, 8.0)], p.ink);
            p.fill(5.5, 4.5, 3.0, 7.0, BLUE);
        }
        "ProgressBar" => {
            p.frame(1.0, 5.0, 14.0, 6.0, p.ink);
            p.fill(2.0, 6.0, 7.5, 4.0, GREEN);
        }
        "TreeView" => p.tree(),
        "ShellTreeView" => {
            p.tree();
            p.fill(8.0, 7.0, 6.0, 3.0, YELLOW);
            p.fill(8.0, 11.5, 6.0, 3.0, YELLOW);
        }
        "ListView" | "ShellListView" => {
            let color = if name == "ListView" { BLUE } else { YELLOW };
            p.frame(1.0, 2.0, 14.0, 12.0, p.ink);
            for (x, y) in [(3.0, 4.0), (9.0, 4.0), (3.0, 9.0), (9.0, 9.0)] {
                p.fill(x, y, 4.0, 2.4, color);
                p.line(&[(x, y + 3.6), (x + 4.0, y + 3.6)], DIM);
            }
        }
        "StatusBar" => {
            p.frame(1.0, 2.0, 14.0, 12.0, DIM);
            p.fill(1.0, 10.5, 14.0, 3.5, BLUE);
        }
        "UpDown" => {
            p.frame(4.0, 1.5, 8.0, 13.0, p.ink);
            p.line(&[(4.0, 8.0), (12.0, 8.0)], DIM);
            p.arrow_up(6.0, 3.6);
            p.arrow_down(6.0, 9.8);
        }
        "PageControl" | "TabControl" => p.tabs(),
        "TabSheet" => {
            p.frame(1.0, 5.0, 14.0, 9.0, DIM);
            p.fill(1.0, 2.0, 6.0, 3.0, BLUE);
        }
        "HeaderControl" => {
            p.fill(1.0, 5.0, 14.0, 5.0, DIM);
            p.line(&[(6.0, 5.0), (6.0, 10.0)], p.ink);
            p.line(&[(11.0, 5.0), (11.0, 10.0)], p.ink);
        }
        "ImageList" => {
            p.frame(4.5, 1.5, 10.0, 9.0, DIM);
            p.frame(1.0, 5.0, 10.0, 9.0, p.ink);
            p.solid(&[(2.0, 13.0), (5.5, 8.0), (9.5, 13.0)], GREEN);
        }
        "PopupNotifier" => {
            p.frame(1.0, 2.0, 14.0, 9.0, p.ink);
            p.solid(&[(9.0, 11.0), (12.5, 11.0), (12.5, 14.5)], p.ink);
            p.text(8.0, 6.5, 8.0, "!", YELLOW);
        }

        // Dialogs
        "OpenDialog" => p.folder(),
        "SelectDirectoryDialog" => {
            p.folder();
            p.check(5.5, 7.0);
        }
        "SaveDialog" => p.disk(2.5, 2.5, 11.0, BLUE),
        "OpenPictureDialog" => {
            p.folder();
            p.solid(&[(5.0, 12.5), (9.0, 7.0), (13.0, 12.5)], GREEN);
        }
        "SavePictureDialog" => {
            p.disk(1.5, 1.5, 10.0, BLUE);
            p.solid(&[(7.0, 15.0), (11.0, 9.0), (15.0, 15.0)], GREEN);
        }
        "ColorDialog" => {
            p.window();
            p.colors(5.2, 6.8);
        }
        "FontDialog" => {
            p.window();
            p.text(8.0, 9.8, 9.0, "A", p.ink);
        }
        "FindDialog" => p.magnifier(),
        "ReplaceDialog" => {
            p.magnifier();
            p.line(&[(4.8, 7.0), (9.2, 7.0)], GREEN);
        }
        "TaskDialog" => {
            p.window();
            p.dot(4.5, 8.5, 1.5, YELLOW);
            p.line(&[(7.5, 8.0), (13.0, 8.0)], DIM);
            p.fill(8.0, 10.6, 5.0, 2.0, BLUE);
        }
        "CalendarDialog" | "Calendar" => p.calendar(),
        "CalculatorDialog" => {
            p.frame(3.0, 1.5, 10.0, 13.0, p.ink);
            p.fill(4.6, 3.2, 6.8, 2.6, GREEN);
            for (x, y) in [(5.5, 8.5), (8.0, 8.5), (10.5, 8.5), (5.5, 11.8), (8.0, 11.8), (10.5, 11.8)]
            {
                p.dot(x, y, 0.9, p.ink);
            }
        }

        // Misc
        "ColorButton" => {
            p.frame(1.0, 4.0, 14.0, 8.0, p.ink);
            p.fill(3.0, 6.0, 10.0, 4.0, RED);
        }
        "SpinEdit" | "FloatSpinEdit" => {
            p.field();
            p.text(5.2, 8.2, 6.5, if name == "SpinEdit" { "1" } else { ".5" }, p.ink);
            p.line(&[(9.5, 4.0), (9.5, 12.0)], p.ink);
            p.arrow_up(10.3, 4.9);
            p.arrow_down(10.3, 8.6);
        }
        "Arrow" => {
            p.solid(&[(8.0, 2.5), (14.0, 8.0), (8.0, 13.5)], BLUE);
            p.fill(2.0, 6.0, 6.0, 4.0, BLUE);
        }
        "EditButton" | "FileNameEdit" | "DirectoryEdit" | "DateEdit" | "TimeEdit" | "CalcEdit" => {
            p.field();
            let color = match name {
                "FileNameEdit" | "DirectoryEdit" => YELLOW,
                "DateEdit" => RED,
                "TimeEdit" => BLUE,
                "CalcEdit" => GREEN,
                _ => DIM,
            };
            p.fill(9.8, 5.0, 4.2, 6.0, color);
            p.line(&[(3.0, 8.0), (7.5, 8.0)], if name == "FileNameEdit" { p.ink } else { DIM });
        }
        "FileListBox" => {
            p.frame(2.0, 1.5, 12.0, 13.0, p.ink);
            for y in [3.5, 7.0, 10.5] {
                p.fill(4.0, y, 2.4, 2.4, YELLOW);
                p.line(&[(7.8, y + 1.2), (12.0, y + 1.2)], DIM);
            }
        }
        "FilterComboBox" => {
            p.combo();
            p.solid(&[(2.5, 5.8), (8.5, 5.8), (5.5, 9.0)], YELLOW);
            p.line(&[(5.5, 8.0), (5.5, 10.8)], YELLOW);
        }
        "ComboBoxEx" => {
            p.combo();
            p.fill(3.0, 6.3, 3.4, 3.4, GREEN);
        }
        "CheckComboBox" => {
            p.combo();
            p.check(3.0, 6.0);
        }
        "ButtonPanel" => {
            p.frame(1.0, 2.0, 14.0, 12.0, DIM);
            p.fill(4.0, 10.0, 4.4, 2.6, GREEN);
            p.fill(9.4, 10.0, 4.4, 2.6, RED);
        }
        "XMLPropStorage" | "IniPropStorage" | "JSONPropStorage" => {
            p.page();
            let text = match name {
                "XMLPropStorage" => "<>",
                "IniPropStorage" => "[ ]",
                _ => "{ }",
            };
            p.text(8.0, 9.2, 7.5, text, YELLOW);
        }

        // Banco de dados
        "Navigator" => {
            p.frame(1.0, 4.0, 14.0, 8.0, p.ink);
            p.solid(&[(6.5, 5.8), (6.5, 10.2), (3.0, 8.0)], BLUE);
            p.solid(&[(8.5, 5.8), (8.5, 10.2), (12.0, 8.0)], BLUE);
        }
        "DataSource" | "CDDataSource" => {
            p.barrel(2.0, 2.0, 7.5, 12.0);
            p.line(&[(9.5, 8.0), (14.5, 8.0)], BLUE);
            p.solid(&[(12.0, 5.5), (15.0, 8.0), (12.0, 10.5)], BLUE);
        }
        // Uma tomada ligada ao banco
        "CDConnection" => {
            p.barrel(1.0, 2.0, 7.0, 12.0);
            p.line(&[(8.0, 8.0), (10.0, 8.0)], GREEN);
            p.fill(10.0, 5.0, 2.8, 6.0, GREEN);
            p.line(&[(12.8, 6.5), (15.2, 6.5)], GREEN);
            p.line(&[(12.8, 9.5), (15.2, 9.5)], GREEN);
        }
        // Uma lupa sobre o banco
        "CDQuery" => {
            p.barrel(1.0, 2.0, 7.0, 12.0);
            p.dot(10.0, 7.5, 4.4, p.back);
            p.circle(10.0, 7.5, 3.2, BLUE);
            p.line(&[(12.3, 9.8), (15.0, 13.5)], BLUE);
        }
        // Uma tabela dentro de um chip de memória
        "CDMemTable" => {
            for y in [5.0, 8.0, 11.0] {
                p.line(&[(0.8, y), (3.0, y)], p.ink);
                p.line(&[(13.0, y), (15.2, y)], p.ink);
            }
            p.fill(3.0, 2.5, 10.0, 3.2, BLUE);
            p.frame(3.0, 2.5, 10.0, 11.0, p.ink);
            p.line(&[(3.0, 9.6), (13.0, 9.6)], p.ink);
            p.line(&[(8.0, 5.7), (8.0, 13.5)], p.ink);
        }
        // Uma tabela que vem do banco
        "CDTable" => {
            p.barrel(1.0, 1.0, 6.5, 9.0);
            p.fill(5.0, 5.0, 10.0, 9.5, p.back);
            p.fill(5.5, 5.5, 9.5, 3.0, BLUE);
            p.frame(5.5, 5.5, 9.5, 9.0, p.ink);
            p.line(&[(5.5, 11.5), (15.0, 11.5)], p.ink);
            p.line(&[(10.2, 8.5), (10.2, 14.5)], p.ink);
        }
        // O banco e os batimentos dele em uma tela
        "CDMonitor" => {
            p.barrel(1.0, 1.0, 6.5, 9.0);
            p.fill(3.5, 5.0, 12.0, 9.5, p.back);
            p.frame(4.0, 5.5, 11.0, 8.5, p.ink);
            p.line(&[(5.0, 10.0), (7.0, 10.0), (8.5, 7.3), (10.5, 12.3), (12.0, 10.0), (14.0, 10.0)], GREEN);
        }
        // Uma folha com vários comandos, e o sinal de executar
        "CDScript" => {
            p.frame(1.5, 1.5, 9.5, 13.0, p.ink);
            for y in [4.5, 7.5, 10.5] {
                p.line(&[(3.5, y), (8.5, y)], BLUE);
            }
            p.dot(11.5, 11.0, 4.2, p.back);
            p.solid(&[(9.5, 7.8), (15.0, 11.0), (9.5, 14.2)], GREEN);
        }
        _ => return false,
    }
    true
}

/// O símbolo do PasCraft: o Triângulo de Pascal. O mesmo de `imagens/logo/simbolo.svg`.
pub fn logo(painter: &Painter, rect: Rect) {
    let p = Pen::new(painter, rect);
    let top = Color32::from_rgb(92, 196, 248);
    let middle = Color32::from_rgb(57, 165, 236);
    let base = Color32::from_rgb(33, 128, 210);
    let two = Color32::from_rgb(248, 183, 62);
    let blocks = [
        (6.0, 0.0, top),
        (3.0, 6.0, middle),
        (9.0, 6.0, middle),
        (0.0, 12.0, base),
        (6.0, 12.0, two),
        (12.0, 12.0, base),
    ];
    for (x, y, color) in blocks {
        painter.rect_filled(p.area(x, y, 4.0, 4.0), 0.94 * p.scale, color);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tool {
    New,
    Open,
    Save,
    SaveAll,
    Compile,
    Run,
    Debug,
    Stop,
    Pause,
    StepOver,
    StepInto,
    StepOut,
    Packages,
    Options,
    Split,
    ExpandAll,
    CollapseAll,
    Group,
    Project,
    AddProject,
    RemoveProject,
    CompileAll,
    Platform,
    Folder,
    Unit,
    Form,
    DataModule,
    Program,
    SyncEdit,
}

pub fn tool(painter: &Painter, rect: Rect, tool: Tool) {
    let p = Pen::new(painter, rect);
    match tool {
        Tool::New => {
            p.page();
            p.line(&[(8.0, 6.5), (8.0, 12.5)], GREEN);
            p.line(&[(5.0, 9.5), (11.0, 9.5)], GREEN);
        }
        Tool::Split => {
            p.frame(1.5, 2.5, 13.0, 11.0, ink());
            p.line(&[(8.0, 2.5), (8.0, 13.5)], ink());
        }
        Tool::Open | Tool::Folder => p.folder(),
        Tool::ExpandAll | Tool::CollapseAll => {
            // Os sinais das árvores, um atrás do outro
            p.line(&[(5.0, 4.0), (5.0, 1.8), (14.2, 1.8), (14.2, 11.0), (12.0, 11.0)], DIM);
            p.frame(1.8, 4.6, 9.6, 9.6, ink());
            p.line(&[(4.0, 9.4), (9.2, 9.4)], BLUE);
            if tool == Tool::ExpandAll {
                p.line(&[(6.6, 6.8), (6.6, 12.0)], BLUE);
            }
        }
        Tool::Group => {
            p.line(&[(4.5, 3.5), (4.5, 1.5), (14.5, 1.5), (14.5, 10.0), (12.5, 10.0)], DIM);
            p.frame(1.5, 4.0, 11.0, 10.0, ink());
            p.fill(1.5, 4.0, 11.0, 2.8, BLUE);
        }
        Tool::Project => p.window(),
        Tool::Unit => {
            p.page();
            for y in [7.0, 9.5, 12.0] {
                p.line(&[(5.0, y), (11.0, y)], BLUE);
            }
        }
        // Uma unit com uma janela na frente
        Tool::Form => {
            p.page();
            p.fill(5.0, 6.0, 11.0, 9.5, p.back);
            p.fill(5.5, 6.5, 10.0, 8.5, theme::background());
            p.fill(5.5, 6.5, 10.0, 2.8, GREEN);
            p.frame(5.5, 6.5, 10.0, 8.5, p.ink);
        }
        // Uma unit com um banco de dados na frente
        Tool::DataModule => {
            p.page();
            p.fill(5.0, 6.0, 11.0, 9.5, p.back);
            p.fill(6.0, 8.0, 9.0, 6.0, BLUE);
            p.frame(6.0, 8.0, 9.0, 6.0, p.ink);
            p.line(&[(6.0, 11.0), (15.0, 11.0)], p.ink);
        }
        Tool::Program => {
            p.page();
            p.solid(&[(5.5, 6.5), (11.5, 10.0), (5.5, 13.5)], GREEN);
        }
        Tool::SyncEdit => {
            p.frame(1.0, 1.0, 14.0, 14.0, BLUE);
            p.line(&[(4.0, 12.0), (11.5, 4.5)], GREEN);
            p.line(&[(7.0, 12.0), (12.0, 7.0)], GREEN);
        }
        Tool::AddProject | Tool::RemoveProject => {
            p.frame(1.5, 2.5, 12.0, 9.5, ink());
            p.fill(1.5, 2.5, 12.0, 2.8, BLUE);
            let color = if tool == Tool::AddProject { GREEN } else { RED };
            p.line(&[(9.0, 12.5), (15.0, 12.5)], color);
            if tool == Tool::AddProject {
                p.line(&[(12.0, 9.5), (12.0, 15.5)], color);
            }
        }
        Tool::CompileAll => {
            p.line(&[(5.0, 2.0), (14.0, 2.0), (14.0, 11.0)], DIM);
            p.gear(7.0, 9.5);
        }
        Tool::Platform => {
            for (x, y) in [(2.0, 2.0), (8.5, 2.0), (2.0, 8.5), (8.5, 8.5)] {
                p.fill(x, y, 5.5, 5.5, BLUE);
            }
        }
        Tool::Save => p.disk(2.5, 2.5, 11.0, BLUE),
        Tool::SaveAll => {
            p.disk(5.5, 1.0, 9.0, DIM);
            p.disk(1.5, 5.0, 9.5, BLUE);
        }
        Tool::Compile => p.gear(8.0, 8.0),
        Tool::Run => p.solid(&[(4.0, 2.5), (13.5, 8.0), (4.0, 13.5)], GREEN),
        Tool::Debug => {
            p.solid(&[(6.5, 2.5), (14.5, 8.0), (6.5, 13.5)], GREEN);
            p.dot(3.5, 8.0, 2.8, RED);
        }
        Tool::Pause => {
            p.fill(3.5, 3.0, 3.4, 10.0, YELLOW);
            p.fill(9.1, 3.0, 3.4, 10.0, YELLOW);
        }
        Tool::StepOver => {
            p.line(&[(1.5, 8.0), (3.5, 4.0), (8.0, 2.8), (11.5, 4.5)], BLUE);
            p.solid(&[(9.0, 6.5), (14.5, 2.5), (14.0, 8.5)], BLUE);
            p.dot(7.0, 12.0, 2.2, ink());
        }
        Tool::StepInto => {
            p.line(&[(8.0, 1.0), (8.0, 5.0)], BLUE);
            p.solid(&[(4.5, 4.5), (11.5, 4.5), (8.0, 9.0)], BLUE);
            p.dot(8.0, 12.8, 2.2, ink());
        }
        Tool::StepOut => {
            p.solid(&[(4.5, 5.5), (11.5, 5.5), (8.0, 1.0)], BLUE);
            p.line(&[(8.0, 5.0), (8.0, 9.0)], BLUE);
            p.dot(8.0, 12.8, 2.2, ink());
        }
        Tool::Stop => p.fill(3.5, 3.5, 9.0, 9.0, RED),
        Tool::Options => {
            for (y, x) in [(4.0, 10.5), (8.0, 5.5), (12.0, 9.0)] {
                p.line(&[(2.0, y), (14.0, y)], DIM);
                p.dot(x, y, 1.9, BLUE);
            }
        }
        Tool::Packages => {
            p.solid(&[(8.0, 1.5), (14.0, 4.5), (8.0, 7.5), (2.0, 4.5)], YELLOW);
            p.solid(&[(2.0, 5.8), (7.4, 8.5), (7.4, 14.5), (2.0, 11.8)], BLUE);
            p.solid(&[(14.0, 5.8), (8.6, 8.5), (8.6, 14.5), (14.0, 11.8)], DIM);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, LayerId, RawInput};

    #[test]
    fn unknown_components_get_a_letter() {
        let ctx = Context::default();
        let mut output = ctx.run_ui(RawInput::default(), |ui| {
            let painter = Painter::new(ui.ctx().clone(), LayerId::background(), Rect::EVERYTHING);
            let rect = Rect::from_min_size(Pos2::ZERO, vec2(16.0, 16.0));
            assert!(component(&painter, rect, "TButton"));
            assert!(component(&painter, rect, "TDBGrid"));
            assert!(component(&painter, rect, "TCDConnection") && component(&painter, rect, "TCDQuery"));
            assert!(component(&painter, rect, "TCDMemTable"));
            assert!(component(&painter, rect, "TCDScript"));
            assert!(component(&painter, rect, "TCDTable"));
            assert!(component(&painter, rect, "TCDMonitor"));
            assert!(component(&painter, rect, "TLMXDBGrid") && component(&painter, rect, "TLMXPanel"));
            assert!(!component(&painter, rect, "TOutroPacote"));
        });
        output.textures_delta.clear();
    }
}
