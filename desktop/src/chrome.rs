use super::*;
use egui::{vec2, FontId, Pos2, Rect, Response, Stroke, Ui};
pub const FIELD: C = C::from_rgb(241, 241, 243);
pub const CANVAS: C = C::from_rgb(245, 245, 245);
pub const PALE: C = C::from_rgb(237, 237, 255);

pub fn pill(ui: &mut Ui, body: impl FnOnce(&mut Ui)) {
    egui::Frame::new()
        .fill(C::WHITE)
        .corner_radius(20)
        .inner_margin(3)
        .shadow(egui::epaint::Shadow {
            offset: [0, 2],
            blur: 9,
            spread: 0,
            color: C::from_black_alpha(22),
        })
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 1.;
            body(ui);
        });
}
pub fn mark(ui: &Ui, c: Pos2) {
    for i in 0..3 {
        let r = Rect::from_center_size(
            c + vec2(0., i as f32 * 5. - 5.),
            vec2(9. + i as f32 * 6., 4.),
        );
        ui.painter().rect_filled(
            r,
            1.8,
            [
                C::from_rgb(255, 192, 38),
                C::from_rgb(255, 153, 0),
                C::from_rgb(245, 102, 2),
            ][i],
        );
    }
}
pub fn icon(ui: &mut Ui, id: usize, on: bool, title: &str) -> Response {
    let (r, response) = ui.allocate_exact_size(vec2(29., 29.), egui::Sense::click());
    if on || response.hovered() {
        ui.painter()
            .rect_filled(r, 16., if on { PALE } else { FIELD });
    }
    tool(ui, r.center(), id);
    response
        .on_hover_text(title)
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}
pub fn switch(ui: &mut Ui, on: bool, label: &str) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(vec2(22., 13.), egui::Sense::hover());
        ui.painter()
            .rect_filled(r, 8., if on { ACCENT } else { C::from_gray(195) });
        ui.painter().circle_filled(
            r.center() + vec2(if on { 4.5 } else { -4.5 }, 0.),
            4.7,
            C::WHITE,
        );
        ui.label(label);
    });
}
pub fn row(
    ui: &mut Ui,
    label: &str,
    kind: usize,
    depth: usize,
    mode: usize,
    fold: Option<bool>,
) -> (bool, bool) {
    let (r, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 23.), egui::Sense::click());
    let p = ui.painter_at(r);
    let x = r.left() + depth.min(7) as f32 * 13.;
    let y = r.center().y;
    let color = match mode {
        1 => ACCENT,
        3 => C::WHITE,
        _ => INK,
    };
    let stroke = Stroke::new(
        1.,
        if mode == 3 {
            C::WHITE
        } else if kind == 4 {
            C::from_rgb(212, 67, 233)
        } else if mode == 1 {
            ACCENT
        } else {
            C::from_gray(128)
        },
    );
    let bg = match mode {
        1 => PALE,
        2 => FIELD,
        3 => ACCENT,
        _ if response.hovered() => FIELD,
        _ => C::TRANSPARENT,
    };
    p.rect_filled(r, 7., bg);
    for i in 0..depth.min(7) {
        let left = r.left() + i as f32 * 13. + 7.;
        p.vline(left, r.y_range(), (1., C::from_black_alpha(16)));
    }
    if let Some(closed) = fold {
        let pts = if closed {
            [(5., -3.), (8., 0.), (5., 3.)]
        } else {
            [(4., -2.), (7., 1.), (10., -2.)]
        };
        p.add(egui::Shape::line(
            pts.iter().map(|(a, b)| egui::pos2(x + a, y + b)).collect(),
            stroke,
        ));
    }
    let c = egui::pos2(x + if kind < 2 { 13. } else { 20. }, y);
    let line = |a, b| {
        p.line_segment([c + a, c + b], stroke);
    };
    match kind {
        0 | 1 => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(10., 13.)),
                2.,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(vec2(-2., -2.), vec2(2., -2.));
            line(vec2(-2., 1.), vec2(2., 1.));
        }
        3 => {
            line(vec2(-4., -5.), vec2(4., -5.));
            line(vec2(0., -5.), vec2(0., 5.));
            line(vec2(-2., 5.), vec2(2., 5.));
        }
        4 => {
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    p.rect_stroke(
                        Rect::from_center_size(c + vec2(i * 3., j * 3.), vec2(4., 4.)),
                        1.,
                        stroke,
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        _ => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(12., 11.)),
                2.,
                stroke,
                egui::StrokeKind::Inside,
            );
            line(vec2(-2., -5.), vec2(-2., 5.));
        }
    }
    let pos = c + vec2(12., 0.);
    let galley = p.layout_no_wrap(label.into(), FontId::proportional(12.), color);
    let wide = galley.size().x > r.right() - pos.x;
    p.galley(pos - vec2(0., galley.size().y / 2.), galley, color);
    let toggle = fold.is_some()
        && response
            .interact_pointer_pos()
            .is_some_and(|pos| pos.x < x + 13.);
    let clicked = response.clicked();
    if wide {
        response.on_hover_text(label);
    }
    (clicked && !toggle, clicked && toggle)
}

fn colors<'a>(layers: &'a [Value], node: &Value) -> Vec<&'a str> {
    let mut result = Vec::new();
    let Some(i) = layers.iter().position(|n| n["id"] == node["id"]) else {
        return result;
    };
    for n in &layers[i..] {
        if n["id"] != node["id"] && num(n, "depth") <= num(node, "depth") {
            break;
        }
        for k in ["fill", "stroke"] {
            let v = text(&n[k]);
            if C::from_hex(v).is_ok() && !result.contains(&v) {
                result.push(v);
            }
        }
    }
    result
}
pub fn selection_palette(ui: &mut Ui, layers: &[Value], node: &Value) {
    let colors = colors(layers, node);
    if colors.is_empty() {
        return;
    }
    ui.add_space(8.);
    ui.separator();
    section(ui, "Cores da seleção");
    ui.horizontal_wrapped(|ui| {
        for v in colors {
            let (rect, r) = ui.allocate_exact_size(vec2(24., 24.), egui::Sense::click());
            ui.painter().rect_filled(rect, 7., C::from_hex(v).unwrap());
            ui.painter().rect_stroke(
                rect,
                7.,
                (1., C::from_black_alpha(35)),
                egui::StrokeKind::Inside,
            );
            if r.on_hover_text(format!("Copiar {v}"))
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                ui.ctx().copy_text(v.to_owned());
            }
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_stops_at_next_sibling() {
        let nodes = json!([{"id":"a","depth":0,"fill":"#123456"},{"id":"b","depth":1,"fill":"#123456","stroke":"#323232"},{"id":"c","depth":1,"fill":"#FFFFFF"},{"id":"d","depth":0,"fill":"#000000"}]);
        assert_eq!(
            colors(list(&nodes), &nodes[0]),
            vec!["#123456", "#323232", "#FFFFFF"]
        );
        assert_eq!(colors(list(&nodes), &nodes[1]), vec!["#123456", "#323232"]);
    }
}
