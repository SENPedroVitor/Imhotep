#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod chrome;
mod editor;
use chrome::*;
mod kendrick;
mod web;
const INK: C = C::from_rgb(51, 51, 56);
const ACCENT: C = C::from_rgb(86, 91, 255);
const CLOUD: C = C::WHITE;
use base64::Engine;
use egui_macroquad::egui::{self, Color32 as C, RichText as T};
use macroquad::prelude::*;
use serde_json::{json, Value};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    process::{Command, Stdio},
    sync::mpsc,
    thread,
};
fn window() -> Conf {
    Conf {
        window_title: "Imhotep Studio".into(),
        window_width: 1180,
        window_height: 780,
        high_dpi: true,
        ..Default::default()
    }
}
fn text(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}
fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
#[macroquad::main(window)]
async fn main() {
    let dir = env::current_exe().unwrap().parent().unwrap().join("engine");
    let mut cmd = if dir.is_dir() {
        let mut c = Command::new(dir.join(if cfg!(windows) { "bun.exe" } else { "bun" }));
        c.current_dir(dir);
        c
    } else {
        let mut c = Command::new("bun");
        c.current_dir(env!("CARGO_MANIFEST_DIR").to_owned() + "/..");
        c
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let (tx, rx) = mpsc::channel();
    let mut status = "Iniciando motor local…".to_string();
    let mut child = cmd
        .arg("scripts/desktop.mjs")
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| status = e.to_string())
        .ok();
    if let Some(proc) = child.as_mut() {
        let out = proc.stdout.take().unwrap();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if let Ok(mut data) = serde_json::from_str::<Value>(&line) {
                    let image = data.get_mut("png").and_then(|p| {
                        let bytes = base64::engine::general_purpose::STANDARD
                            .decode(text(p))
                            .ok()?;
                        *p = Value::Null;
                        let img = Image::from_file_with_format(&bytes, None).ok()?;
                        Some(egui::ColorImage::from_rgba_unmultiplied(
                            [img.width(), img.height()],
                            &img.bytes,
                        ))
                    });
                    if tx.send((data, image)).is_err() {
                        return;
                    }
                }
            }
            let _ = tx.send((
                json!({"error":"Motor encerrado. Verifique a porta e a instalação."}),
                None,
            ));
        });
    }
    let mut state = Value::Null;
    let mut textures = std::collections::HashMap::new();
    let mut pending = std::collections::HashMap::new();
    let mut selected = Value::Null;
    let mut page = Value::Null;
    let mut tab = 0;
    let mut hand = false;
    let mut editor = editor::Editor::default();
    let mut activity = false;
    let mut zoom = 0.58_f32;
    let mut center = egui::Vec2::ZERO;
    let mut note = String::new();
    let mut fit = true;
    let mut last_area = egui::Vec2::ZERO;
    let mut focus = false;
    let mut grid = false;
    let mut initialized = false;
    let mut collapsed = std::collections::HashSet::new();
    let mut web = web::Web::default();
    let mut k = kendrick::Kendrick::default();
    loop {
        clear_background(WHITE);
        let mut action = None;
        egui_macroquad::ui(|ctx| {
            if !initialized {
                let mut style = egui::Style::default();
                style
                    .text_styles
                    .insert(egui::TextStyle::Body, egui::FontId::proportional(12.));
                style.visuals = egui::Visuals::light();
                style.visuals.panel_fill = CLOUD;
                style.visuals.window_fill = CLOUD;
                style.visuals.window_corner_radius = 18.into();
                style.visuals.window_stroke = egui::Stroke::new(1., C::from_gray(220));
                for w in [
                    &mut style.visuals.widgets.inactive,
                    &mut style.visuals.widgets.hovered,
                    &mut style.visuals.widgets.active,
                    &mut style.visuals.widgets.noninteractive,
                    &mut style.visuals.widgets.open,
                ] {
                    w.corner_radius = 7.into();
                }
                style.visuals.widgets.hovered.weak_bg_fill = PALE;
                style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                style.visuals.widgets.noninteractive.bg_stroke =
                    egui::Stroke::new(1., C::from_gray(232));
                style.visuals.widgets.active.weak_bg_fill = PALE;
                style.visuals.selection.stroke = egui::Stroke::new(1., ACCENT);
                style.spacing.window_margin = 14.into();
                style.visuals.override_text_color = Some(INK);
                style.visuals.widgets.inactive.weak_bg_fill = FIELD;
                style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                style.visuals.selection.bg_fill = PALE;
                style.spacing.button_padding = egui::vec2(6., 4.);
                style.spacing.item_spacing = egui::vec2(5., 4.);
                ctx.set_style(style);
                initialized = true;
            }
            while let Ok((data, image)) = rx.try_recv() {
                if data["comparison"] == true {
                    editor.comparison =
                        image.map(|img| ctx.load_texture("comparison", img, Default::default()));
                } else if let Some(pose) = data["pose"].as_str() {
                    if let Some(img) = image {
                        k.poses
                            .insert(pose.into(), ctx.load_texture(pose, img, Default::default()));
                    }
                } else if data["web"] == true {
                    web.receive(ctx, &data, image);
                } else if data["providers"].is_array() {
                    k.providers = data["providers"].clone();
                    web.base = text(&data["base"]).into();
                } else if data["reply"] == true {
                    k.pending = false;
                    if data["project"] == state["project"] {
                        k.error = text(&data["error"]).into();
                        if data["session"].is_object() {
                            state["session"] = data["session"].clone();
                            k.prompt.clear();
                        }
                    }
                } else if let Some(id) = data["texture"].as_str() {
                    if let Some(img) = image {
                        pending
                            .insert(id.to_owned(), ctx.load_texture(id, img, Default::default()));
                    }
                } else if data["presence"] == true {
                    state["session"] = data["session"].clone();
                    state["agents"] = data["agents"].clone();
                    state["projects"] = data["projects"].clone();
                } else if let Some(msg) = data["error"].as_str().or(data["message"].as_str()) {
                    note = msg.into();
                } else {
                    if state["project"] != data["project"]
                        || !list(&data["layers"]).iter().any(|l| l["id"] == selected)
                    {
                        if state["project"] != data["project"] {
                            k.prompt.clear();
                            k.error.clear();
                            k.open = false;
                        }
                        selected = data["frame"].clone();
                        page = layer(&data, &selected)["page"].clone();
                        fit = true;
                        collapsed.clear();
                    }
                    if data["focus"].is_string() {
                        selected = data["focus"].clone();
                        page = layer(&data, &selected)["page"].clone();
                        fit = true;
                        collapsed.clear();
                    }
                    status = format!("Rev. {}", data["revision"]);
                    note = text(&data["warning"]).into();
                    state = data;
                    textures = std::mem::take(&mut pending);
                }
            }
            let projects = list(&state["projects"]);
            let project = &state["project"];
            let name = projects
                .iter()
                .find(|p| p["id"] == *project)
                .map(|p| text(&p["name"]))
                .unwrap_or("Imhotep");
            let layers = list(&state["layers"]);

            if web.open {
                egui::TopBottomPanel::top("browser-header")
                    .exact_height(43.)
                    .show(ctx, |ui| {
                        ui.horizontal_centered(|ui| {
                            if ui.button("‹   Voltar ao canvas").clicked() {
                                web.open = false;
                            }
                            ui.label(T::new(name).strong());
                            ui.separator();
                            ui.weak("Navegador");
                        });
                    });
                web.show(ctx, &state, layer(&state, &selected), &mut action);
                return;
            }
            k.chat(ctx, &state, &selected, &mut action);
            editor.panel(ctx, &state, &selected, &mut action);
            let narrow = ctx.screen_rect().width() < 880.;
            egui::SidePanel::left("layers")
                .frame(egui::Frame::new().fill(CLOUD).inner_margin(9))
                .default_width(if narrow { 170. } else { 210. })
                .width_range(155.0..=340.)
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing.y = 1.;
                    ui.horizontal(|ui| {
                        let (r, _) =
                            ui.allocate_exact_size(egui::vec2(28., 32.), egui::Sense::hover());
                        mark(ui, r.center());
                        ui.label(T::new("Imhotep").size(15.).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon(ui, 7, tab == 1, "Componentes").clicked() {
                                tab = if tab == 1 { 0 } else { 1 };
                            }
                            if icon(ui, 8, tab == 2, "Tokens de design").clicked() {
                                tab = if tab == 2 { 0 } else { 2 };
                            }
                        });
                    });
                    let h = ui.available_height();
                    egui::ScrollArea::vertical()
                        .max_height((h - 74.).max(45.))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if tab != 0 && ui.button("‹  Documentos e camadas").clicked() {
                                tab = 0;
                            }
                            if tab == 2 {
                                section(ui, "Tokens");
                                for tok in list(&state["tokens"]) {
                                    ui.horizontal(|ui| {
                                        let v = &tok["value"];
                                        swatch(ui, text(v));
                                        ui.label(text(&tok["name"]));
                                        ui.weak(value(v));
                                    });
                                }
                                if list(&state["tokens"]).is_empty() {
                                    ui.weak("Nenhum token definido");
                                }
                                return;
                            }
                            if tab == 0 {
                                section(ui, "Documentos");
                                for p in projects {
                                    if row(
                                        ui,
                                        text(&p["name"]),
                                        0,
                                        0,
                                        if p["id"] == *project { 1 } else { 0 },
                                        None,
                                    )
                                    .0
                                    {
                                        action = Some(json!({"project":p["id"]}));
                                    }
                                }
                                section(ui, "Páginas");
                                for p in list(&state["pages"]) {
                                    if row(
                                        ui,
                                        text(&p["name"]),
                                        1,
                                        0,
                                        if p["id"] == page { 2 } else { 0 },
                                        None,
                                    )
                                    .0
                                    {
                                        page = p["id"].clone();
                                        selected = layers
                                            .iter()
                                            .find(|l| l["page"] == page)
                                            .map(|l| l["id"].clone())
                                            .unwrap_or_default();
                                        fit = true;
                                    }
                                }
                                ui.separator();

                                ui.add_space(5.);
                            } else {
                                section(ui, "Componentes");
                            }
                            let mut hidden = usize::MAX;
                            for (idx, n) in layers.iter().enumerate() {
                                if tab == 1 && n["componentMain"] != true
                                    || tab == 0 && n["page"] != page
                                {
                                    continue;
                                }
                                let depth = if tab == 0 {
                                    num(n, "depth") as usize
                                } else {
                                    0
                                };
                                if depth > hidden {
                                    continue;
                                }
                                hidden = usize::MAX;
                                let id = text(&n["id"]);
                                let group = tab == 0
                                    && layers
                                        .get(idx + 1)
                                        .is_some_and(|l| num(l, "depth") > depth as f32);

                                let kind = if n["componentMain"] == true {
                                    4
                                } else if n["type"] == "text" {
                                    3
                                } else {
                                    2
                                };
                                let (clicked, toggle) = row(
                                    ui,
                                    text(&n["name"]),
                                    kind,
                                    depth,
                                    if n["id"] == selected { 3 } else { 0 },
                                    group.then(|| collapsed.contains(id)),
                                );
                                if toggle && !collapsed.remove(id) {
                                    collapsed.insert(id.to_string());
                                }
                                if group && collapsed.contains(id) {
                                    hidden = depth;
                                }
                                if clicked {
                                    selected = n["id"].clone();
                                    page = n["page"].clone();
                                    focus = true;
                                }
                            }
                        });
                    ui.add_space(6.);
                    k.card(ui, &state);
                });
            let node = layer(&state, &selected);
            egui::SidePanel::right("props")
                .frame(egui::Frame::new().fill(CLOUD).inner_margin(12))
                .default_width(if narrow { 185. } else { 232. })
                .width_range(175.0..=330.)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        pill(ui, |ui| {
                            if icon(ui, 5, false, "Reproduzir protótipo").clicked()
                                && !node.is_null()
                            {
                                web.preview(&state, node);
                            }
                            if icon(ui, 6, false, "Navegador").clicked() && !web.base.is_empty() {
                                if web.is_new() {
                                    web.preview(&state, node);
                                } else {
                                    web.open = true;
                                }
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if icon(ui, 9, false, "Exportar código e PNG").clicked()
                                && !node.is_null()
                            {
                                action = Some(
                                    json!({"export":true,"project":project,"frame":node["root"]}),
                                );
                                note = "Exportando…".into();
                            }
                            if let Some(t) = k.poses.get("idle") {
                                if ui
                                    .add(
                                        egui::ImageButton::new((t.id(), egui::Vec2::splat(26.)))
                                            .frame(false),
                                    )
                                    .on_hover_text("Kendrick")
                                    .clicked()
                                {
                                    k.open = true;
                                }
                            }
                        });
                    });
                    ui.add_space(6.);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if !note.is_empty() {
                            ui.label(&note);
                            ui.separator();
                        }
                        if node.is_null() {
                            ui.weak("Selecione uma camada");
                            return;
                        }
                        inspector(ui, node);
                        selection_palette(ui, layers, node);
                        for a in list(&state["agents"]) {
                            ui.separator();
                            ui.label(text(&a["agentId"]));
                            ui.weak(text(&a["status"]));
                        }
                    });
                });

            egui::TopBottomPanel::top("tools")
                .frame(egui::Frame::NONE.fill(CANVAS).inner_margin(10))
                .show_separator_line(false)
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.;
                        pill(ui, |ui| {
                            if ui.selectable_label(editor.open, "Estúdio").clicked() {
                                editor.open = !editor.open;
                            }
                            if icon(ui, 0, !hand, "Selecionar").clicked() {
                                hand = false;
                            }
                            if icon(ui, 1, hand, "Mover canvas").clicked() {
                                hand = true;
                            }
                        });
                        pill(ui, |ui| {
                            if icon(ui, 2, false, "Ajustar telas").clicked() {
                                fit = true;
                            }
                            if icon(ui, 3, false, "Centralizar seleção").clicked() {
                                focus = true;
                            }
                            if icon(ui, 10, grid, "Grade").clicked() {
                                grid = !grid;
                            }
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            pill(ui, |ui| {
                                if icon(ui, 12, false, "Ampliar").clicked() {
                                    zoom = (zoom * 1.2).min(6.);
                                }
                                if ui
                                    .add(
                                        egui::Button::new(format!("{:.0}%", zoom * 100.))
                                            .frame(false),
                                    )
                                    .on_hover_text("Ajustar")
                                    .clicked()
                                {
                                    fit = true;
                                }
                                if icon(ui, 11, false, "Reduzir").clicked() {
                                    zoom = (zoom / 1.2).max(0.03);
                                }
                            });
                            if ui.available_width() > 80. {
                                pill(ui, |ui| {
                                    if icon(ui, 4, activity, "Atividade dos agentes").clicked() {
                                        activity = !activity;
                                    }
                                    ui.weak(&status);
                                });
                            }
                        });
                    });
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(CANVAS))
                .show(ctx, |ui| {
                    let (area, r) =
                        ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
                    if area.size() != last_area {
                        if last_area != egui::Vec2::ZERO {
                            fit = true;
                        }
                        last_area = area.size();
                    }
                    let roots: Vec<_> = layers
                        .iter()
                        .filter(|l| l["page"] == page && l["depth"] == 0)
                        .collect();
                    if fit && !roots.is_empty() {
                        let mut bounds = egui::Rect::NOTHING;
                        for n in &roots {
                            if roots.len() > 1
                                && n["name"] == "Desktop"
                                && !layers
                                    .iter()
                                    .any(|l| l["root"] == n["id"] && l["depth"] != 0)
                            {
                                continue;
                            }
                            bounds = bounds.union(bounds_of(n));
                        }
                        if bounds.is_finite() {
                            center = bounds.center().to_vec2();
                            zoom = ((area.width() - 68.) / bounds.width())
                                .min((area.height() - 104.) / bounds.height())
                                .clamp(0.03, 1.);
                        }
                        fit = false;
                    }
                    if focus {
                        if !node.is_null() {
                            center = bounds_of(node).center().to_vec2();
                        }
                        focus = false;
                    }
                    if r.dragged() && (hand || editor.drag.is_none() && !r.drag_started()) {
                        center -= r.drag_delta() / zoom;
                    }
                    if r.hovered() {
                        ctx.set_cursor_icon(if hand {
                            egui::CursorIcon::Grab
                        } else {
                            egui::CursorIcon::Default
                        });
                        let delta = ui.input(|i| i.smooth_scroll_delta.y);
                        if let Some(pos) = r.hover_pos() {
                            let z = (zoom * (delta * 0.004).exp()).clamp(0.03, 6.);
                            center += (pos - area.center()) * (1. / zoom - 1. / z);
                            zoom = z;
                        }
                    }
                    let screen = |n: &Value| {
                        let b = bounds_of(n);
                        egui::Rect::from_min_size(
                            area.center() + (b.min.to_vec2() - center) * zoom,
                            b.size() * zoom,
                        )
                    };
                    let painter = ui.painter_at(area);
                    if grid {
                        let step = 22.;
                        let x0 = area.left() + (-center.x * zoom).rem_euclid(step);
                        let y0 = area.top() + (-center.y * zoom).rem_euclid(step);
                        for x in 0..=(area.width() / step) as i32 {
                            for y in 0..=(area.height() / step) as i32 {
                                painter.circle_filled(
                                    egui::pos2(x0 + x as f32 * step, y0 + y as f32 * step),
                                    0.85,
                                    C::from_rgb(199, 206, 195),
                                );
                            }
                        }
                    }
                    for n in roots {
                        let rect = screen(n);
                        if !area.intersects(rect) {
                            continue;
                        }
                        let active = n["id"] == node["root"];
                        for (i, a) in list(&state["agents"])
                            .iter()
                            .filter(|a| a["frameId"] == n["id"])
                            .enumerate()
                        {
                            painter.text(
                                rect.right_top() - egui::vec2(0., 6. + i as f32 * 15.),
                                egui::Align2::RIGHT_BOTTOM,
                                text(&a["agentId"]),
                                egui::FontId::proportional(12.),
                                C::from_rgb(48, 112, 210),
                            );
                        }
                        let col = if active { ACCENT } else { C::from_gray(105) };
                        painter.text(
                            rect.left_top() - egui::vec2(0., 6.),
                            egui::Align2::LEFT_BOTTOM,
                            text(&n["name"]),
                            egui::FontId::proportional(12.),
                            col,
                        );
                        for i in 1..=6 {
                            painter.rect_filled(
                                rect.translate(egui::vec2(0., 4.)).expand(i as f32),
                                14.,
                                C::from_black_alpha(2),
                            );
                        }
                        painter.rect_filled(rect, 12., C::WHITE);
                        if let Some(tex) = textures.get(text(&n["id"])) {
                            egui::Image::new((tex.id(), rect.size()))
                                .corner_radius(12)
                                .paint_at(ui, rect);
                        }
                    }
                    if !node.is_null() {
                        painter.rect_stroke(
                            screen(node),
                            if node["depth"] == 0 { 12. } else { 4. },
                            (1., ACCENT),
                            egui::StrokeKind::Outside,
                        );

                        if node["depth"] == 0 {
                            let r = screen(node);
                            for pt in [
                                r.left_top(),
                                r.left_bottom(),
                                r.right_top(),
                                r.right_bottom(),
                            ] {
                                painter.circle(pt, 3.5, C::WHITE, (1., ACCENT));
                            }
                        }
                    }
                    editor.canvas(
                        ui,
                        &r,
                        &state,
                        &mut selected,
                        screen,
                        zoom,
                        hand,
                        &mut action,
                    );
                });
            if activity {
                egui::Window::new("Imhotep   /   Atividade")
                    .open(&mut activity)
                    .default_pos([64., 208.])
                    .default_width(335.)
                    .max_height(335.)
                    .vscroll(true)
                    .show(ctx, |ui| {
                        for a in list(&state["agents"]) {
                            ui.monospace(format!(
                                "> {}   {}",
                                text(&a["agentId"]),
                                text(&a["status"])
                            ));
                        }
                        for item in list(&state["history"]) {
                            ui.colored_label(
                                C::from_rgb(52, 105, 175),
                                format!(
                                    ">  {}    rev. {}",
                                    text(&item["author"]),
                                    item["revision"]
                                ),
                            );
                            ui.monospace(text(&item["summary"]));
                            ui.add_space(6.);
                        }
                    });
            }
        });
        if let Some(msg) = action {
            if let Some(pipe) = child.as_mut().and_then(|p| p.stdin.as_mut()) {
                if writeln!(pipe, "{}", msg).is_err() {
                    note = "Sem conexão com o motor".into();
                }
            }
        }
        egui_macroquad::draw();
        thread::sleep(std::time::Duration::from_millis(16));
        next_frame().await
    }
}
fn layer<'a>(state: &'a Value, id: &Value) -> &'a Value {
    list(&state["layers"])
        .iter()
        .find(|l| l["id"] == *id)
        .unwrap_or(&Value::Null)
}
fn num(n: &Value, key: &str) -> f32 {
    n[key].as_f64().unwrap_or_default() as f32
}
fn bounds_of(n: &Value) -> egui::Rect {
    egui::Rect::from_min_size(
        egui::pos2(num(n, "left"), num(n, "top")),
        egui::vec2(num(n, "width"), num(n, "height")),
    )
}
fn value(v: &Value) -> String {
    v.as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| v.to_string())
}
fn section(ui: &mut egui::Ui, s: &str) {
    ui.add_space(6.);
    ui.label(T::new(s).size(12.).strong());
    ui.add_space(4.);
}
fn swatch(ui: &mut egui::Ui, s: &str) {
    if let Ok(color) = C::from_hex(s) {
        let (r, _) = ui.allocate_exact_size(egui::vec2(17., 17.), egui::Sense::hover());
        ui.painter().rect_filled(r, 3., color);
        ui.painter()
            .rect_stroke(r, 3., (1., C::from_gray(188)), egui::StrokeKind::Inside);
    }
}
fn fields(ui: &mut egui::Ui, items: &[(&str, String)]) {
    let w = (ui.available_width() - 5. * (items.len() - 1) as f32) / items.len() as f32;
    ui.horizontal(|ui| {
        for (label, v) in items {
            egui::Frame::new()
                .fill(FIELD)
                .corner_radius(7.)
                .inner_margin(7)
                .show(ui, |ui| {
                    ui.set_width((w - 14.).max(20.));
                    ui.horizontal(|ui| {
                        ui.weak(*label);
                        ui.label(v);
                    });
                });
        }
    });
}

