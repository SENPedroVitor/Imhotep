use std::sync::{Mutex, OnceLock};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};

static FONT_SYSTEM: OnceLock<Mutex<FontSystem>> = OnceLock::new();

fn font_system() -> &'static Mutex<FontSystem> {
    FONT_SYSTEM.get_or_init(|| {
        let mut fs = FontSystem::new();
        for (_, bytes) in imhotep_core::fonts::FACES {
            fs.db_mut().load_font_data(bytes.to_vec());
        }
        for bytes in imhotep_core::fonts::BOLD {
            fs.db_mut().load_font_data(bytes.to_vec());
        }
        Mutex::new(fs)
    })
}

#[derive(Debug, Clone)]
pub struct WrappedLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
}

/// Quebra o texto pela largura do nó, com a mesma métrica do canvas Vello
/// (`font_size * 1.35`, mínimo 12 px, largura mínima 24 px) e alinhamento à esquerda.
pub fn wrap_text_lines(
    text: &str,
    font_size: f64,
    weight: u16,
    family_name: &str,
    max_width: f64,
) -> (Vec<WrappedLine>, f64) {
    let line_height = (font_size * 1.35).max(12.0);
    if text.is_empty() {
        return (Vec::new(), line_height);
    }

    let fallback = || fallback_wrap(text, font_size, max_width, line_height);

    let Ok(mut fs) = font_system().lock() else {
        return fallback();
    };

    let mut buffer = Buffer::new(&mut fs, Metrics::new(font_size as f32, line_height as f32));
    buffer.set_size(&mut fs, Some(max_width.max(24.0) as f32), None);

    let family = match family_name {
        "JetBrains Mono" | "monospace" => Family::Name("JetBrains Mono"),
        "Inter" | "Newsreader" => Family::Name(family_name),
        _ => Family::SansSerif,
    };
    let weight = match family_name {
        "Inter" | "Newsreader" | "JetBrains Mono" | "monospace" => {
            if weight >= 600 {
                700
            } else {
                400
            }
        }
        _ => weight,
    };
    let attrs = Attrs::new().family(family).weight(Weight(weight));
    buffer.set_text(&mut fs, text, &attrs, Shaping::Advanced, None);
    buffer.shape_until_scroll(&mut fs, false);

    let mut lines = Vec::new();
    for run in buffer.layout_runs() {
        let content = visual_line_text(&run);
        if content.is_empty() && run.glyphs.is_empty() {
            lines.push(WrappedLine {
                text: String::new(),
                x: 0.0,
                y: run.line_y as f64,
            });
            continue;
        }
        lines.push(WrappedLine {
            text: content,
            x: 0.0,
            y: run.line_y as f64,
        });
    }

    if lines.is_empty() {
        fallback()
    } else {
        (lines, line_height)
    }
}

fn visual_line_text(run: &cosmic_text::LayoutRun<'_>) -> String {
    if run.glyphs.is_empty() {
        return String::new();
    }
    let start = run.glyphs.iter().map(|g| g.start).min().unwrap_or(0);
    let end = run.glyphs.iter().map(|g| g.end).max().unwrap_or(0);
    run.text
        .get(start..end)
        .unwrap_or("")
        .trim_end()
        .to_string()
}

fn fallback_wrap(
    text: &str,
    font_size: f64,
    max_width: f64,
    line_height: f64,
) -> (Vec<WrappedLine>, f64) {
    let max_width = max_width.max(24.0);
    let approx = (font_size * 0.55).max(1.0);
    let mut lines = Vec::new();
    let mut y = font_size;
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            lines.push(WrappedLine {
                text: String::new(),
                x: 0.0,
                y,
            });
            y += line_height;
            continue;
        }
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && candidate.chars().count() as f64 * approx > max_width {
                lines.push(WrappedLine {
                    text: current,
                    x: 0.0,
                    y,
                });
                y += line_height;
                current = word.to_string();
            } else {
                current = candidate;
            }
        }
        lines.push(WrappedLine {
            text: current,
            x: 0.0,
            y,
        });
        y += line_height;
    }
    (lines, line_height)
}
