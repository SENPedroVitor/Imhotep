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
    Go(u8),
    Address(String),
    Type(String),
    Web(&'static str),
    Point(iced::Point),
    Size(iced::Size),
    Connect(String),
    Copy(String),
    Skill(usize),
    Ready(String),
    Search(String),
    ToggleImport,
    ImportPath(String),
    ImportCanvas,
}
use HubMsg::*;
pub(super) struct Hub {
    pub screen: u8,
    pub welcome: bool,
    search: String,
    import_open: bool,
    import_path: String,
    import_note: String,
    pyramid: iced::widget::svg::Handle,
    previews: HashMap<String, (i64, iced::widget::svg::Handle)>,
    pub cursors: HashMap<String, (f64, f64, f64, f64, Instant)>,
    address: String,
    input: String,
    pos: iced::Point,
    size: iced::Size,
    image: Option<image::Handle>,
    note: String,
    client: String,
    skill: usize,
    agents: Vec<String>,
    send: mpsc::SyncSender<Value>,
    recv: mpsc::Receiver<Value>,
    last: Instant,
    pub poll: Instant,
    busy: bool,
    config: String,
}
fn browser_loop(rx: mpsc::Receiver<Value>, tx: mpsc::Sender<Value>) {
    let base = env::current_exe().unwrap().parent().unwrap().join("engine");
    let mut child = None;
    for msg in rx {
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
    if which == "codex"
        && Command::new("codex")
            .args(["mcp", "get", "imhotep"])
            .output()
            .is_ok_and(|r| r.status.success())
    {
        return "O Codex já tem um servidor imhotep. Confira o caminho com codex mcp get imhotep."
            .into();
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
    pub fn new(data: &Path, welcome: bool) -> Self {
        let (send, rx) = mpsc::sync_channel(4);
        let (tx, recv) = mpsc::channel();
        std::thread::spawn(move || browser_loop(rx, tx));
        let args = command_args(data);
        let config =
            json!({"mcpServers":{"imhotep":{"command":args[0],"args":&args[1..]}}}).to_string();
        Self {
            screen: 1,
            welcome,
            search: String::new(),
            import_open: false,
            import_path: String::new(),
            import_note: String::new(),
            pyramid: iced::widget::svg::Handle::from_memory(pyramid_svg().into_bytes()),
            previews: HashMap::new(),
            address: String::new(),
            input: String::new(),
            pos: iced::Point::ORIGIN,
            size: iced::Size::new(1120., 640.),
            image: None,
            note: String::new(),
            client: "Aguardando cliente MCP".into(),
            agents: clients(),
            send,
            recv,
            last: Instant::now(),
            poll: Instant::now(),
            busy: false,
            config,
            cursors: HashMap::new(),
            skill: 0,
        }
    }
    fn queue(&mut self, msg: Value) {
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
            h.busy = false;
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
            if !matches!(kind, "activity" | "cursor" | "hello" | "pins" | "reply")
                || id.len() != 36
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
                    "activity" => 5,
                    "pins" => 23,
                    "cursor" => 5,
                    "hello" => 120,
                    _ => 60,
                }
            {
                let _ = fs::remove_file(path);
                continue;
            }
            if kind == "reply" || kind == "pins" && h.busy {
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
                "activity" if v["project"].is_null() || v["project"] == self.project_id => {
                    self.presence.event(&v)
                }
                "hello" => {
                    h.client = format!(
                        "Último cliente MCP • {}",
                        v["client"].as_str().unwrap_or("agente")
                    )
                }
                "pins" => {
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
            Go(i) => {
                h.screen = i;
                if i == 1 {
                    h.welcome = false;
                }
                if i == 3 {
                    h.agents = clients();
                    h.note.clear();
                }
            }
            Search(s) => h.search = s,
            ToggleImport => {
                h.import_open = !h.import_open;
                h.import_note.clear();
            }
            ImportPath(s) => {
                h.import_path = s;
                h.import_note.clear();
            }
            ImportCanvas => {
                let path = PathBuf::from(h.import_path.trim());
                let result = import_canvas(&self.data_dir, &path);
                match result {
                    Ok(rec) => {
                        h.import_open = false;
                        h.import_path.clear();
                        h.import_note.clear();
                        h.welcome = false;
                        if let Ok(store) = SqliteStore::open(&self.data_dir) {
                            self.projects = store.list().unwrap_or_default();
                        }
                        return Task::done(Message::SwitchProject(rec.id));
                    }
                    Err(e) => h.import_note = format!("Não foi possível abrir o arquivo: {e}"),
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
                let mut msg = json!({"cmd":cmd,"url":h.address,"x":h.pos.x*1120./h.size.width.max(1.),"y":h.pos.y*640./h.size.height.max(1.)});
                match cmd {
                    "pins" => {
                        if h.address.trim().is_empty() {
                            h.note = "Digite um termo de busca".into();
                            return Task::none();
                        }
                        msg = json!({"query":h.address})
                    }
                    "up" | "down" => {
                        msg =
                            json!({"cmd":"scroll","x":500,"y":300,"dy":if cmd=="up"{-480}else{480}})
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
    pub(super) fn hub_view(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let nav = row![
            text("●").size(12).color(crate::theme::BRAND),
            text("Imhotep")
                .font(crate::theme::EDITORIAL)
                .size(28)
                .color(p.text_primary),
            space::horizontal(),
            pill("Canvases", Go(1), p, h.screen == 1),
            pill("Navegador", Go(2), p, h.screen == 2),
            pill("Agentes e skills", Go(3), p, h.screen == 3),
            pill("Voltar ao editor", Go(0), p, false)
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        let body: Element<Message> = match h.screen {
            2 => {
                let page: Element<Message> = if let Some(img) = &h.image {
                    sensor(
                        mouse_area(
                            image(img.clone())
                                .width(Length::Fill)
                                .height(Length::Fill)
                                .content_fit(iced::ContentFit::Fill),
                        )
                        .on_move(|v| Message::Hub(Point(v)))
                        .on_press(Message::Hub(Web("click"))),
                    )
                    .on_show(|s| Message::Hub(Size(s)))
                    .on_resize(|s| Message::Hub(Size(s)))
                    .into()
                } else {
                    container(
                        text("Pesquise no Pinterest ou abra uma página de referência.")
                            .color(p.text_muted),
                    )
                    .center(Length::Fill)
                    .into()
                };
                column![
                    row![
                        pill("Voltar", Web("back"), p, false),
                        pill("Avançar", Web("next"), p, false),
                        text_input("Endereço ou pesquisa no Pinterest", &h.address)
                            .on_input(|s| Message::Hub(Address(s)))
                            .on_submit(Message::Hub(Web("go")))
                            .padding(9),
                        pill("Abrir", Web("go"), p, false),
                        pill("Pinterest", Web("pins"), p, true)
                    ]
                    .spacing(6),
                    page,
                    row![
                        pill("Subir", Web("up"), p, false),
                        pill("Descer", Web("down"), p, false),
                        pill("Atualizar", Web("refresh"), p, false),
                        text_input("Texto para o campo selecionado", &h.input)
                            .on_input(|s| Message::Hub(Type(s)))
                            .on_submit(Message::Hub(Web("type"))),
                        pill("Inserir", Web("type"), p, false),
                        pill("Enter", Web("enter"), p, false)
                    ]
                    .spacing(6),
                    text(&h.note).size(13)
                ]
                .spacing(9)
                .into()
            }
            3 => {
                let mut items=column![text("Ponte com agentes").size(30),text(&h.client).color(p.accent),text("Conecte uma vez e reinicie o cliente. Use o mesmo diretório de dados nas sessões locais.").size(14)].spacing(15);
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
            _ => self.canvases_view(p),
        };
        container(column![nav, rule::horizontal(1).style(hairline_rule_style(p)), body].spacing(17))
            .style(header_style(p))
            .padding(22)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

// The exact five-level geometry Pedro approved in the open-bot-avatar editor.
const PYRAMID_DEFINITION: &str = include_str!("../assets/step-pyramid.json");
fn pyramid_svg() -> String {
    use imhotep_core::avatar::{render_avatar_svg, validate_avatar_json, AvatarProps};
    let def = validate_avatar_json(PYRAMID_DEFINITION).expect("embedded pyramid definition");
    let mut props = AvatarProps::from_definition(&def);
    // The native renderer supports volumetric shading, not the web editor's glass material.
    props.color = "#E6A23C".into();
    props.eye_color = "#342615".into();
    props.depth = 8.0;
    render_avatar_svg(&def.name, &props, Some(96.0)).expect("embedded pyramid render")
}

fn hub_action<'a>(
    label: &'a str,
    message: Message,
    p: Palette,
    primary: bool,
) -> Element<'a, Message> {
    let (bg, fg) = if primary {
        (p.text_primary, p.bg_header)
    } else {
        (p.bg_header, p.text_primary)
    };
    button(text(label).size(14).color(fg))
        .padding([13, 20])
        .style(move |_, status| button::Style {
            background: Some(
                (if matches!(status, button::Status::Hovered | button::Status::Pressed) && !primary
                {
                    p.bg_hover
                } else {
                    bg
                })
                .into(),
            ),
            text_color: fg,
            border: iced::Border {
                color: if primary { bg } else { p.border },
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        })
        .on_press(message)
        .into()
}
fn hub_panel(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_floating.into()),
        border: iced::Border {
            color: p.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}
fn import_canvas(data: &Path, path: &Path) -> Result<imhotep_storage::ProjectRecord, String> {
    if path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.eq_ignore_ascii_case("imhotep"))
        != Some(true)
    {
        return Err("Escolha um arquivo .imhotep.".into());
    }
    let meta = fs::metadata(path).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 50 * 1024 * 1024 {
        return Err("O arquivo deve ser um documento .imhotep de até 50 MB.".into());
    }
    let doc = imhotep_storage::load_imhotep(path).map_err(|e| e.to_string())?;
    let name = doc.name.clone();
    let store = SqliteStore::open(data).map_err(|e| e.to_string())?;
    store.create(&name, Some(doc)).map_err(|e| e.to_string())
}
fn canvas_matches(name: &str, query: &str) -> bool {
    name.to_lowercase().contains(&query.trim().to_lowercase())
}

impl StudioApp {
    fn hub_import_view(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let mut content = column![
            text("Abrir arquivo do Imhotep").font(crate::theme::EDITORIAL).size(23).color(p.text_primary),
            text("Informe o caminho para um arquivo .imhotep. Uma cópia será criada neste workspace e o original será preservado.").size(13).color(p.text_secondary),
            row![
                text_input("Caminho do arquivo .imhotep", &h.import_path)
                    .on_input(|value| Message::Hub(ImportPath(value)))
                    .on_submit(Message::Hub(ImportCanvas))
                    .style(flat_input_style(p)).padding(12).width(Length::Fill),
                hub_action("Abrir cópia", Message::Hub(ImportCanvas), p, true),
                hub_action("Cancelar", Message::Hub(ToggleImport), p, false),
            ].align_y(Alignment::Center).spacing(10),
        ].spacing(10);
        if !h.import_note.is_empty() {
            content = content.push(text(&h.import_note).size(13).color(p.danger));
        }
        container(content)
            .style(hub_panel(p))
            .padding(20)
            .width(Length::Fill)
            .into()
    }

    fn agent_entry_card(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let status = if h.agents.is_empty() {
            "Nenhuma CLI detectada. Você pode desenhar normalmente e configurar um agente depois."
        } else {
            "Clientes MCP disponíveis para configuração. A conexão não é necessária para editar."
        };
        container(
            row![
                iced::widget::svg(h.pyramid.clone())
                    .width(Length::Fixed(60.0))
                    .height(Length::Fixed(60.0)),
                column![
                    text(if h.welcome {
                        "Quer desenhar com um agente?"
                    } else {
                        "Agentes e skills"
                    })
                    .font(crate::theme::EDITORIAL)
                    .size(24)
                    .color(p.text_primary),
                    text(status).size(13).color(p.text_secondary),
                    text(&h.client).size(11).color(p.text_muted),
                ]
                .spacing(5)
                .width(Length::Fill),
                hub_action("Configurar agentes", Message::Hub(Go(3)), p, false),
            ]
            .align_y(Alignment::Center)
            .spacing(18),
        )
        .style(hub_panel(p))
        .padding(20)
        .width(Length::Fill)
        .into()
    }

    fn canvases_view(&self, p: Palette) -> Element<'_, Message> {
        let h = &self.hub;
        let mut items = Column::new().spacing(24);
        if h.welcome {
            let left = column![
                text("DESIGN STUDIO LOCAL").font(crate::theme::MONO).size(12).color(p.text_muted),
                space::vertical().height(14),
                text("Ideias merecem\num lugar.").font(crate::theme::EDITORIAL).size(59).color(p.text_primary),
                container(space::horizontal().width(Length::Fixed(76.0))).height(3)
                    .style(|_| container::Style { background: Some(crate::theme::BRAND.into()), ..Default::default() }),
                text("Crie interfaces, organize seus canvases e desenhe ao lado dos seus agentes de IA, no seu computador.")
                    .size(17).color(p.text_secondary).width(Length::Fill),
                row![hub_action("+  Novo canvas", Message::NewProject, p, true), hub_action("Abrir arquivo", Message::Hub(ToggleImport), p, false)].spacing(12),
                text("Sem conta externa. Comece mesmo offline.").size(13).color(p.text_muted),
                hub_action("Ver meus canvases", Message::Hub(Go(1)), p, false),
            ].spacing(16).width(Length::FillPortion(1));
            let preview = iced::widget::svg(iced::widget::svg::Handle::from_memory(
                include_bytes!("../assets/welcome-preview.svg").to_vec(),
            ))
            .width(Length::Fill)
            .height(Length::Fixed(440.0));
            items = items.push(
                row![left, container(preview).width(Length::FillPortion(1))]
                    .align_y(Alignment::Center)
                    .spacing(42),
            );
        } else {
            let search = h.search.trim();
            let visible: Vec<_> = self
                .projects
                .iter()
                .filter(|p| canvas_matches(&p.name, search))
                .collect();
            items = items.push(
                row![
                    column![
                        text("STUDIO LOCAL")
                            .font(crate::theme::MONO)
                            .size(12)
                            .color(p.text_muted),
                        text("Meus canvases")
                            .font(crate::theme::EDITORIAL)
                            .size(52)
                            .color(p.text_primary),
                        text("Volte de onde parou ou comece algo novo.")
                            .size(15)
                            .color(p.text_secondary),
                    ]
                    .spacing(9)
                    .width(Length::Fill),
                    hub_action("Abrir arquivo", Message::Hub(ToggleImport), p, false),
                    hub_action("+  Novo canvas", Message::NewProject, p, true),
                ]
                .align_y(Alignment::Center)
                .spacing(12),
            );
            items = items.push(rule::horizontal(1).style(hairline_rule_style(p)));
            items = items.push(
                row![
                    text("Recentes").size(22).color(p.text_primary),
                    text(format!("{} projetos", visible.len()))
                        .size(13)
                        .color(p.text_muted),
                    space::horizontal(),
                    text_input("Buscar canvas…", &h.search)
                        .on_input(|s| Message::Hub(Search(s)))
                        .style(flat_input_style(p))
                        .padding(12)
                        .width(Length::Fixed(300.0)),
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            );
            if visible.is_empty() {
                items = items.push(
                    text(if search.is_empty() {
                        "Ainda não há projetos. Crie um canvas para começar."
                    } else {
                        "Nenhum canvas encontrado."
                    })
                    .size(15)
                    .color(p.text_muted),
                );
            }
            for chunk in visible.chunks(3) {
                let mut cards = Row::new().spacing(16);
                for proj in chunk {
                    let selected = proj.id == self.project_id;
                    let title = proj.name.chars().take(42).collect::<String>();
                    let preview: Element<Message> = match h.previews.get(&proj.id) {
                        Some((_, handle)) => iced::widget::svg(handle.clone())
                            .width(Length::Fill)
                            .height(Length::Fixed(168.0))
                            .into(),
                        None => container(text("Preparando prévia…").size(12).color(p.text_muted))
                            .center(Length::Fill)
                            .height(Length::Fixed(168.0))
                            .into(),
                    };
                    let card = column![
                        container(preview)
                            .width(Length::Fill)
                            .height(Length::Fixed(176.0))
                            .style(move |_| container::Style {
                                background: Some(p.bg_subtle.into()),
                                border: iced::Border {
                                    radius: 7.0.into(),
                                    ..Default::default()
                                },
                                ..Default::default()
                            }),
                        row![
                            text(title)
                                .font(crate::theme::EDITORIAL)
                                .size(24)
                                .color(p.text_primary)
                                .width(Length::Fill),
                            text(format!("Rev. {}", proj.revision))
                                .size(12)
                                .color(p.text_muted)
                        ]
                        .align_y(Alignment::Center),
                        text(
                            proj.updated_at
                                .chars()
                                .take(16)
                                .collect::<String>()
                                .replace('T', " ")
                        )
                        .size(12)
                        .color(p.text_secondary),
                    ]
                    .spacing(12);
                    cards = cards.push(
                        button(card)
                            .width(Length::FillPortion(1))
                            .padding(10)
                            .style(move |_, status| button::Style {
                                background: Some(
                                    if status == button::Status::Hovered {
                                        p.bg_hover
                                    } else {
                                        p.bg_floating
                                    }
                                    .into(),
                                ),
                                border: iced::Border {
                                    color: if selected {
                                        crate::theme::BRAND
                                    } else {
                                        p.border
                                    },
                                    width: 1.0,
                                    radius: 12.0.into(),
                                },
                                ..Default::default()
                            })
                            .on_press(Message::SwitchProject(proj.id.clone())),
                    );
                }
                for _ in chunk.len()..3 {
                    cards = cards.push(space::horizontal().width(Length::FillPortion(1)));
                }
                items = items.push(cards);
            }
        }
        if h.import_open {
            items = items.push(self.hub_import_view(p));
        }
        items = items.push(self.agent_entry_card(p));
        items = items.push(rule::horizontal(1).style(hairline_rule_style(p)));
        items = items.push(row![
            text("Seus arquivos permanecem neste computador.")
                .size(12)
                .color(p.text_muted),
            space::horizontal(),
            text(concat!("Imhotep Studio · ", env!("CARGO_PKG_VERSION")))
                .size(12)
                .color(p.text_muted)
        ]);
        scrollable(items.padding(Padding::new(46.0).left(36.0).right(36.0))).into()
    }
}

#[cfg(test)]
mod hub_tests {
    use super::*;
    #[test]
    fn approved_pyramid_is_valid_and_renderable() {
        let definition = imhotep_core::avatar::validate_avatar_json(PYRAMID_DEFINITION).unwrap();
        assert_eq!(definition.id, "step-pyramid");
        assert_eq!(definition.eyes.y, 61.0);
        assert_eq!(definition.eyes.spacing, 17.0);
        let svg = pyramid_svg();
        assert!(svg.contains("<svg"));
        assert!(svg.contains("#E6A23C") || svg.contains("#e6a23c"));
    }
    #[test]
    fn import_creates_a_valid_copy_without_modifying_the_source() {
        let dir = env::temp_dir().join(format!("imhotep-hub-test-{}", new_id()));
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("example.imhotep");
        let data = dir.join("workspace");
        let doc = Document::blank("Example canvas");
        imhotep_storage::save_imhotep(&doc, &file).unwrap();
        let original = fs::read(&file).unwrap();
        let created = import_canvas(&data, &file).unwrap();
        assert_eq!(created.name, "Example canvas");
        assert_eq!(created.revision, 0);
        assert_eq!(fs::read(&file).unwrap(), original);
        assert_eq!(SqliteStore::open(&data).unwrap().list().unwrap().len(), 1);
        assert!(import_canvas(&data, &dir.join("not-a-canvas.txt")).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn canvas_search_is_case_insensitive_and_trimmed() {
        assert!(canvas_matches("Vinyl Sundays", "  VINYL "));
        assert!(canvas_matches("Painel Nino", ""));
        assert!(!canvas_matches("Chat mobile", "Nino"));
    }
}