fn inspector(ui: &mut egui::Ui, n: &Value) {
    let f = |k| format!("{:.0}", num(n, k));
    ui.label(T::new(text(&n["name"])).size(14.).strong());
    ui.add_space(6.);
    fields(ui, &[("X", f("x")), ("Y", f("y"))]);
    fields(ui, &[("Rotação", format!("{}°", f("rotation")))]);
    section(ui, "Layout");
    fields(ui, &[("W", f("width")), ("H", f("height"))]);
    switch(ui, n["clip"] == true, "Recortar conteúdo");
    if n["type"] == "frame" {
        section(ui, "Pilha");
        let mode = text(&n["layout"]);
        ui.horizontal(|ui| {
            let w = (ui.available_width() - 15.) / 4.;
            for (key, label) in [
                ("horizontal", "Linha"),
                ("vertical", "Coluna"),
                ("grid", "Grade"),
                ("", "Livre"),
            ] {
                let active = mode == key || (mode == "none" && key == "");
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, 24.), egui::Sense::hover());
                ui.painter()
                    .rect_filled(r, 7., if active { ACCENT } else { FIELD });
                ui.painter().text(
                    r.center(),
                    egui::Align2::CENTER_CENTER,
                    label,
                    egui::FontId::proportional(11.),
                    if active { C::WHITE } else { INK },
                );
            }
        });
        fields(ui, &[("Espaço", f("gap")), ("Margem", f("padding"))]);
    }
    if n["type"] == "text" {
        section(ui, "Tipografia");
        fields(
            ui,
            &[("", text(&n["fontFamily"]).into()), ("px", f("fontSize"))],
        );
    }
    section(ui, "Estilo");
    fields(
        ui,
        &[
            ("", "Normal".into()),
            (
                "Opac.",
                format!("{:.0}%", 100. * n["opacity"].as_f64().unwrap_or(1.)),
            ),
        ],
    );
    section(ui, "Cantos");
    fields(ui, &[("Raio", f("radius"))]);
    for (label, key) in [("Preenchimento", "fill"), ("Borda", "stroke")] {
        section(ui, label);
        let v = text(&n[key]);
        if v.is_empty() || v == "none" {
            ui.weak("Nenhuma");
        } else {
            ui.horizontal(|ui| {
                swatch(ui, v);
                ui.monospace(v);
                if ui.small_button("Copiar").clicked() {
                    ui.ctx().copy_text(v.into());
                }
            });
        }
    }
}
fn tool(ui: &egui::Ui, p: egui::Pos2, i: usize) {
    let pen = ui.painter();
    let stroke = egui::Stroke::new(1., C::from_gray(65));
    let path = |pts: &[(i8, i8)]| {
        pen.add(egui::Shape::line(
            pts.iter()
                .map(|&(x, y)| p + egui::vec2(x as f32, y as f32))
                .collect(),
            stroke,
        ));
    };
    match i {
        0 => path(&[(-5, -8), (6, 3), (0, 3), (-5, 8), (-5, -8)]),
        1 => path(&[
            (-6, 1),
            (-6, -5),
            (-4, -5),
            (-4, 0),
            (-4, -8),
            (-1, -8),
            (-1, 0),
            (-1, -9),
            (2, -9),
            (2, 0),
            (2, -7),
            (5, -7),
            (5, 0),
            (7, -3),
            (9, -2),
            (4, 7),
            (-2, 7),
            (-8, 1),
            (-6, 0),
        ]),
        2 => {
            for x in [-1, 1] {
                for y in [-1, 1] {
                    path(&[(x * 3, y * 7), (x * 7, y * 7), (x * 7, y * 3)])
                }
            }
        }
        3 => {
            pen.circle_stroke(p, 6., stroke);
            path(&[(-9, 0), (9, 0)]);
            path(&[(0, -9), (0, 9)]);
        }
        5 => path(&[(-5, -7), (7, 0), (-5, 7), (-5, -7)]),
        6 => {
            pen.circle_stroke(p, 8., stroke);
            path(&[(-8, 0), (8, 0)]);
            for x in [-1, 1] {
                path(&[(0, -8), (3 * x, -4), (3 * x, 4), (0, 8)])
            }
        }
        7 => {
            path(&[(0, -8), (7, -4), (7, 4), (0, 8), (-7, 4), (-7, -4), (0, -8)]);
            path(&[(-7, -4), (0, 0), (7, -4)]);
            path(&[(0, 0), (0, 8)]);
        }
        8 => {
            for (x, y, c) in [
                (-3., -3., ACCENT),
                (3., -3., C::from_rgb(245, 133, 53)),
                (0., 3., C::from_rgb(232, 79, 173)),
            ] {
                pen.circle_filled(p + egui::vec2(x, y), 4.5, c);
            }
        }
        9 => {
            path(&[(-3, -2), (-7, -2), (-7, 7), (7, 7), (7, -2), (3, -2)]);
            path(&[(0, 2), (0, -9)]);
            path(&[(-4, -5), (0, -9), (4, -5)]);
        }
        10 => {
            path(&[(-7, -7), (7, -7), (7, 7), (-7, 7), (-7, -7)]);
            for x in [-2, 2] {
                path(&[(x, -7), (x, 7)]);
                path(&[(-7, x), (7, x)]);
            }
        }
        11 => path(&[(-5, 0), (5, 0)]),
        12 => {
            path(&[(-5, 0), (5, 0)]);
            path(&[(0, -5), (0, 5)]);
        }
        _ => {
            path(&[(-7, -4), (-3, 0), (-7, 4)]);
            path(&[(0, 4), (7, 4)]);
        }
    }
}
