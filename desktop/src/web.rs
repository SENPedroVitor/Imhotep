use super::*;
use std::collections::VecDeque;
#[derive(Default)]
pub struct Web {
    pub open: bool,
    pub base: String,
    page: Option<egui::TextureHandle>,
    address: String,
    actual: String,
    title: String,
    error: String,
    queue: VecDeque<Value>,
    waiting: bool,
    editing: bool,
    page_focus: bool,
    pick: bool,
    last: f64,
}
impl Web {
    pub fn is_new(&self) -> bool {
        self.page.is_none() && !self.waiting
    }
    pub fn receive(&mut self, ctx: &egui::Context, v: &Value, img: Option<egui::ColorImage>) {
        self.waiting = false;
        if v["captured"] == true {
            self.open = false;
            self.pick = false;
            return;
        }
        self.error = text(&v["error"]).into();
        if !self.error.is_empty() {
            self.queue.clear();
            return;
        }
        self.actual = text(&v["url"]).into();
        if !self.editing {
            self.address.clone_from(&self.actual);
        }
        self.title = text(&v["title"]).into();
        if let Some(image) = img {
            if let Some(tex) = self.page.as_mut() {
                tex.set(image, Default::default())
            } else {
                self.page = Some(ctx.load_texture("web", image, Default::default()))
            }
        }
    }
    fn go(&mut self, url: String) {
        self.error.clear();
        self.editing = false;
        self.page_focus = false;
        self.queue.clear();
        self.address = url.clone();
        self.queue.push_back(json!({"cmd":"go","url":url}));
    }
    pub fn preview(&mut self, state: &Value, node: &Value) {
        self.open = true;
        let path = if node.is_null() {
            "/assistir".into()
        } else {
            format!(
                "/api/projects/{}/code?format=html&frame={}",
                text(&state["project"]),
                text(&node["root"])
            )
        };
        self.go(format!("{}{}", self.base, path));
    }
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        state: &Value,
        node: &Value,
        action: &mut Option<Value>,
    ) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (icon, cmd) in [
                    ("Voltar", "back"),
                    ("Avançar", "next"),
                    ("Recarregar", "reload"),
                ] {
                    if ui.button(icon).clicked() {
                        self.queue.push_back(json!({"cmd":cmd}));
                    }
                }
                let r = ui.add(
                    egui::TextEdit::singleline(&mut self.address)
                        .hint_text("Endereço https://")
                        .desired_width((ui.available_width() - 336.).max(120.))
                        .margin(egui::vec2(12., 7.)),
                );
                self.editing = r.has_focus();
                if self.editing {
                    self.page_focus = false;
                }
                if ui.button("Ir").clicked()
                    || r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    self.go(self.address.clone())
                }
                if ui.button("Ver protótipo").clicked() {
                    self.preview(state, node)
                }
                if ui.selectable_label(self.pick,"Capturar").on_hover_text("Clique num elemento para importar suas camadas").clicked(){self.pick=!self.pick;}
                if ui.button("Fechar").clicked() {
                    *action = Some(json!({"web":true,"cmd":"close"}));
                    let base = self.base.clone();
                    *self = Self {
                        base,
                        ..Default::default()
                    };
                }
            });
            ui.horizontal(|ui| {
                ui.weak(if self.waiting && self.page.is_none() {
                    "Abrindo navegador…"
                } else {
                    &self.title
                });
                ui.weak(&self.actual);
            });
            if !self.error.is_empty() {
                ui.colored_label(C::from_rgb(160, 55, 35), &self.error);
            }
            let (rect, response) =
                ui.allocate_exact_size(ui.available_size(), egui::Sense::click());
            if let Some(tex) = &self.page {
                egui::Image::new((tex.id(), rect.size()))
                    .corner_radius(12)
                    .paint_at(ui, rect);
                if let Some(pos) = response.hover_pos() {
                    let p = (pos - rect.min) * tex.size_vec2() / rect.size();
                    let dy = -ui.input(|i| i.raw_scroll_delta.y);
                    if self.pick{ctx.set_cursor_icon(egui::CursorIcon::Crosshair);}
                    if response.clicked() && self.pick{
                    self.pick=false;self.queue.push_back(json!({"cmd":"capture","x":p.x,"y":p.y,"project":state["project"],"page":node["page"]}));
                    }else if response.clicked() {
                        self.page_focus = true;
                        self.queue.push_back(json!({"cmd":"click","x":p.x,"y":p.y}));
                    }
                    if dy != 0. {
                        self.queue
                            .push_back(json!({"cmd":"scroll","x":p.x,"y":p.y,"dy":dy}));
                    }
                }
                if self.page_focus && !self.editing && !ctx.wants_keyboard_input() {
                    for e in ui.input(|i| i.events.clone()) {
                        match e {
                            egui::Event::Text(s) | egui::Event::Paste(s) => {
                                if let Some(last) =
                                    self.queue.back_mut().filter(|item| item["cmd"] == "type")
                                {
                                    last["chars"] = json!(format!("{}{}", text(&last["chars"]), s));
                                } else {
                                    self.queue.push_back(json!({"cmd":"type","chars":s}))
                                }
                            }
                            egui::Event::Key {
                                key, pressed: true, ..
                            } if matches!(
                                key,
                                egui::Key::Backspace
                                    | egui::Key::Enter
                                    | egui::Key::Tab
                                    | egui::Key::ArrowLeft
                                    | egui::Key::ArrowRight
                                    | egui::Key::ArrowUp
                                    | egui::Key::ArrowDown
                                    | egui::Key::Delete
                                    | egui::Key::Escape
                            ) =>
                            {
                                self.queue
                                    .push_back(json!({"cmd":"key","key":format!("{key:?}")}))
                            }
                            _ => (),
                        }
                    }
                }
            }
            let now = ui.input(|i| i.time);
            if !self.waiting && self.open {
                let cmd = self.queue.pop_front().or_else(|| {
                    (self.page.is_some() && self.error.is_empty() && now - self.last > 0.45)
                        .then(|| json!({"cmd":"refresh"}))
                });
                if let Some(mut cmd) = cmd {
                    cmd["web"] = json!(true);
                    cmd["w"] = json!(rect.width() as usize);
                    cmd["h"] = json!(rect.height() as usize);
                    *action = Some(cmd);
                    self.last = now;
                    self.waiting = true;
                }
            }
        });
    }
}
