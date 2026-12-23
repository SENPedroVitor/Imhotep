use super::*;
#[derive(Default)]
pub struct Kendrick {
    pub poses: std::collections::HashMap<String, egui::TextureHandle>,
    pub providers: Value,
    pub open: bool,
    pub error: String,
    pub pending: bool,
    pub prompt: String,
    provider: usize,
}
impl Kendrick {
    fn pose(&self, state: &Value) -> &str {
        if !self.error.is_empty() {
            return "attention";
        }
        if self.pending {
            return "working";
        }
        match text(&state["session"]["status"]) {
            "queued" | "thinking" => "thinking",
            "applied" | "completed" => "success",
            "failed" | "interrupted" => "attention",
            "proposed" => "listening",
            _ if self.open => "listening",
            _ if !list(&state["agents"]).is_empty() => "working",
            _ => "idle",
        }
    }
    pub fn card(&mut self, ui: &mut egui::Ui, state: &Value) {
        let (r, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), 82.), egui::Sense::click());
        let painter = ui.painter_at(r);
        painter.rect_filled(
            r,
            21.,
            if response.hovered() {
                C::from_rgb(251, 194, 155)
            } else {
                C::from_rgb(253, 218, 189)
            },
        );
        let pose = self.pose(state);
        let t = ui.input(|i| i.time) as f32;
        if let Some(tex) = self.poses.get(if t < 2. { "greeting" } else { pose }) {
            let c = r.left_center() + egui::vec2(39., (t * 2.1).sin() * 2.);
            painter.image(
                tex.id(),
                egui::Rect::from_center_size(c, egui::Vec2::splat(65.)),
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                C::WHITE,
            );
        }
        let start = r.left_center() + egui::vec2(76., -10.);
        painter.text(
            start,
            egui::Align2::LEFT_CENTER,
            "Kendrick",
            egui::FontId::proportional(18.),
            INK,
        );
        let msg = match pose {
            "working" => "Trabalhando…",
            "thinking" => "Pensando…",
            "success" => "Ver resultado",
            "attention" => "Ver detalhes",
            _ => "Conversar",
        };
        painter.text(
            start + egui::vec2(0., 23.),
            egui::Align2::LEFT_CENTER,
            msg,
            egui::FontId::proportional(13.),
            C::from_rgb(108, 67, 43),
        );
        if response
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            self.open = true;
        }
    }
    pub fn chat(
        &mut self,
        ctx: &egui::Context,
        state: &Value,
        selected: &Value,
        action: &mut Option<Value>,
    ) {
        let s = &state["session"];
        let status = text(&s["status"]);
        let project = &state["project"];
        let providers: Vec<_> = list(&self.providers)
            .iter()
            .filter(|p| p["available"] == true)
            .collect();
        let pose = self.pose(state).to_string();
        egui::Window::new("Kendrick").open(&mut self.open).default_pos([240.,130.]).default_width(370.).max_height(520.).vscroll(true).show(ctx,|ui|{
 ui.horizontal(|ui|{
 if let Some(tex)=self.poses.get(&pose){ui.image((tex.id(),egui::Vec2::splat(56.)));}
 ui.vertical(|ui|{ui.heading("Vamos desenhar?");ui.weak(format!("Seleção: {}",text(&layer(state,selected)["name"])));});
 });
 if !s.is_null(){
 ui.separator();ui.label(T::new(text(&s["prompt"])).strong());
 ui.label(text(&s["message"]));
 if !text(&s["error"]).is_empty(){ui.colored_label(C::DARK_RED,text(&s["error"]));}
 if status=="proposed"{ui.collapsing("Revisar alterações",|ui|{ui.monospace(serde_json::to_string_pretty(&s["operations"]).unwrap_or_default());});}
 if matches!(status,"queued"|"thinking"){ui.spinner();ui.label("Preparando uma resposta…");}
 if matches!(status,"queued"|"thinking"|"proposed"){
 ui.horizontal(|ui|{for (cmd,label) in [("apply","Aplicar proposta"),("cancel","Cancelar")]{
 if cmd=="apply"&&status!="proposed"{continue}
 if ui.add_enabled(!self.pending,egui::Button::new(label)).clicked(){self.pending=true;*action=Some(json!({"kendrick":cmd,"project":project,"id":s["id"]}));}
 }});
 }
 }
 if !self.error.is_empty(){ui.colored_label(C::DARK_RED,&self.error);}
 ui.separator();
 if providers.is_empty(){ui.label("Instale e autentique Codex, Claude Code ou OpenCode no PATH e reinicie o Imhotep.");return;}
 ui.horizontal(|ui|{for(i,p)in providers.iter().enumerate(){ui.selectable_value(&mut self.provider,i,text(&p["name"]));}});
 ui.add(egui::TextEdit::multiline(&mut self.prompt).desired_width(f32::INFINITY).desired_rows(3).hint_text("O que você quer mudar?"));
 ui.weak("O agente selecionado recebe o documento e propõe mudanças para sua aprovação.");
 if ui.add_enabled(!self.pending&&!self.prompt.trim().is_empty()&&!matches!(status,"proposed"|"thinking"|"queued"),egui::Button::new("Enviar ao Kendrick")).clicked(){
 self.pending=true;self.error.clear();*action=Some(json!({"kendrick":"ask","project":project,"body":{"prompt":self.prompt,"provider":providers[self.provider]["id"],"selectionId":selected}}));
 }
 });
    }
}
