//! View: o minimapa, com o arquivo em miniatura ao lado do código.

use eframe::egui::{self, Color32, Mesh, Pos2, Rect, Sense, Ui, pos2, vec2};

use super::pascraft_editor_view::{EditorMarks, code_color, state_at};
use super::pascraft_theme as theme;
use crate::controller::pascraft_workspace::Document;
use crate::model::pascraft_highlight::tokens;
use crate::model::pascraft_wrap::Rows;

/// Altura de cada linha e largura de cada letra, em pontos.
const LINE: f32 = 3.0;
const LETTER: f32 = 1.0;

/// Onde a rolagem do código está, em pontos.
pub struct Scroll {
    pub offset: f32,
    pub max: f32,
    pub height: f32,
    /// Altura de uma linha do código.
    pub row: f32,
}

fn bar(mesh: &mut Mesh, at: Pos2, size: egui::Vec2, color: Color32) {
    mesh.add_colored_rect(Rect::from_min_size(at, size), color);
}

/// Desenha e devolve a nova rolagem, se a pessoa usou o minimapa.
pub fn show(
    ui: &Ui,
    area: Rect,
    document: &mut Document,
    rows: &Rows,
    marks: &EditorMarks,
    scroll: &Scroll,
) -> Option<f32> {
    let count = document.buffer.lines().len();
    let position = if scroll.max > 0.0 { (scroll.offset / scroll.max).clamp(0.0, 1.0) } else { 0.0 };
    // Um arquivo que não cabe desliza junto com o código
    let hidden = (count as f32 * LINE - area.height()).max(0.0);
    let shift = hidden * position;
    let line_at = |y: f32| rows.line_at((y / scroll.row).max(0.0) as usize).0;
    let first = line_at(scroll.offset);
    let last = line_at(scroll.offset + scroll.height);
    let window = Rect::from_min_max(
        pos2(area.left(), area.top() + first as f32 * LINE - shift),
        pos2(area.right(), area.top() + (last + 1) as f32 * LINE - shift),
    );

    let painter = ui.painter().with_clip_rect(area);
    painter.rect_filled(area, 0.0, theme::background());
    painter.vline(area.left(), area.y_range(), egui::Stroke::new(1.0, theme::border()));

    let id = ui.make_persistent_id(("minimap", document.id));
    let response = ui.interact(area, id, Sense::click_and_drag());
    let strength = if response.hovered() || response.dragged() { 0.22 } else { 0.13 };
    painter.rect_filled(window, 0.0, theme::text().gamma_multiply(strength));

    let left = area.left() + 6.0;
    let top = |line: usize| area.top() + line as f32 * LINE - shift;
    let begin = (shift / LINE) as usize;
    let end = (((shift + area.height()) / LINE) as usize + 1).min(count);
    let mut mesh = Mesh::default();
    let wide = vec2(area.width(), LINE);
    if let Some(line) = marks.execution {
        bar(&mut mesh, pos2(area.left(), top(line)), wide, theme::execution());
    }
    let cursor = document.buffer.cursor().line;
    bar(&mut mesh, pos2(area.left(), top(cursor)), wide, theme::accent().gamma_multiply(0.4));
    if let Some((from, to)) = document.buffer.selection() {
        for line in from.line.max(begin)..=to.line.min(end.saturating_sub(1)) {
            bar(&mut mesh, pos2(area.left(), top(line)), wide, theme::selection());
        }
    }
    let columns = ((area.right() - left) / LETTER).max(0.0) as usize;
    for index in begin..end {
        let state = state_at(document, index);
        let line = &document.buffer.lines()[index];
        // Além da largura nada aparece, e a linha pode ser enorme
        let cut = line.char_indices().nth(columns).map_or(line.len(), |(byte, _)| byte);
        let line = &line[..cut];
        let (mut byte, mut column) = (0, 0);
        for (range, kind) in tokens(line, state, document.language).0 {
            column += line[byte..range.start].chars().count();
            byte = range.end;
            let color = code_color(document, index, range.start, kind).gamma_multiply(0.75);
            // Os espaços dentro de um comentário ou texto separam as palavras
            for word in line[range].split_inclusive(' ') {
                let size = word.trim_end().chars().count();
                if size > 0 {
                    let at = pos2(left + column as f32 * LETTER, top(index));
                    bar(&mut mesh, at, vec2(size as f32 * LETTER, LINE - 1.0), color);
                }
                column += word.chars().count();
            }
        }
    }
    let mark = |mesh: &mut Mesh, line: usize, x: f32, color| {
        bar(mesh, pos2(x, top(line) - 0.5), vec2(4.0, LINE + 1.0), color);
    };
    for problem in &document.problems {
        let color = theme::severity_color(problem.severity);
        mark(&mut mesh, problem.line.saturating_sub(1), area.right() - 4.0, color);
    }
    if marks.line_changes {
        for index in begin..end {
            if let Some(color) = theme::line_change(document.changes.of(index)) {
                bar(&mut mesh, pos2(area.left() + 1.0, top(index)), vec2(3.0, LINE), color);
            }
        }
    }
    for (line, _) in &marks.breakpoints {
        mark(&mut mesh, *line, area.left() + 1.0, theme::error());
    }
    painter.add(egui::Shape::mesh(mesh));

    // Fora da janela, um clique leva àquela linha; arrastar rola a partir de onde está
    let mut target = None;
    let pressed = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_pressed());
    if pressed
        && let Some(pointer) = response.interact_pointer_pos().filter(|p| !window.contains(*p))
    {
        let line = ((pointer.y - area.top() + shift) / LINE).max(0.0) as usize;
        let row = rows.first(line.min(count - 1)) as f32;
        target = Some(row * scroll.row - scroll.height / 2.0);
    } else if response.dragged() {
        let travel = (count - 1) as f32 * LINE - hidden;
        let moved = response.drag_delta().y;
        if travel > 0.0 && moved != 0.0 {
            target = Some(scroll.offset + moved / travel * scroll.max);
        }
    } else if response.hovered() {
        let wheel = ui.input(|i| i.smooth_scroll_delta().y);
        target = (wheel != 0.0).then_some(scroll.offset - wheel);
    }
    target.map(|y| y.clamp(0.0, scroll.max.max(0.0)))
}
