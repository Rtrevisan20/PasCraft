//! Grava em `imagens` os ícones que a interface desenha, em SVG.
//! Uso: cargo run --example pascraft_export_icons

use std::fmt::Write;
use std::path::Path;

use eframe::egui::{self, Color32, Painter, Rect, Shape, pos2, vec2};
use pascraft::view::pascraft_icons::{self as icons, COMPONENTS, Tool};

const SIZE: f32 = 160.0;

fn paint(name: &str, color: Color32) -> String {
    if color == Color32::TRANSPARENT {
        return format!(" {name}=\"none\"");
    }
    let [r, g, b, _] = color.to_array();
    format!(" {name}=\"#{r:02x}{g:02x}{b:02x}\"")
}

fn stroke(stroke: &egui::Stroke) -> String {
    if stroke.width == 0.0 {
        return String::new();
    }
    let color = paint("stroke", stroke.color);
    format!("{color} stroke-width=\"{}\" stroke-linejoin=\"round\"", stroke.width)
}

fn svg(shape: &Shape, out: &mut String) {
    match shape {
        Shape::Vec(list) => list.iter().for_each(|s| svg(s, out)),
        Shape::Rect(r) => {
            let (min, size) = (r.rect.min, r.rect.size());
            let _ = writeln!(
                out,
                "  <rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"{}\"{}{}/>",
                min.x, min.y, size.x, size.y, r.corner_radius.nw,
                paint("fill", r.fill), stroke(&r.stroke),
            );
        }
        Shape::Circle(c) => {
            let _ = writeln!(
                out,
                "  <circle cx=\"{}\" cy=\"{}\" r=\"{}\"{}{}/>",
                c.center.x, c.center.y, c.radius, paint("fill", c.fill), stroke(&c.stroke),
            );
        }
        Shape::Path(p) => {
            let points: Vec<String> = p.points.iter().map(|p| format!("{},{}", p.x, p.y)).collect();
            let tag = if p.closed { "polygon" } else { "polyline" };
            let egui::epaint::ColorMode::Solid(color) = p.stroke.color else { return };
            let line = stroke(&egui::Stroke::new(p.stroke.width, color));
            let fill = paint("fill", p.fill);
            let _ = writeln!(out, "  <{tag} points=\"{}\"{fill}{line}/>", points.join(" "));
        }
        Shape::LineSegment { points: [a, b], stroke: line } => {
            let line = stroke(line);
            let _ = writeln!(
                out,
                "  <line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\"{line}/>",
                a.x, a.y, b.x, b.y
            );
        }
        Shape::Text(text) => {
            let job = &text.galley.job;
            let center = text.pos + text.galley.size() / 2.0;
            let color = match job.sections[0].format.color {
                Color32::PLACEHOLDER => text.fallback_color,
                color => color,
            };
            let content = job.text.replace('<', "&lt;").replace('>', "&gt;");
            let _ = writeln!(
                out,
                "  <text x=\"{}\" y=\"{}\" font-family=\"Ubuntu, sans-serif\" font-size=\"{}\" \
                 text-anchor=\"middle\"{}>{content}</text>",
                center.x,
                // Meio da altura das maiúsculas: nem todo programa entende dominant-baseline
                center.y + job.sections[0].format.font_id.size * 0.35,
                job.sections[0].format.font_id.size, paint("fill", color),
            );
        }
        Shape::Noop => {}
        other => panic!("forma sem conversão: {other:?}"),
    }
}

fn export(file: &Path, draw: impl Fn(&Painter, Rect)) {
    let ctx = egui::Context::default();
    let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("icon"));
        let painter = Painter::new(ui.ctx().clone(), layer, Rect::EVERYTHING);
        draw(&painter, Rect::from_min_size(pos2(0.0, 0.0), vec2(SIZE, SIZE)));
    });
    output.textures_delta.clear();
    let mut body = String::new();
    output.shapes.iter().for_each(|s| svg(&s.shape, &mut body));
    let text = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {SIZE} {SIZE}\" \
         width=\"{SIZE}\" height=\"{SIZE}\">\n{body}</svg>\n"
    );
    std::fs::write(file, text).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
}

fn main() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("imagens");
    let tools = [
        ("novo", Tool::New),
        ("abrir", Tool::Open),
        ("salvar", Tool::Save),
        ("salvar-tudo", Tool::SaveAll),
        ("compilar", Tool::Compile),
        ("executar", Tool::Run),
        ("depurar", Tool::Debug),
        ("parar", Tool::Stop),
        ("opcoes", Tool::Options),
        ("pacotes", Tool::Packages),
    ];
    for (name, tool) in tools {
        export(&folder.join("barra").join(format!("{name}.svg")), |p, r| icons::tool(p, r, tool));
    }
    for class in COMPONENTS {
        export(&folder.join("componentes").join(format!("{class}.svg")), |p, r| {
            assert!(icons::component(p, r, class), "{class} não tem desenho");
        });
    }
    println!("{} ícones", tools.len() + COMPONENTS.len());
}
