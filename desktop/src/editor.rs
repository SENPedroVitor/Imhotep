use super::*;
use egui::{Key, Pos2, Rect, Vec2};
#[derive(Default)]
pub struct Editor {
    pub open: bool,
    pub extra: Vec<Value>,
    pub comparison: Option<egui::TextureHandle>,
    pub drag: Option<(Pos2, Value, bool, Value)>,
    pub rulers: bool,
    pub snap: bool,
    message: String,
    file: String,
    tab: usize,
    editing: Value,
    content: String,
    fill: String,
    columns: u32,
}
fn update(id: &Value, changes: Value) -> Value {
    json!({"type":"update_node","id":id,"changes":changes})
}
fn batch(state: &Value, ops: Vec<Value>) -> Option<Value> {
    if ops.is_empty() {
        return None;
    }
    Some(json!({"project":state["project"],"revision":state["revision"],"operations":ops}))
}
impl Editor {
    pub fn panel(
        &mut self,
        ctx: &egui::Context,
        state: &Value,
        id: &Value,
        action: &mut Option<Value>,
    ) {
        let n = layer(state, id);
        if self.editing != *id {
            self.content = text(&n["content"]).into();
            self.fill = text(&n["fill"]).into();
            self.columns = n["columns"].as_u64().unwrap_or(2) as u32;
            self.editing = id.clone();
        }
        if let Some(texture) = self.comparison.as_ref() {
            let mut show = true;
            egui::Window::new("Diferenças em rosa")
                .open(&mut show)
                .show(ctx, |ui| {
                    let size = texture.size_vec2();
                    let scale = (500. / size.x).min(480. / size.y).min(1.);
                    ui.image((texture.id(), size * scale));
                });
            if !show {
                self.comparison = None;
            }
        }
        let mut open = self.open;
        egui::Window::new("Estúdio").open(&mut open).default_width(365.).max_height(560.).vscroll(true).show(ctx,|ui|{
 ui.horizontal_wrapped(|ui|{for(i,v)in ["Editar","Arquivo","Equipe","Revisões"].iter().enumerate(){ui.selectable_value(&mut self.tab,i,*v);}});
 ui.separator();
 let command=|name:&str|Some(json!({"studio":name,"project":state["project"],"revision":state["revision"],"node":id,"page":n["page"]}));
 let apply=|changes|batch(state,vec![update(id,changes)]);
 match self.tab{
 0=>{
 ui.horizontal(|ui|{ui.checkbox(&mut self.rulers,"Réguas");ui.checkbox(&mut self.snap,"Grade de 8 px");});
 if ui.button("+ Nova tela").clicked(){*action=command("add");}
 if n.is_null(){return;}
 section(ui,text(&n["name"]));
 ui.label("Shift + clique seleciona mais camadas. Arraste o canto inferior direito para redimensionar.");
 ui.horizontal(|ui|{
 ui.label("Cor");ui.add(egui::TextEdit::singleline(&mut self.fill).desired_width(96.));
 if ui.button("Aplicar cor").clicked(){
 let mut bindings=n["tokenBindings"].clone();if let Some(o)=bindings.as_object_mut(){o.remove("fill");}
 *action=apply(json!({"fill":self.fill,"tokenBindings":bindings}));}
 });
 if n["type"]=="text"{
 ui.text_edit_multiline(&mut self.content);
 if ui.button("Atualizar texto").clicked(){*action=apply(json!({"text":self.content}));}
 }
 if n["type"]=="frame"{
 section(ui,"Layout");
 ui.horizontal_wrapped(|ui|{for (name,mode) in [("Livre","none"),("Linha","horizontal"),("Coluna","vertical"),("Grade","grid")]{
 if ui.button(name).clicked(){*action=apply(json!({"layout":mode,"columns":self.columns}));}
 }});
 ui.horizontal(|ui|{ui.label("Colunas");ui.add(egui::DragValue::new(&mut self.columns).range(1..=24));ui.weak("Clique em Grade para aplicar");});
 if n["componentMain"]!=true&&ui.button("Criar componente").clicked(){*action=batch(state,vec![json!({"type":"create_component","id":id})]);}
 }
 if !self.extra.is_empty(){
 section(ui,"Alinhar à camada principal");
 ui.horizontal_wrapped(|ui|{for (label,axis) in [("Esquerda","x"),("Topo","y"),("Centro X","cx"),("Centro Y","cy")]{
 if ui.button(label).clicked(){
 let ops=self.extra.iter().map(|other|layer(state,other)).filter(|v|!v.is_null()&&v["parentId"]==n["parentId"]).map(|v|{
 let (key,size)=if axis.ends_with('x'){("x","width")}else{("y","height")};
 let offset=if axis.starts_with('c'){(num(n,size)-num(v,size))/2.}else{0.};
 update(&v["id"],json!({(key):num(n,key)+offset}))
 }).collect();*action=batch(state,ops);
 }
 }});
 }
 section(ui,"Temas");
 for t in list(&state["studio"]["themes"]){
 if ui.button(text(&t["id"])).clicked(){*action=batch(state,vec![json!({"type":"use_theme","id":t["id"]})]);}
 }
 },
 1=>{
 if ui.button("Salvar .imhotep na pasta Design").clicked(){*action=command("save");}
 ui.label("Caminho do arquivo .imhotep");
 ui.text_edit_singleline(&mut self.file);
 if ui.button("Abrir como cópia").clicked(){*action=Some(json!({"studio":"load","file":self.file}));}
 ui.label("O arquivo é uma cópia portátil. Salve novamente depois de editar.");
 },
 2=>{
 ui.label(format!("Seleção: {}",text(&n["name"])));
 ui.text_edit_multiline(&mut self.message);
 ui.horizontal(|ui|{for (cmd,title)in [("comment","Comentar"),("plan","Planejar com Kendrick")]{
 if ui.add_enabled(!self.message.trim().is_empty()&&!n.is_null(),egui::Button::new(title)).clicked(){
 *action=Some(json!({"project":state["project"],"revision":state["revision"],"studio":cmd,"node":id,"text":self.message}));
 self.message.clear();
 }
 }});
 for c in list(&state["studio"]["comments"]).iter().filter(|c|c["nodeId"]==*id&&c["resolved"]!=true){
 ui.label(format!("{} · {}",text(&c["author"]),text(&c["text"])));
 if ui.push_id(text(&c["id"]),|ui|ui.small_button("Resolver")).inner.clicked(){*action=batch(state,vec![json!({"type":"resolve_comment","id":c["id"]})]);}
 }
 section(ui,"Tarefas do projeto");
 for t in list(&state["studio"]["tasks"]){
 ui.label(text(&t["text"]));ui.weak(format!("{} · {} · {}",text(&t["role"]),text(&t["status"]),text(&t["worker"])));
 if t["status"]=="review"{ui.label(text(&t["result"]));ui.push_id(text(&t["id"]),|ui|{ui.horizontal(|ui|{for(a,v)in[(true,"Aprovar"),(false,"Devolver")]{
 if ui.button(v).clicked(){*action=batch(state,vec![json!({"type":"review_task","id":t["id"],"approve":a})]);}
 }});});}
 }
 },
 _=>{
 ui.label(format!("Revisão {} · {} erros · {} avisos",state["revision"],state["lint"]["error"],state["lint"]["warn"]));
 for h in list(&state["history"]){
 if h["revision"]==state["revision"]{continue}
 if ui.button(format!("Comparar com rev. {} · {}",h["revision"],text(&h["author"]))).clicked(){*action=Some(json!({"studio":"compare","project":state["project"],"node":n["root"],"from":h["revision"]}));}
 }
 }
 }
 });
        self.open = open;
    }
    pub fn canvas(
        &mut self,
        ui: &egui::Ui,
        r: &egui::Response,
        state: &Value,
        selected: &mut Value,
        screen: impl Fn(&Value) -> Rect,
        zoom: f32,
        hand: bool,
        action: &mut Option<Value>,
    ) {
        let ctx = ui.ctx();
        let area = r.rect;
        let painter = ui.painter_at(area);
        let layers = list(&state["layers"]);
        let node = layer(state, selected);
        if self.rulers {
            let origin = screen(&json!({"left":0,"top":0})).min;
            for vertical in [false, true] {
                let (offset, len) = if vertical {
                    (origin.y - area.top(), area.height())
                } else {
                    (origin.x - area.left(), area.width())
                };
                let step = (80. / zoom).log10().ceil();
                let units = 10f32.powf(step);
                let spacing = units * zoom;
                let mut x = offset.rem_euclid(spacing);
                while x < len {
                    let pos = area.min
                        + if vertical {
                            egui::vec2(2., x)
                        } else {
                            egui::vec2(x, 2.)
                        };
                    painter.text(
                        pos,
                        egui::Align2::LEFT_TOP,
                        format!("{:.0}", (x - offset) / zoom),
                        egui::FontId::monospace(10.),
                        C::GRAY,
                    );
                    x += spacing;
                }
            }
        }
        if hand || node.is_null() {
            self.drag = None;
            return;
        }
        self.extra.retain(|id| {
            id != selected
                && layer(state, id)["parentId"] == node["parentId"]
                && !layer(state, id).is_null()
        });
        let has = |n: &Value| n["page"] == node["page"];
        let hit = |pos| {
            layers
                .iter()
                .rev()
                .find(|l| has(l) && screen(l).contains(pos))
        };
        for id in &self.extra {
            painter.rect_stroke(
                screen(layer(state, id)),
                4.,
                (1., ACCENT),
                egui::StrokeKind::Outside,
            );
        }
        let rect = screen(node);
        painter.circle(rect.right_bottom(), 4., C::WHITE, (1., ACCENT));
        if r.clicked() {
            if let Some(n) = r.interact_pointer_pos().and_then(hit) {
                if ctx.input(|i| i.modifiers.shift) && n["parentId"] == node["parentId"] {
                    if let Some(k) = self.extra.iter().position(|id| *id == n["id"]) {
                        self.extra.remove(k);
                    } else if n["id"] != *selected {
                        self.extra.push(n["id"].clone())
                    }
                } else {
                    *selected = n["id"].clone();
                    self.extra.clear();
                }
            }
        }
        if r.drag_started() {
            if let Some(start) = ctx.input(|i| i.pointer.press_origin()) {
                let resize = start.distance(rect.right_bottom()) < 10.;
                if resize || rect.contains(start) {
                    self.drag = Some((start, selected.clone(), resize, state["revision"].clone()));
                }
            }
        }
        let mut delta = Vec2::ZERO;
        let mut resize = false;
        let mut commit = false;
        if let Some((start, id, size, rev)) = &self.drag {
            if id != selected || *rev != state["revision"] {
                self.drag = None;
                return;
            }
            resize = *size;
            if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
                delta = (pos - *start) / zoom;
                let step = if self.snap { 8. } else { 1. };
                delta = (delta / step).round() * step;
                let outline = if resize {
                    Rect::from_min_max(
                        rect.min,
                        (rect.max + delta * zoom).max(rect.min + Vec2::splat(1.)),
                    )
                } else {
                    rect.translate(delta * zoom)
                };
                painter.rect_stroke(outline, 0., (1.5, ACCENT), egui::StrokeKind::Outside);
                painter.hline(area.x_range(), outline.top(), (1., ACCENT));
                painter.vline(outline.left(), area.y_range(), (1., ACCENT));
            }
            if r.drag_stopped() {
                commit = true;
                self.drag = None;
            }
        } else if !ctx.wants_keyboard_input() && !ctx.is_using_pointer() {
            ctx.input(|i| {
                for (key, x, y) in [
                    (Key::ArrowLeft, -1., 0.),
                    (Key::ArrowRight, 1., 0.),
                    (Key::ArrowUp, 0., -1.),
                    (Key::ArrowDown, 0., 1.),
                ] {
                    if i.key_pressed(key) {
                        delta = egui::vec2(x, y) * if i.modifiers.shift { 10. } else { 1. };
                        commit = true;
                    }
                }
            });
        }
        if commit && delta != Vec2::ZERO {
            let mut ops = Vec::new();
            for id in std::iter::once(&*selected).chain(self.extra.iter()) {
                let n = layer(state, id);
                let changes = if resize {
                    json!({"width":(num(n,"width")+delta.x).max(1.),"height":(num(n,"height")+delta.y).max(1.)})
                } else {
                    json!({"x":num(n,"x")+delta.x,"y":num(n,"y")+delta.y})
                };
                ops.push(update(id, changes));
            }
            *action = batch(state, ops);
        }
    }
}
