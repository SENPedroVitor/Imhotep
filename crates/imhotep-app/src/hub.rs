use super::*;
use base64::Engine;
use iced::widget::column;
use iced::widget::{image, mouse_area, sensor};
use serde_json::Value;
use std::{
    env,
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    time::Instant,
};

#[derive(Clone, Debug)]
pub(super) enum HubMsg {
    Auto,
    Utility(&'static str),
    InstallUpdate(bool),
    File(String),
    Checked(String),
    Go(u8),
    Agent(String),
    Prompt(String),
    Ask,
    Answered(String, String, String),
    Address(String),
    Type(String),
    Web(&'static str),
    Tab(u8),
    Press,
    Drag(iced::Point),
    Release,
    Pick,
    Share,
    Point(iced::Point),
    Size(iced::Size),
    Connect(String),
    Copy(String),
    Skill(usize),
    Ready(String),
}
use HubMsg::*;
struct Draft {
    time: u64,
    arrived: Instant,
    revision: i64,
    project: String,
    layer: Option<Arc<imhotep_canvas::DesignPreview>>,
}

pub(super) struct Hub {
    session: String,
    pub imported: Option<String>,
    draft: Option<Draft>,
    update_status: String,
    updates: bool,
    pub screen: u8,
    previews: HashMap<String, (i64, iced::widget::svg::Handle)>,
    pub cursors: HashMap<String, (f64, f64, f64, f64, Instant)>,
    file: String,
    address: String,
    pub pressed: Option<iced::Point>,
    drop_at: Option<iced::Point>,
    slot: u8,
    picking: bool,
    shared: Option<String>,
    input: String,
    pos: iced::Point,
    size: iced::Size,
    image: Option<image::Handle>,
    note: String,
    client: String,
    skill: usize,
    agents: Vec<String>,
    agent: String,
    prompt: String,
    running: bool,
    logs: HashMap<(String, String), Vec<(bool, String)>>,
    send: mpsc::SyncSender<Value>,
    recv: mpsc::Receiver<Value>,
    last: Instant,
    pub poll: Instant,
    busy: bool,
    config: String,
}
fn browser_loop(data: PathBuf, rx: mpsc::Receiver<Value>, tx: mpsc::Sender<Value>) {
    let base = env::current_exe().unwrap().parent().unwrap().join("engine");
    let mut child = None;
    for mut msg in rx {
        msg["docked"] = true.into();
        let result = (|| -> Result<Value, String> {
            if child.is_none() {
                let mut cmd = if base.join("scripts/native-browser.mjs").exists() {
                    let mut c =
                        Command::new(base.join(if cfg!(windows) { "bun.exe" } else { "bun" }));
                    c.current_dir(&base);
                    c
                } else {
                    let mut c = Command::new("bun");

                    c.current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."));
                    c
                };
                cmd.arg("scripts/native-browser.mjs")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::piped());
                #[cfg(windows)]
                {
                    use std::os::windows::process::CommandExt;
                    cmd.creation_flags(0x08000000);
                }
                let mut c = cmd
                    .spawn()
                    .map_err(|e| format!("Motor do navegador indisponível • {e}"))?;
                let reader = BufReader::new(c.stdout.take().unwrap());
                child = Some((c, reader));
            }
            let (c, r) = child.as_mut().unwrap();
            writeln!(c.stdin.as_mut().unwrap(), "{msg}").map_err(|e| e.to_string())?;
            let mut line = String::new();
            r.read_line(&mut line).map_err(|e| e.to_string())?;
            serde_json::from_str(&line).map_err(|_| "Navegador encerrado".into())
        })();
        let reply = result.unwrap_or_else(|e| {
            if let Some((mut c, _)) = child.take() {
                let _ = c.kill();
                let _ = c.wait();
            }
            json!({"id":msg["id"],"error":e})
        });
        let reply = if let Some(src) = reply["reference"].as_str() {
            let save = || -> Result<Value, String> {
                let store = SqliteStore::open(&data).map_err(|e| e.to_string())?;
                let project = msg["project"].as_str().ok_or("Projeto ausente")?;
                let rec = store.get(project).map_err(|e| e.to_string())?;
                let page = msg["page"].as_str().ok_or("Página ausente")?;
                let x = rec
                    .document
                    .nodes
                    .iter()
                    .filter(|n| n.parent_id.is_none())
                    .map(|n| n.x + n.width + 64.)
                    .fold(0., f64::max);
                let mut frame = Node::new_frame("Referência web", x, 0., 400., 696.);
                frame.page_id = Some(page.into());
                frame.fill = Some("#FFFFFF".into());
                let mut img = Node::new_rect("Captura", 0., 0., 400., 640.);
                img.node_type = NodeType::Image;
                img.src = Some(src.to_owned());
                let host = reply["host"].as_str().unwrap_or("Web");
                let mut label = Node::new_text("Origem", 16., 656., 368., 28., host);
                for child in [&mut img, &mut label] {
                    child.parent_id = Some(frame.id.clone());
                    child.page_id = frame.page_id.clone();
                }
                let result = store
                    .mutate(
                        project,
                        &imhotep_storage::MutateRequest {
                            base_revision: msg["revision"].as_i64().ok_or("Revisão ausente")?,
                            operation_id: new_id(),
                            author: "Referências".into(),
                            operations: Some(
                                (if msg["cmd"] == "dragImage" {
                                    img.parent_id = None;
                                    img.name = format!("Imagem · {host}");
                                    img.x = msg["worldX"].as_f64().ok_or("x")?;
                                    img.y = msg["worldY"].as_f64().ok_or("y")?;
                                    img.width = reply["width"].as_f64().ok_or("largura")?;
                                    img.height = reply["height"].as_f64().ok_or("altura")?;
                                    vec![img]
                                } else {
                                    vec![frame, img, label]
                                })
                                .into_iter()
                                .map(|node| Operation::CreateNode { node })
                                .collect(),
                            ),
                            restore_revision: None,
                            spec: None,
                        },
                    )
                    .map_err(|e| e.to_string())?;
                Ok(
                    json!({"title":format!("Referência salva em {} · revisão {}",rec.name,result.revision)}),
                )
            };
            save().unwrap_or_else(|e| json!({"error":e}))
        } else {
            reply
        };
        let reply = if let Some(html) = reply["html"].as_str() {
            let import = || -> Result<String, String> {
                let doc = imhotep_mcp::import_source(html.as_bytes(), "html", 400, 640)?;
                let store = SqliteStore::open(&data).map_err(|e| e.to_string())?;
                store
                    .create("Captura web", Some(doc))
                    .map(|r| r.id)
                    .map_err(|e| e.to_string())
            };
            match import() {
                Ok(id) => json!({"imported":id,"title":"Captura criada"}),
                Err(e) => json!({"error":e}),
            }
        } else {
            reply
        };
        if tx.send(reply).is_err() {
            break;
        }
    }
    if let Some((mut c, _)) = child {
        drop(c.stdin.take());
        let _ = c.wait();
    }
}
fn clients() -> Vec<String> {
    let path = env::var_os("PATH").unwrap_or_default();
    ["codex", "claude", "opencode"]
        .into_iter()
        .filter(|n| {
            env::split_paths(&path).any(|p| {
                let names = if cfg!(windows) {
                    vec![".exe", ".cmd", ".bat"]
                } else {
                    vec![""]
                };
                names
                    .iter()
                    .any(|ext| p.join(format!("{n}{ext}")).is_file())
            })
        })
        .map(String::from)
        .collect()
}
fn command_args(data: &Path) -> Vec<String> {
    vec![
        env::current_exe().unwrap().display().to_string(),
        "--data-dir".into(),
        data.canonicalize()
            .unwrap_or_else(|_| data.into())
            .display()
            .to_string(),
        "mcp".into(),
    ]
}
fn configure(which: String, data: PathBuf) -> String {
    if which == "codex" {
        let args = command_args(&data);
        let servers = Command::new("codex")
            .args(["mcp", "list", "--json"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .and_then(|o| serde_json::from_slice::<Vec<Value>>(&o.stdout).ok());
        let Some(servers) = servers else {
            return "Não foi possível conferir os servidores. Tente imhotep codex no terminal."
                .into();
        };
        if let Some(server) = servers.iter().find(|v| v["name"] == "imhotep") {
            if server["enabled"] == true
                && server["transport"]["command"] == args[0]
                && server["transport"]["args"] == json!(&args[1..])
            {
                return "O Codex já está configurado para esta instalação e pasta de dados.".into();
            }
            return "Outra configuração foi preservada. Execute imhotep codex para usar esta instalação na sessão.".into();
        }
    }
    let mut cmd = Command::new(&which);
    if which == "codex" {
        cmd.args(["mcp", "add", "imhotep", "--"]);
    } else {
        cmd.args(["mcp", "add", "--scope", "user", "imhotep", "--"]);
    }
    match cmd.args(command_args(&data)).output() {
        Ok(r) if r.status.success() => {
            format!("{which} configurado. Reabra a sessão para ativar o MCP.")
        }
        Ok(r) => String::from_utf8_lossy(&r.stderr)
            .chars()
            .take(220)
            .collect(),
        Err(e) => e.to_string(),
    }
}
impl Hub {
    pub fn preview(
        &self,
        project: &str,
        revision: i64,
    ) -> Option<Arc<imhotep_canvas::DesignPreview>> {
        let draft = self.draft.as_ref()?;
        if draft.project != project
            || draft.revision != revision
            || draft.arrived.elapsed().as_secs() >= 30
        {
            return None;
        }
        draft.layer.clone()
    }

    pub fn new(data: &Path) -> Self {
        let (send, rx) = mpsc::sync_channel(4);
        let (tx, recv) = mpsc::channel();
        let data_dir = data.to_owned();
        std::thread::spawn(move || browser_loop(data_dir, rx, tx));
        let args = command_args(data);
        let config =
            json!({"mcpServers":{"imhotep":{"command":args[0],"args":&args[1..]}}}).to_string();
        Self {
            update_status: String::new(),
            updates: data.join("auto-download").is_file(),
            screen: 1,
            session: new_id(),
            previews: HashMap::new(),
            file: String::new(),
            address: String::new(),
            pressed: None,
            drop_at: None,
            slot: 0,
            picking: false,
            shared: None,
            input: String::new(),
            pos: iced::Point::ORIGIN,
            size: iced::Size::new(400., 640.),
            image: None,
            note: String::new(),
            client: "Aguardando cliente MCP".into(),
            agent: clients().into_iter().next().unwrap_or_default(),
            agents: clients(),
            prompt: String::new(),
            running: false,
            logs: HashMap::new(),
            send,
            recv,
            last: Instant::now(),
            poll: Instant::now(),
            imported: None,
            draft: None,
            busy: false,
            config,
            cursors: HashMap::new(),
            skill: 0,
        }
    }
    fn queue(&mut self, mut msg: Value) {
        msg["slot"] = self.slot.into();
        if self.busy {
            return;
        }
        if self.send.try_send(msg).is_ok() {
            self.note = "Carregando…".into();
            self.busy = true;
        } else {
            self.note = "Falha ao iniciar navegador".into()
        }
    }
    pub fn previews(&mut self, store: &SqliteStore, projects: &[ProjectMeta]) {
        if self.screen != 1 {
            return;
        }
        for item in projects
            .iter()
            .filter(|p| self.previews.get(&p.id).map(|item| item.0) != Some(p.revision))
            .take(2)
            .cloned()
            .collect::<Vec<_>>()
        {
            if let Ok(record) = store.get(&item.id) {
                let svg = imhotep_export::svg::render_svg_body(&record.document, None);
                self.previews.insert(
                    item.id,
                    (
                        record.revision,
                        iced::widget::svg::Handle::from_memory(svg.into_bytes()),
                    ),
                );
            }
        }
    }
    pub fn cursor(&mut self, name: String, r: &ComputedRect) {
        let target = (r.x + r.width.min(60.) / 2., r.y + r.height.min(50.) / 2.);
        let from = self
            .cursors
            .get(&name)
            .map(|v| (v.2, v.3))
            .unwrap_or((target.0 + 42., target.1 + 24.));
        self.cursors
            .insert(name, (from.0, from.1, target.0, target.1, Instant::now()));
    }
    pub fn points(&self) -> Vec<(String, f64, f64)> {
        self.cursors
            .iter()
            .map(|(name, (x, y, a, b, t))| {
                let k = 1. - (1. - (t.elapsed().as_secs_f64() / 0.28).min(1.)).powi(3);
                (name.clone(), x + (a - x) * k, y + (b - y) * k)
            })
            .collect()
    }
}
impl StudioApp {
    pub(super) fn hub_tick(&mut self) {
        let dir = self.data_dir.join("bridge");
        let h = &mut self.hub;
        h.cursors.retain(|_, v| v.4.elapsed().as_secs() < 5);
        if let Ok(v) = h.recv.try_recv() {
            h.imported = v["imported"].as_str().map(String::from);
            h.busy = false;
            if v["empty"] == true {
                h.image = None;
            }
            if v["results"]["colors"].is_array() && !v["id"].is_string() {
                let _ = fs::create_dir_all(self.data_dir.join("design"));
                let _ = fs::write(
                    self.data_dir
                        .join("design")
                        .join(format!("{}.web.json", self.project_id)),
                    v["results"].to_string(),
                );
            }
            h.note = v["error"]
                .as_str()
                .or(v["title"].as_str())
                .unwrap_or_default()
                .into();
            if let Some(url) = v["url"].as_str() {
                h.address = url.into()
            }
            if let Some(bytes) = v["png"]
                .as_str()
                .and_then(|s| base64::engine::general_purpose::STANDARD.decode(s).ok())
            {
                h.image = Some(image::Handle::from_bytes(bytes))
            }
            if let Some(id) = v["id"].as_str() {
                let tmp = dir.join(format!("{id}.partial"));
                let result = if v["error"].is_string() {
                    json!({"error":v["error"]})
                } else {
                    v["results"].clone()
                };
                let _ = fs::write(&tmp, result.to_string())
                    .and_then(|_| fs::rename(tmp, dir.join(format!("reply-{id}.json"))));
            }
        }
        if h.last.elapsed().as_millis() < 180 {
            return;
        }
        h.last = Instant::now();
        for entry in fs::read_dir(&dir).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Some((kind, id)) = name.strip_suffix(".json").and_then(|s| s.split_once('-'))
            else {
                continue;
            };
            if !matches!(
                kind,
                "probe"
                    | "answer"
                    | "jsx"
                    | "activity"
                    | "cursor"
                    | "hello"
                    | "pins"
                    | "view"
                    | "reply"
            ) || id.len() != 36
                || !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
            {
                continue;
            }
            let age = entry
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|m| m.elapsed().ok())
                .unwrap_or_default()
                .as_secs();
            if age
                > match kind {
                    "jsx" => 30,
                    "probe" | "answer" => 4,
                    "activity" => 5,
                    "pins" | "view" => 23,
                    "cursor" => 5,
                    "hello" => 120,
                    _ => 60,
                }
            {
                let _ = fs::remove_file(path);
                continue;
            }
            if kind == "probe" {
                let Ok(bytes) = fs::read(&path) else { continue };
                let Ok(req) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                if !req["sessionId"].is_null() && req["sessionId"] != h.session {
                    continue;
                }
                let open = matches!(h.screen, 0 | 2);
                let target = open
                    && req["projectId"] == self.project_id
                    && req["pageId"] == self.active_page
                    && req["sessionId"] == h.session;
                if target && req["revision"].as_i64().is_some_and(|r| r > self.revision) {
                    continue;
                }
                if fs::remove_file(&path).is_err() {
                    continue;
                }
                let mut confirmed = false;
                if target {
                    if let Some(frame) = req["frameId"].as_str() {
                        if self.document.node(frame).is_some_and(|n| {
                            n.page_id.as_ref() == Some(&self.active_page)
                                && n.node_type == NodeType::Frame
                        }) {
                            if let Some(r) = self.layout.get(frame) {
                                self.camera
                                    .fit_bounds(r.x, r.y, r.right(), r.bottom(), 760., 580.);
                                self.selected.clear();
                                self.selected.insert(frame.to_owned());
                                confirmed = true;
                            }
                        }
                    }
                }
                let reply = if open {
                    json!({"editorOpen":true,"sessionId":h.session,"projectId":self.project_id,"name":self.document.name,"pageId":self.active_page,"baseRevision":self.revision,"selection":self.selected,"confirmed":confirmed})
                } else {
                    json!({"editorOpen":false,"hint":"Abra um canvas no editor"})
                };
                let tmp = dir.join(format!("answer-{id}.tmp"));
                let _ = fs::write(&tmp, reply.to_string())
                    .and_then(|_| fs::rename(tmp, dir.join(format!("answer-{id}.json"))));
                if confirmed {
                    self.sync_inspector();
                    return;
                }
                continue;
            }
            if kind == "answer" {
                continue;
            }
            if kind == "reply" || matches!(kind, "pins" | "view") && h.busy {
                continue;
            }
            let Ok(data) = fs::read(&path) else { continue };
            if fs::remove_file(&path).is_err() {
                continue;
            }
            let Ok(v) = serde_json::from_slice::<Value>(&data) else {
                continue;
            };
            match kind {
                "jsx" if v["project"] == self.project_id && v["revision"] == self.revision => {
                    let Some(time) = v["time"].as_u64() else {
                        continue;
                    };
                    if h.draft.as_ref().is_some_and(|d| d.time >= time) {
                        continue;
                    }
                    let layer = if v["nodes"].is_null() {
                        None
                    } else {
                        let Ok(nodes) = serde_json::from_value::<Vec<Node>>(v["nodes"].clone())
                        else {
                            continue;
                        };
                        if nodes.is_empty() || nodes.len() > 512 {
                            continue;
                        }
                        let mut doc = Document::blank("Prévia JSX");
                        doc.nodes = nodes;
                        doc.pages = self.document.pages.clone();
                        let Ok(document) = imhotep_core::validate_document(doc) else {
                            continue;
                        };
                        let layout = compute_layout(&document);
                        if let Some(rect) = document.nodes.last().and_then(|n| layout.get(&n.id)) {
                            h.cursor(
                                v["author"]
                                    .as_str()
                                    .unwrap_or("Kendrick")
                                    .chars()
                                    .take(32)
                                    .collect(),
                                rect,
                            );
                        }
                        Some(Arc::new(imhotep_canvas::DesignPreview { document, layout }))
                    };
                    h.draft = Some(Draft {
                        time,
                        arrived: Instant::now(),
                        project: self.project_id.clone(),
                        revision: self.revision,
                        layer,
                    });
                }
                "activity" if v["project"].is_null() || v["project"] == self.project_id => {
                    self.presence.event(&v)
                }
                "hello" => {
                    h.client = format!(
                        "Último cliente MCP • {}",
                        v["client"].as_str().unwrap_or("agente")
                    )
                }
                "view" => {
                    if h.shared.as_deref() != Some(self.project_id.as_str())
                        || h.screen != 2
                        || v["project"] != self.project_id
                    {
                        let _ = fs::write(
                            dir.join(format!("reply-{id}.json")),
                            json!({"error":"Abra o navegador e ative Compartilhar IA nesta aba."})
                                .to_string(),
                        );
                    } else {
                        h.queue(json!({"cmd":v["action"],"x":v["x"],"y":v["y"],"dy":v["dy"],"id":id,"shared":true}));
                    }
                }
                "pins" => {
                    h.shared = None;
                    h.screen = 2;
                    h.address = v["query"].as_str().unwrap_or_default().into();
                    h.queue(json!({"id":id,"query":v["query"]}));
                }
                "cursor" if v["project"] == self.project_id => {
                    if let Some(r) = self.layout.get(v["node"].as_str().unwrap_or("")) {
                        h.cursor(v["author"].as_str().unwrap_or("IA").into(), r)
                    }
                }
                _ => {}
            }
        }
    }
    pub(super) fn hub_event(&mut self, msg: HubMsg) -> Task<Message> {
        let h = &mut self.hub;
        match msg {
            Checked(s) => h.update_status = s,
            File(path) => h.file = path,
            InstallUpdate(back) => {
                let dir = self.data_dir.clone();
                h.update_status = "Preparando…".into();
                return Task::perform(
                    async move {
                        crate::updates::install(&dir, back)
                            .map(|_| {
                                "Processo concluído. Reabra pelo lançador original.".to_string()
                            })
                            .unwrap_or_else(|e| e.to_string())
                    },
                    |s| Message::Hub(Checked(s)),
                );
            }
            Utility(action) => {
                let run = || -> Result<String, Box<dyn std::error::Error>> {
                    let store = SqliteStore::open(&self.data_dir)?;
                    match action {
                        "install" => Ok(format!(
                            "Extensão instalada: {}",
                            imhotep_mcp::studio::install(&store, Path::new(h.file.trim()))?
                        )),
                        "design" => {
                            let _ = imhotep_mcp::studio::design(&store, &self.project_id, None)?;
                            Ok(format!("design/{}/DESIGN.md salvo", self.project_id))
                        }
                        "recover" => {
                            let file = fs::read_dir(self.data_dir.join("recovery"))?
                                .flatten()
                                .filter(|e| e.path().extension().is_some_and(|s| s == "sqlite"))
                                .max_by_key(|e| e.metadata().and_then(|m| m.modified()).ok())
                                .ok_or("Sem backup de inicialização")?;
                            let copy = store.recover_copy(&file.path(), &self.project_id)?;
                            Ok(format!("Cópia restaurada em Canvases: {}", copy.name))
                        }
                        "template" => {
                            let plugin = imhotep_mcp::studio::plugins(&store)
                                .into_iter()
                                .find(|v| v["id"] == h.file.trim())
                                .ok_or("Informe o ID da extensão")?;
                            let doc: Document = serde_json::from_value(plugin["template"].clone())?;
                            Ok(format!(
                                "Canvas criado: {}",
                                store.create(&doc.name.clone(), Some(doc))?.name
                            ))
                        }
                        _ => Ok(format!(
                            "{} · Agentes detectados: {} · Pacotes: {}",
                            crate::cli::doctor(&store),
                            clients().join(", "),
                            imhotep_mcp::studio::plugins(&store)
                                .iter()
                                .filter_map(|e| e["id"].as_str())
                                .collect::<Vec<_>>()
                                .join(", ")
                        )),
                    }
                };
                h.note = run().unwrap_or_else(|e| e.to_string());
            }

            Auto => {
                let path = self.data_dir.join("auto-download");
                if h.updates {
                    if fs::remove_file(path).is_ok() {
                        h.updates = false;
                        h.update_status.clear()
                    }
                } else if fs::write(path, b"enabled").is_ok() {
                    h.updates = true;
                    h.update_status = "Buscando versão…".into();
                    return check_update(self.data_dir.clone());
                } else {
                    h.update_status = "Falha ao salvar preferência".into()
                }
            }
            Tab(slot) => {
                if !h.busy {
                    h.slot = slot;
                    h.image = None;
                    h.address.clear();
                    h.input.clear();
                    h.picking = false;
                    h.shared = None;
                    h.queue(json!({"cmd":"switch"}))
                }
            }
            Press => {
                if !h.busy {
                    h.pressed = Some(h.pos);
                    h.drop_at = None;
                }
            }
            Drag(pos) => {
                if h.pressed.is_some() {
                    h.drop_at = Some(pos)
                }
            }
            Release => {
                let Some(start) = h.pressed.take() else {
                    return Task::none();
                };
                if h.screen != 2 {
                    return Task::none();
                }
                h.pos = start;
                let point = h.drop_at.take().map(|p| (p.x - 249., p.y - 41.));
                if let Some((x, y)) = point.filter(|(x, y)| {
                    *x >= 0.
                        && *y >= 0.
                        && *x < self.presence.viewport.width
                        && *y < self.presence.viewport.height
                }) {
                    let (wx, wy) = self.camera.screen_to_world(x as f64, y as f64);
                    let scale = (h.size.width / 400.).min(h.size.height / 640.).max(0.001);
                    h.queue(json!({"cmd":"dragImage","x":(start.x-h.size.width/2.)/scale+200.,"y":(start.y-h.size.height/2.)/scale+320.,"project":self.project_id,"page":self.active_page,"revision":self.revision,"worldX":wx,"worldY":wy}));
                } else {
                    return self.hub_event(Web("click"));
                }
            }
            Pick => h.picking = !h.picking,
            Share => {
                h.shared = if h.shared.is_some() {
                    None
                } else {
                    Some(self.project_id.clone())
                }
            }
            Go(i) => {
                h.shared = None;
                h.screen = i;
                if i == 3 {
                    h.agents = clients();
                    if !h.agents.contains(&h.agent) {
                        h.agent = h.agents.first().cloned().unwrap_or_default()
                    }
                    h.note.clear();
                }
            }
            Prompt(s) => h.prompt = s,
            Agent(s) => h.agent = s,
            Ask => {
                if h.running || h.agent.is_empty() || h.prompt.trim().is_empty() {
                    return Task::none();
                }
                let id = self.project_id.clone();
                let agent = h.agent.clone();
                let prompt = std::mem::take(&mut h.prompt);
                h.logs
                    .entry((id.clone(), agent.clone()))
                    .or_default()
                    .push((true, prompt.clone()));
                h.running = true;
                let dir = self.data_dir.clone();
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                let args = (id.clone(), agent.clone());
                std::thread::spawn(move || {
                    let _ = tx.send(talk(dir, args.0, args.1, prompt).unwrap_or_else(|e| e));
                });
                return Task::perform(
                    async move { rx.await.unwrap_or_else(|_| "Sessão encerrada".into()) },
                    move |s| Message::Hub(Answered(id.clone(), agent.clone(), s)),
                );
            }
            Answered(id, a, s) => {
                h.running = false;
                let log = h.logs.entry((id, a)).or_default();
                log.push((false, s));
                if log.len() > 40 {
                    log.drain(..2);
                }
            }
            Address(s) => h.address = s,
            Type(s) => h.input = s,
            Point(p) => h.pos = p,
            Size(s) => h.size = s,
            Skill(i) => h.skill = i,
            Copy(s) => {
                h.note = "Configuração copiada".into();
                return iced::clipboard::write(s);
            }
            Connect(s) => {
                let data = self.data_dir.clone();
                h.note = "Registrando servidor MCP…".into();
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let _ = tx.send(configure(s, data));
                });
                return Task::perform(async move { rx.await.unwrap_or_default() }, |s| {
                    Message::Hub(Ready(s))
                });
            }
            Ready(s) => h.note = s,
            Web(cmd) => {
                if h.busy {
                    return Task::none();
                }
                let scale = (h.size.width / 400.).min(h.size.height / 640.).max(0.001);
                let x = (h.pos.x - h.size.width / 2.) / scale + 200.;
                let y = (h.pos.y - h.size.height / 2.) / scale + 320.;
                if cmd == "click" && (!(0.0..400.).contains(&x) || !(0.0..640.).contains(&y)) {
                    return Task::none();
                }
                if matches!(cmd, "go" | "pins" | "closeTab") {
                    h.shared = None;
                }
                let cmd = if h.picking && cmd == "click" {
                    h.picking = false;
                    "pick"
                } else {
                    cmd
                };
                let mut msg = json!({"cmd":cmd,"url":h.address,"x":x,"y":y});
                match cmd {
                    "reference" => {
                        msg = json!({"cmd":cmd,"project":self.project_id,"page":self.active_page,"revision":self.revision})
                    }
                    "pins" => {
                        h.shared = None;
                        if h.address.trim().is_empty() {
                            h.note = "Digite um termo de busca".into();
                            return Task::none();
                        }
                        msg = json!({"query":h.address})
                    }
                    "up" | "down" => {
                        msg =
                            json!({"cmd":"scroll","x":200,"y":300,"dy":if cmd=="up"{-480}else{480}})
                    }
                    "type" => msg["chars"] = std::mem::take(&mut h.input).into(),
                    "enter" => msg = json!({"cmd":"key","key":"Enter"}),
                    _ => {}
                }
                h.queue(msg)
            }
        }
        Task::none()
    }
}
fn pill(label: &str, msg: HubMsg, p: Palette, active: bool) -> Element<'static, Message> {
    button(text(label.to_owned()).size(13))
        .padding([8, 13])
        .style(pill_button_style(p, active))
        .on_press(Message::Hub(msg))
        .into()
}
impl StudioApp {
    pub(super) fn browser_panel(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let page: Element<Message> = if let Some(img) = &h.image {
            sensor(
                mouse_area(
                    image(img.clone())
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .content_fit(iced::ContentFit::Contain),
                )
                .on_scroll(|delta| {
                    use iced::mouse::ScrollDelta::*;
                    let (Lines { y, .. } | Pixels { y, .. }) = delta;
                    Message::Hub(Web(if y > 0. { "up" } else { "down" }))
                })
                .on_move(|v| Message::Hub(Point(v)))
                .on_press(Message::Hub(Press)),
            )
            .on_show(|s| Message::Hub(Size(s)))
            .on_resize(|s| Message::Hub(Size(s)))
            .into()
        } else {
            container(
                text("Pesquise no Pinterest ou abra uma página de referência.").color(p.text_muted),
            )
            .center(Length::Fill)
            .into()
        };

        let action = |title: &'static str, cmd| {
            button(text(title).size(12))
                .padding([6, 8])
                .style(pill_button_style(p, false))
                .on_press(Message::Hub(Web(cmd)))
        };
        container(
            column![
                row![
                    text("Navegador").size(16),
                    space::horizontal(),
                    pill("Fechar", Go(0), p, false)
                ]
                .align_y(Alignment::Center),
                row![
                    pill("1", Tab(0), p, h.slot == 0),
                    pill("2", Tab(1), p, h.slot == 1),
                    pill("3", Tab(2), p, h.slot == 2),
                    action("Limpar", "closeTab"),
                    pill(
                        if h.shared.is_some() {
                            "Parar IA"
                        } else {
                            "Compartilhar IA"
                        },
                        Share,
                        p,
                        h.shared.is_some()
                    )
                ]
                .spacing(4),
                row![
                    text_input("URL ou busca no Pinterest", &h.address)
                        .size(13)
                        .on_input(|s| Message::Hub(Address(s)))
                        .on_submit(Message::Hub(Web("go")))
                        .padding(8),
                    action("Abrir", "go")
                ]
                .spacing(4),
                row![
                    action("Voltar", "back"),
                    action("Avançar", "next"),
                    action("Atualizar", "reload"),
                    action("Pinterest", "pins"),
                    action("Estilos", "styles")
                ]
                .spacing(5),
                page,
                row![
                    action("Subir", "up"),
                    action("Descer", "down"),
                    text_input("Digitar na página", &h.input)
                        .size(12)
                        .on_input(|s| Message::Hub(Type(s)))
                        .on_submit(Message::Hub(Web("type"))),
                    action("Inserir", "type"),
                    action("Enter", "enter")
                ]
                .spacing(4),
                row![
                    pill(
                        if h.picking { "Cancele" } else { "Recorte" },
                        Pick,
                        p,
                        h.picking
                    ),
                    action("Canvas", "capture"),
                    action("Página inteira", "full"),
                    action("Referência", "reference")
                ]
                .spacing(4),
                text(h.note.chars().take(54).collect::<String>())
                    .size(12)
                    .color(p.text_muted)
            ]
            .spacing(8)
            .height(Length::Fill),
        )
        .width(424)
        .height(Length::Fill)
        .padding(12)
        .style(move |_| container::Style {
            background: Some(p.bg_panel.into()),
            ..Default::default()
        })
        .into()
    }
    pub(super) fn hub_view(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let nav = row![
            text("●").size(12).color(crate::theme::BRAND),
            text("Imhotep").size(23).color(p.text_primary),
            space::horizontal(),
            pill("Canvases", Go(1), p, h.screen == 1),
            pill("Navegador", Go(2), p, h.screen == 2),
            pill("Agentes e skills", Go(3), p, h.screen == 3),
            pill("Voltar ao editor", Go(0), p, false)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let body: Element<Message> = match h.screen {
            3 => {
                let mut items=column![text("Ponte com agentes").size(30),text(&h.client).color(p.accent),text("Conecte uma vez e reinicie o cliente. Use o mesmo diretório de dados nas sessões locais.").size(14)].spacing(15);
                items = items
                    .push(pill(
                        if h.updates {
                            "Desativar download automático"
                        } else {
                            "Baixar atualizações ao iniciar"
                        },
                        Auto,
                        p,
                        h.updates,
                    ))
                    .push(text(&h.update_status).size(12))
                    .push(
                        row![
                            pill("Atualizar portátil", InstallUpdate(false), p, false),
                            pill("Voltar à base", InstallUpdate(true), p, false),
                            pill("Diagnóstico", Utility("doctor"), p, false),
                            pill("Recuperar cópia", Utility("recover"), p, false)
                        ]
                        .spacing(6),
                    )
                    .push(
                        row![
                            text_input("Caminho da extensão JSON ou ID do modelo", &h.file)
                                .on_input(|s| Message::Hub(File(s)))
                                .padding(8),
                            pill("Instalar", Utility("install"), p, true),
                            pill("Usar modelo", Utility("template"), p, false),
                            pill("Gerar DESIGN.md", Utility("design"), p, false)
                        ]
                        .spacing(6),
                    );
                for agent in &h.agents {
                    let a = if agent == "opencode" {
                        let args = command_args(&self.data_dir);
                        Copy(json!({"mcp":{"imhotep":{"type":"local","command":args,"enabled":true}}}).to_string())
                    } else {
                        Connect(agent.clone())
                    };
                    items = items.push(
                        row![
                            text(format!("{}   •   disponível no PATH", agent)).size(15),
                            space::horizontal(),
                            pill(
                                if agent == "opencode" {
                                    "Copiar configuração"
                                } else {
                                    "Registrar MCP"
                                },
                                a,
                                p,
                                true
                            )
                        ]
                        .align_y(Alignment::Center),
                    );
                }
                if h.agents.is_empty() {
                    items = items.push(
                        text("Nenhuma CLI detectada no PATH. Use a configuração manual.").size(14),
                    );
                }
                items = items
                    .push(
                        row![
                            pill(
                                "Copiar JSON para Claude Desktop",
                                Copy(h.config.clone()),
                                p,
                                false
                            ),
                            pill(
                                "Copiar TOML para Codex",
                                Copy(format!(
                                    "[mcp_servers.imhotep]\ncommand = {}\nargs = {}",
                                    json!(command_args(&self.data_dir)[0]),
                                    json!(&command_args(&self.data_dir)[1..])
                                )),
                                p,
                                false
                            )
                        ]
                        .spacing(10),
                    )
                    .push(text(&h.note).size(13))
                    .push(rule::horizontal(1))
                    .push(text("Skills de design").size(24));
                let mut tabs = Row::new().spacing(8);
                for (i, (title, _)) in imhotep_mcp::SKILLS.iter().enumerate() {
                    tabs = tabs.push(pill(title, Skill(i), p, h.skill == i))
                }
                items = items.push(tabs).push(
                    text(
                        imhotep_mcp::SKILLS[h.skill]
                            .1
                            .split("---")
                            .nth(2)
                            .unwrap_or("")
                            .trim(),
                    )
                    .size(16),
                );
                scrollable(items.padding(16)).into()
            }
            _ => {
                let mut items = column![
                    row![
                        text("Meus canvases").font(crate::theme::EDITORIAL).size(38),
                        space::horizontal(),
                        button(text("+  Novo canvas").size(14))
                            .style(pill_button_style(p, true))
                            .padding([11, 18])
                            .on_press(Message::NewProject)
                    ]
                    .align_y(Alignment::Center),
                    text("Arraste um arquivo HTML, FIG, JAM, SVG, PEN ou Imhotep para abrir um novo projeto.").size(13),
                    text(self.status.clone()).size(12).color(p.text_muted),
                    text(format!(
                        "{} projetos locais    /    {}",
                        self.projects.len(),
                        h.client
                    ))
                    .color(p.text_muted)
                    .size(13),
                    rule::horizontal(1)
                ]
                .spacing(16);
                for chunk in self.projects.chunks(3) {
                    let mut cards = Row::new().spacing(14);
                    for proj in chunk {
                        let selected = proj.id == self.project_id;
                        let title = proj.name.chars().take(42).collect::<String>();
                        let preview: Element<Message> = match h.previews.get(&proj.id) {
                            Some((_, handle)) => iced::widget::svg(handle.clone())
                                .width(Length::Fill)
                                .height(128)
                                .into(),
                            None => space::vertical().height(128).into(),
                        };
                        let card = column![
                            row![
                                icons::page(24., crate::theme::BRAND),
                                space::horizontal(),
                                text(format!("Rev. {}", proj.revision))
                                    .size(12)
                                    .color(p.text_muted)
                            ],
                            preview,
                            text(title)
                                .font(crate::theme::EDITORIAL)
                                .size(24)
                                .color(p.text_primary),
                            text(
                                proj.updated_at
                                    .chars()
                                    .take(16)
                                    .collect::<String>()
                                    .replace('T', " ")
                            )
                            .size(12)
                            .color(p.text_secondary)
                        ]
                        .spacing(8);
                        cards = cards.push(
                            button(card)
                                .width(Length::FillPortion(1))
                                .padding(22)
                                .style(move |_, status| button::Style {
                                    background: Some(
                                        if status == button::Status::Hovered {
                                            p.bg_hover
                                        } else {
                                            p.bg_panel
                                        }
                                        .into(),
                                    ),
                                    border: iced::Border {
                                        color: if selected {
                                            crate::theme::BRAND
                                        } else {
                                            p.border
                                        },
                                        width: 1.,
                                        radius: 15.into(),
                                    },
                                    ..Default::default()
                                })
                                .on_press(Message::SwitchProject(proj.id.clone())),
                        );
                    }
                    for _ in chunk.len()..3 {
                        cards = cards.push(space::horizontal().width(Length::FillPortion(1)))
                    }
                    items = items.push(cards);
                }
                scrollable(items.padding(18)).into()
            }
        };
        container(column![nav, rule::horizontal(1).style(hairline_rule_style(p)), body].spacing(17))
            .style(header_style(p))
            .padding(22)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
fn answer(v: &Value) -> Option<String> {
    let s = match v["type"].as_str()? {
        "item.completed" if v["item"]["type"] == "agent_message" => v["item"]["text"].as_str(),
        "result" => v["result"].as_str(),
        "text" => v["part"]["text"].as_str(),
        "error" => v["message"].as_str(),
        _ => None,
    }?;
    Some(s.chars().take(6000).collect())
}
fn talk(dir: PathBuf, id: String, agent: String, prompt: String) -> Result<String, String> {
    let mut cmd = Command::new(env::current_exe().map_err(|e| e.to_string())?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .arg("--data-dir")
        .arg(dir)
        .args(["cli", "harness", &id, "--agent", &agent])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(prompt.as_bytes())
        .map_err(|e| e.to_string())?;
    let mut replies = vec![];
    for line in BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map_while(Result::ok)
    {
        if let Ok(v) = serde_json::from_str::<Value>(&line) {
            if let Some(s) = answer(&v) {
                replies.push(s)
            }
        }
    }
    if !child.wait().is_ok_and(|s| s.success()) {
        return Err(format!(
            "Falha no {agent}. Confira a instalação e o login no terminal."
        ));
    }
    Ok(if replies.is_empty() {
        "Turno concluído.".into()
    } else {
        replies.join("\n")
    })
}
impl StudioApp {
    pub(super) fn kendrick(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let mut agents = Row::new().spacing(3);
        for a in &h.agents {
            agents = agents.push(
                button(text(a).size(11.5))
                    .padding([5, 6])
                    .style(pill_button_style(p, *a == h.agent))
                    .on_press(Message::Hub(Agent(a.clone()))),
            )
        }
        let mut panel = column![
            text("Kendrick").font(crate::theme::EDITORIAL).size(24),
            agents
        ]
        .spacing(9);
        if h.agents.is_empty() {
            panel = panel.push(
                text("Instale Codex, Claude Code ou OpenCode e atualize a lista em Agentes.")
                    .size(13),
            );
        } else {
            let mut input = text_input("Peça uma alteração…", &h.prompt)
                .on_input(|s| Message::Hub(Prompt(s)))
                .size(13);
            if !h.running {
                input = input.on_submit(Message::Hub(Ask))
            }
            if !h.running {
                panel = panel.push(pill(
                    "Ícones SVG",
                    Prompt(format!(
                        "/generate-icons {}",
                        h.prompt.trim_start_matches("/generate-icons ").trim()
                    )),
                    p,
                    h.prompt.starts_with("/generate-icons"),
                ));
            }
            panel = panel.push(input).push(if h.running {
                text("Trabalhando…").size(13).into()
            } else {
                pill("Enviar", Ask, p, true)
            });
        }
        if let Some(log) = h.logs.get(&(self.project_id.clone(), h.agent.clone())) {
            for (me, s) in log.iter().rev().take(20) {
                let mine = *me;
                panel = panel.push(
                    container(text(s).size(13).color(iced::Color::BLACK))
                        .padding(9)
                        .style(move |_| iced::widget::container::Style {
                            background: Some(iced::Background::Color(if mine {
                                iced::Color::from_rgb8(244, 208, 190)
                            } else {
                                iced::Color::from_rgb8(237, 237, 237)
                            })),
                            border: iced::Border::default().rounded(12),
                            ..Default::default()
                        }),
                )
            }
        }
        panel.into()
    }
}

pub(super) fn check_update(data: PathBuf) -> Task<Message> {
    if !data.join("auto-download").is_file() {
        return Task::none();
    }
    Task::perform(
        async move {
            let base = env::current_exe().unwrap().parent().unwrap().join("engine");
            let mut cmd = Command::new(base.join(if cfg!(windows) { "bun.exe" } else { "bun" }));
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            cmd.arg("--no-env-file")
                .arg(base.join("scripts/update.mjs"))
                .arg(data)
                .arg(env!("CARGO_PKG_VERSION"))
                .output()
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                .unwrap_or_else(|_| "Use o pacote portátil completo".into())
        },
        |s| Message::Hub(Checked(s)),
    )
}
