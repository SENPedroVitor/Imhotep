#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod kendrick;
mod web;
const INK: C = C::from_rgb(38, 47, 46);
const JADE: C = C::from_rgb(18, 115, 101);
const CLOUD: C = C::from_rgb(250, 249, 245);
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
    let mut activity = false;
    let mut zoom = 0.58_f32;
    let mut center = egui::Vec2::ZERO;
    let mut note = String::new();
    let mut fit = true;
    let mut focus = false;
    let mut dashboard = false;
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
                    w.corner_radius = 11.into();
                }
                style.visuals.widgets.hovered.weak_bg_fill = C::from_rgb(219, 237, 228);
                style.visuals.widgets.hovered.bg_stroke = egui::Stroke::NONE;
                style.visuals.widgets.noninteractive.bg_stroke =
                    egui::Stroke::new(1., C::from_rgb(226, 226, 218));
                style.visuals.widgets.active.weak_bg_fill = C::from_rgb(195, 227, 216);
                style.visuals.selection.stroke = egui::Stroke::new(1., JADE);
                style.spacing.window_margin = 14.into();
                style.visuals.override_text_color = Some(INK);
                style.visuals.widgets.inactive.weak_bg_fill = C::from_rgb(237, 237, 230);
                style.visuals.widgets.inactive.bg_stroke = egui::Stroke::NONE;
                style.visuals.selection.bg_fill = C::from_rgb(203, 233, 220);
                style.spacing.button_padding = egui::vec2(8., 5.);
                style.spacing.item_spacing = egui::vec2(5., 4.);
                ctx.set_style(style);
                initialized = true;
            }
            while let Ok((data, image)) = rx.try_recv() {
                if let Some(pose) = data["pose"].as_str() {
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
            egui::TopBottomPanel::top("tabs")
                .exact_height(55.)
                .show(ctx, |ui| {
                    ui.horizontal_centered(|ui| {
                        ui.add_space(7.);
                        let (logo, _) =
                            ui.allocate_exact_size(egui::vec2(32., 32.), egui::Sense::hover());
                        ui.painter().circle_filled(logo.center(), 16., JADE);
                        for i in 0..3 {
                            let offset = (i as f32 - 1.) * 5.;
                            ui.painter().rect_filled(
                                egui::Rect::from_center_size(
                                    logo.center() + egui::vec2(0., offset),
                                    egui::vec2(8. + 5. * i as f32, 3.),
                                ),
                                1.5,
                                CLOUD,
                            );
                        }
                        ui.label(T::new("Imhotep").size(19.).strong().color(INK));
                        ui.add_space(14.);
                        if ui.selectable_label(dashboard, "Projetos").clicked() {
                            dashboard = !dashboard;
                            web.open = false;
                        }
                        if ui.selectable_label(web.open, "Navegador").clicked() {
                            dashboard = false;
                            if web.open {
                                web.open = false;
                            } else if web.base != "" {
                                if web.is_new() {
                                    web.preview(&state, layer(&state, &selected));
                                } else {
                                    web.open = true;
                                }
                            }
                        }
                        ui.separator();
                        egui::ScrollArea::horizontal().show(ui, |ui| {
                            ui.horizontal(|ui| {
                                for p in projects {
                                    if ui
                                        .add(
                                            egui::Button::new(text(&p["name"]))
                                                .fill(
                                                    if p["id"] == *project
                                                        && !web.open
                                                        && !dashboard
                                                    {
                                                        C::from_rgb(213, 235, 224)
                                                    } else {
                                                        C::TRANSPARENT
                                                    },
                                                )
                                                .corner_radius(15)
                                                .min_size(egui::vec2(94., 26.)),
                                        )
                                        .clicked()
                                    {
                                        web.open = false;
                                        action = Some(json!({"project":p["id"]}));
                                        dashboard = false;
                                    }
                                }
                            });
                        });
                    });
                });
            if web.open {
                web.show(ctx, &state, layer(&state, &selected), &mut action);
                return;
            }
            if dashboard {
                egui::CentralPanel::default().show(ctx, |ui| {
                    ui.heading("Projetos");
                    for p in projects {
                        if ui.button(text(&p["name"])).clicked() {
                            action = Some(json!({"project":p["id"]}));
                            dashboard = false;
                        }
                    }
                });
                return;
            }
            k.chat(ctx, &state, &selected, &mut action);
            let narrow = ctx.screen_rect().width() < 850.;
            egui::SidePanel::left("layers")
                .frame(egui::Frame::new().fill(CLOUD).inner_margin(12))
                .default_width(if narrow { 163. } else { 241. })
                .width_range(150.0..=360.)
                .show(ctx, |ui| {
                    ui.add_space(7.);
                    ui.horizontal(|ui| {
                        ui.label(T::new(name).strong());
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.weak(&status);
                        });
                    });
                    ui.add_space(6.);
                    ui.separator();
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 3.;
                        ui.spacing_mut().button_padding.x = 4.;
                        let w = (ui.available_width() - 8.) / 3.;
                        for (i, title) in ["Design", "Componentes", "Tema"].iter().enumerate() {
                            if ui
                                .add(
                                    egui::Button::new(*title)
                                        .min_size(egui::vec2(
                                            if i == 1 { w * 1.36 } else { w * 0.80 },
                                            24.,
                                        ))
                                        .fill(if tab == i {
                                            C::from_rgb(206, 233, 221)
                                        } else {
                                            C::from_rgb(240, 239, 234)
                                        }),
                                )
                                .clicked()
                            {
                                tab = i;
                            }
                        }
                    });
                    ui.add_space(6.);
                    let h = ui.available_height();
                    egui::ScrollArea::vertical()
                        .max_height((h - 96.).max(50.))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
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
                                section(ui, "Páginas");
                                for p in list(&state["pages"]) {
                                    if ui
                                        .selectable_label(
                                            p["id"] == page,
                                            format!("  □   {}", text(&p["name"])),
                                        )
                                        .clicked()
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
                                section(ui, "Camadas");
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
                                ui.push_id(id, |ui| {
                                    ui.horizontal(|ui| {
                                        ui.add_space(depth.min(8) as f32 * 11.);
                                        if group {
                                            let closed = collapsed.contains(id);
                                            let (rect, toggle) = ui.allocate_exact_size(
                                                egui::vec2(15., 21.),
                                                egui::Sense::click(),
                                            );
                                            let c = rect.center();
                                            let points = if closed {
                                                [(-2., -4.), (2., 0.), (-2., 4.)]
                                            } else {
                                                [(-4., -2.), (0., 2.), (4., -2.)]
                                            };
                                            ui.painter().add(egui::Shape::line(
                                                points
                                                    .into_iter()
                                                    .map(|(x, y)| c + egui::vec2(x, y))
                                                    .collect(),
                                                (1., C::from_gray(92)),
                                            ));
                                            if toggle.clicked() {
                                                if closed {
                                                    collapsed.remove(id);
                                                } else {
                                                    collapsed.insert(id.to_owned());
                                                }
                                            }
                                            if collapsed.contains(id) {
                                                hidden = depth;
                                            }
                                        } else {
                                            ui.add_space(20.)
                                        }
                                        let icon = match text(&n["type"]) {
                                            "text" => "T",
                                            "frame" => "□",
                                            _ => "○",
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(format!(
                                                    "{}   {}",
                                                    icon,
                                                    text(&n["name"])
                                                ))
                                                .truncate()
                                                .fill(if n["id"] == selected {
                                                    C::from_rgb(205, 234, 221)
                                                } else {
                                                    C::TRANSPARENT
                                                })
                                                .frame(n["id"] == selected),
                                            )
                                            .on_hover_text(text(&n["name"]))
                                            .clicked()
                                        {
                                            selected = n["id"].clone();
                                            page = n["page"].clone();
                                            focus = true;
                                        }
                                    });
                                });
                            }
                        });
                    ui.add_space(12.);
                    k.card(ui, &state);
                });
            let node = layer(&state, &selected);
            egui::SidePanel::right("props")
                .frame(egui::Frame::new().fill(CLOUD).inner_margin(12))
                .default_width(if narrow { 178. } else { 255. })
                .width_range(168.0..=355.)
                .show(ctx, |ui| {
                    ui.add_space(4.);
                    ui.horizontal_wrapped(|ui| {
                        if ui
                            .button(format!("{} IA", list(&state["agents"]).len()))
                            .on_hover_text("Agentes e atividade")
                            .clicked()
                        {
                            activity = !activity;
                        }
                        if ui.button("−").clicked() {
                            zoom = (zoom / 1.2).max(0.03)
                        }
                        if ui
                            .button(format!("{:.0}%", zoom * 100.))
                            .on_hover_text("Ajustar telas")
                            .clicked()
                        {
                            fit = true;
                        }
                        if ui.button("+").clicked() {
                            zoom = (zoom * 1.2).min(6.)
                        }
                        if ui
                            .add_enabled(
                                !node.is_null(),
                                egui::Button::new(T::new("Exportar").color(C::WHITE))
                                    .fill(JADE)
                                    .corner_radius(14),
                            )
                            .on_hover_text("Exportar a tela inteira")
                            .clicked()
                        {
                            action =
                                Some(json!({"export":true,"project":project,"frame":node["root"]}));
                            note = "Exportando…".into();
                        }
                    });
                    ui.add_space(4.);
                    ui.separator();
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
                        for a in list(&state["agents"]) {
                            ui.separator();
                            ui.label(text(&a["agentId"]));
                            ui.weak(text(&a["status"]));
                        }
                    });
                });
            egui::SidePanel::left("tools")
                .frame(
                    egui::Frame::new()
                        .fill(C::from_rgb(232, 235, 227))
                        .inner_margin(6),
                )
                .exact_width(40.)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(14.);
                    for (i, title) in [
                        "Selecionar",
                        "Mover canvas",
                        "Ajustar telas",
                        "Centralizar seleção",
                        "Atividade",
                    ]
                    .iter()
                    .enumerate()
                    {
                        if i == 2 {
                            ui.separator();
                        }
                        let (rect, r) =
                            ui.allocate_exact_size(egui::vec2(28., 30.), egui::Sense::click());
                        if r.hovered() || i == usize::from(hand) || (i == 4 && activity) {
                            ui.painter().rect_filled(rect, 12., C::WHITE);
                        }
                        tool(ui, rect.center(), i);
                        if r.on_hover_text(*title).clicked() {
                            match i {
                                0 => hand = false,
                                1 => hand = true,
                                2 => fit = true,
                                3 => focus = true,
                                _ => activity = !activity,
                            }
                        }
                    }
                });
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(C::from_rgb(232, 235, 227)))
                .show(ctx, |ui| {
                    let (area, r) =
                        ui.allocate_exact_size(ui.available_size(), egui::Sense::click_and_drag());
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
                    if r.dragged() {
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
                        let col = if active { JADE } else { C::from_gray(105) };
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
                                C::from_black_alpha(3),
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
                            (1., JADE),
                            egui::StrokeKind::Outside,
                        );
                    }
                    if r.clicked() && !hand {
                        if let Some(pos) = r.interact_pointer_pos() {
                            if let Some(n) = layers
                                .iter()
                                .rev()
                                .find(|l| l["page"] == page && screen(l).contains(pos))
                            {
                                selected = n["id"].clone();
                            }
                        }
                    }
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
    ui.label(T::new(s).strong());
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
                .fill(C::from_rgb(239, 239, 233))
                .corner_radius(10.)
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
    ui.add_space(10.);
    ui.label(T::new(text(&n["name"])).size(18.).strong());
    ui.add_space(6.);
    ui.separator();
    section(ui, "Layout");
    let f = |k| format!("{:.0}", num(n, k));
    fields(ui, &[("X", f("x")), ("Y", f("y")), ("°", f("rotation"))]);
    fields(ui, &[("W", f("width")), ("H", f("height"))]);
    section(ui, "Flex");
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(egui::vec2(76., 74.), egui::Sense::hover());
        ui.painter().rect_filled(r, 6., C::from_rgb(239, 239, 233));
        for i in 0..3 {
            for j in 0..3 {
                ui.painter().circle_filled(
                    r.min + egui::vec2(14. + 24. * i as f32, 13. + 24. * j as f32),
                    if i + j == 0 { 2.6 } else { 1.3 },
                    C::from_gray(172),
                );
            }
        }
        ui.vertical(|ui| {
            ui.label(match text(&n["layout"]) {
                "vertical" => "Vertical",
                "horizontal" => "Horizontal",
                _ => "Livre",
            });
            ui.weak(format!("Intervalo   {}", f("gap")));
            ui.weak(format!("Margem   {}", f("padding")));
        });
    });
    ui.add_enabled(
        false,
        egui::Checkbox::new(&mut (n["clip"] == true), "Recortar conteúdo"),
    );
    ui.separator();
    section(ui, "Raio");
    fields(ui, &[("R", f("radius"))]);
    ui.separator();
    section(ui, "Mesclagem");
    fields(
        ui,
        &[
            (
                "α",
                format!("{:.0}%", 100. * n["opacity"].as_f64().unwrap_or(1.)),
            ),
            ("", "Normal".into()),
        ],
    );
    ui.separator();
    section(ui, "Preenchimento");
    ui.horizontal(|ui| {
        swatch(ui, text(&n["fill"]));
        ui.label(text(&n["fill"]));
    });
    if n["type"] == "text" {
        ui.separator();
        section(ui, "Tipografia");
        ui.label(format!("{}   {} px", text(&n["fontFamily"]), f("fontSize")));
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
        _ => {
            path(&[(-7, -4), (-3, 0), (-7, 4)]);
            path(&[(0, 4), (7, 4)]);
        }
    }
}
