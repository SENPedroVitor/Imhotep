use super::*;
use iced::widget::{column, svg};
use imhotep_core::avatar::{render_avatar_svg, AvatarMood, AvatarState};
use serde_json::Value;
use std::time::Instant;

const FADE: f32 = 0.28;

struct Job {
    name: String,
    began: Instant,
    ended: Option<Instant>,
    finished: Option<bool>,
}

pub(super) struct Presence {
    jobs: HashMap<String, Job>,
    pub(super) state: AvatarState,
    previous: AvatarState,
    pub(super) changed: Instant,
    label: String,
    pictures: Vec<(AvatarState, svg::Handle)>,
    links: HashMap<i64, Vec<String>>,
    pub viewport: iced::Size,
}

fn action(tool: &str) -> (&'static str, &'static str) {
    match tool {
        "design_jsx" => ("Desenhando JSX…", "JSX processado"),
        "compare_frames" => ("Comparando frames…", "Comparação concluída"),
        "render_frame" => ("Renderizando PNG…", "PNG renderizado"),
        "apply_patch" => ("Ajustando layout…", "Layout atualizado"),
        "create_screen" => ("Criando tela…", "Tela criada"),
        "create_project" => ("Criando projeto…", "Projeto criado"),
        "search_pinterest" => ("Buscando referências…", "Busca concluída"),
        "lint_design" => ("Revisando design…", "Revisão concluída"),
        "export_code" => ("Exportando código…", "Código exportado"),
        "design_skills" => ("Lendo skills…", "Skills consultadas"),
        "restore_revision" => ("Restaurando revisão…", "Revisão restaurada"),
        "agent_cursor" => ("Indicando camada…", "Camada indicada"),
        "create_avatar" | "update_avatar" | "import_avatar" => {
            ("Editando mascote…", "Mascote atualizado")
        }
        _ => ("Consultando projeto…", "Consulta concluída"),
    }
}

impl Presence {
    pub fn new() -> Self {
        use AvatarState::*;
        let def = avatar_presets()
            .into_iter()
            .find(|d| d.id == "cloud")
            .expect("preset cloud");
        let pictures = [Idle, Thinking, Working, Done, Blocked]
            .into_iter()
            .map(|state| {
                let mut props = AvatarProps::from_definition(&def);
                props.state = state;
                props.color = "#C7604A".into();
                if state == Done {
                    props.mood = AvatarMood::Happy;
                }
                let svg = render_avatar_svg("Kendrick", &props, Some(36.)).expect("avatar nativo");
                (state, svg::Handle::from_memory(svg.into_bytes()))
            })
            .collect();
        Self {
            jobs: HashMap::new(),
            state: Idle,
            previous: Idle,
            changed: Instant::now(),
            label: "Kendrick · MCP".into(),
            pictures,
            links: HashMap::new(),
            viewport: iced::Size::new(900., 740.),
        }
    }
    pub fn clear(&mut self) {
        self.jobs.clear();
        self.links.clear();
        self.tick();
    }
    pub fn event(&mut self, v: &Value) {
        let (Some(id), Some(name)) = (v["job"].as_str(), v["tool"].as_str()) else {
            return;
        };
        let job = self.jobs.entry(id.into()).or_insert_with(|| Job {
            name: name.into(),
            began: Instant::now(),
            ended: None,
            finished: None,
        });
        // Directory entries have no guaranteed order. An earlier start cannot undo completion.
        if let Some(ok) = v["ok"].as_bool() {
            job.ended = Some(Instant::now());
            job.finished = Some(ok)
        }
    }
    pub fn animating(&self) -> bool {
        self.previous != self.state && self.changed.elapsed().as_secs_f32() < FADE
    }
    pub fn tick(&mut self) {
        use AvatarState::*;
        self.jobs.retain(|_, j| {
            j.ended.map_or_else(
                || j.began.elapsed().as_secs_f32() < 45.,
                |end| end.elapsed().as_secs_f32() < 2.6,
            )
        });
        let job = self
            .jobs
            .values()
            .max_by_key(|j| (j.finished.is_none(), j.ended.unwrap_or(j.began)));
        let (state, label) = match job {
            None => (Idle, "Kendrick · MCP"),
            Some(j) => {
                let (doing, done) = action(&j.name);
                let elapsed = j.began.elapsed().as_secs_f32();
                match j.finished {
                    Some(false) => (
                        imhotep_core::semantic::transition(self.state, "task.failed"),
                        "Falha na ação MCP",
                    ),
                    Some(true) if elapsed > 0.85 => (
                        imhotep_core::semantic::transition(self.state, "task.completed"),
                        done,
                    ),
                    _ if elapsed < 0.32 => (
                        imhotep_core::semantic::transition(self.state, "task.started"),
                        doing,
                    ),
                    _ => (
                        imhotep_core::semantic::transition(self.state, "tool.started"),
                        doing,
                    ),
                }
            }
        };
        if self.state != state {
            self.previous = self.state;
            self.state = state;
            self.changed = Instant::now();
        }
        if self.label != label {
            self.label = label.into()
        }
    }
    fn icon(&self) -> Element<'_, Message> {
        let progress = (self.changed.elapsed().as_secs_f32() / FADE).min(1.);
        let alpha = 1. - (1. - progress).powi(3);
        let sprite = |state, opacity: f32| {
            svg(self
                .pictures
                .iter()
                .find(|(k, _)| *k == state)
                .unwrap()
                .1
                .clone())
            .width(34)
            .height(34)
            .opacity(opacity)
        };
        if self.animating() {
            stack![sprite(self.previous, 1. - alpha), sprite(self.state, alpha)].into()
        } else {
            sprite(self.state, 1.).into()
        }
    }
}

impl StudioApp {
    pub(super) fn presence_bar(&self, p: Palette) -> Element<'_, Message> {
        let activity = &self.presence;
        let label = row![
            text("●").size(11.5).color(crate::theme::BRAND),
            text(&activity.label).size(11.5)
        ]
        .spacing(5)
        .align_y(Alignment::Center);
        let badge = button(label)
            .padding([6, 10])
            .style(pill_button_style(p, false))
            .on_press(Message::ToggleAgentDrawer);
        container(
            column![
                row![
                    activity.icon(),
                    hint(badge, "Atividade do agente", Position::Top)
                ]
                .spacing(4)
                .align_y(Alignment::Center),
                text(self.status.chars().take(36).collect::<String>())
                    .size(11.5)
                    .color(p.text_muted)
            ]
            .spacing(3),
        )
        .width(Length::Fill)
        .padding([7, 12])
        .into()
    }

    pub(super) fn refresh_links(&mut self) {
        if !self.agent_drawer_open {
            return;
        }
        let Ok(store) = SqliteStore::open(&self.data_dir) else {
            return;
        };
        let history = &self.revisions[..self.revisions.len().min(8)];
        self.presence
            .links
            .retain(|rev, _| history.iter().any(|r| r.revision == *rev));
        for entry in history {
            let rev = entry.revision;
            if self.presence.links.contains_key(&rev) {
                continue;
            }
            let Ok(doc) = store.snapshot(&self.project_id, rev) else {
                continue;
            };
            let before = if rev > 0 {
                let Ok(prev) = store.snapshot(&self.project_id, rev - 1) else {
                    continue;
                };
                Some(prev)
            } else {
                None
            };
            let old: HashMap<_, _> = before
                .iter()
                .flat_map(|d| d.nodes.iter())
                .map(|n| (&n.id, n))
                .collect();
            let mut frames = Vec::new();
            for n in &doc.nodes {
                if old.get(&n.id) == Some(&n) {
                    continue;
                }
                let mut node = n;
                for _ in 0..doc.nodes.len() {
                    if node.node_type == NodeType::Frame && node.parent_id.is_none() {
                        if !frames.contains(&node.id) {
                            frames.push(node.id.clone())
                        }
                        break;
                    }
                    let Some(parent) = node.parent_id.as_deref().and_then(|id| doc.node(id)) else {
                        break;
                    };
                    node = parent;
                }
            }
            self.presence.links.insert(rev, frames);
        }
    }

    pub(super) fn jump_frame(&mut self, id: String) {
        let Some(node) = self.document.node(&id) else {
            return;
        };
        if let Some(page) = &node.page_id {
            self.active_page = page.clone();
        }
        if let Some(r) = self.layout.get(&id) {
            let s = self.presence.viewport;
            self.camera.fit_bounds(
                r.x,
                r.y,
                r.x + r.width,
                r.y + r.height,
                s.width as f64,
                s.height as f64,
            );
        }
        self.selected.clear();
        self.selected.insert(id);
        self.inline_editing = None;
        self.agent_drawer_open = false;
        self.sync_inspector();
    }

    pub(super) fn bubble<'a>(&'a self, rev: &'a RevisionEntry) -> Element<'a, Message> {
        let local = rev.author == "studio";
        let bg = if local {
            iced::Color::from_rgb8(244, 208, 190)
        } else {
            iced::Color::from_rgb8(237, 237, 237)
        };
        let mut content = column![
            text(format!(
                "{} · rev. {}",
                if local { "Você" } else { &rev.author },
                rev.revision
            ))
            .size(11.5)
            .color(iced::Color::from_rgb8(75, 67, 62)),
            text(&rev.summary).size(12)
        ]
        .spacing(5);
        for id in self.presence.links.get(&rev.revision).into_iter().flatten() {
            if let Some(frame) = self
                .document
                .node(id)
                .filter(|n| n.node_type == NodeType::Frame)
            {
                content = content.push(
                    button(text(format!("↗  {}", frame.name)).size(11.5))
                        .padding([4, 9])
                        .style(|_, s| button::Style {
                            background: Some(
                                if s == button::Status::Hovered {
                                    iced::Color::from_rgb8(16, 73, 167)
                                } else {
                                    iced::Color::from_rgb8(24, 96, 213)
                                }
                                .into(),
                            ),
                            text_color: iced::Color::WHITE,
                            border: iced::Border {
                                radius: 40.into(),
                                ..Default::default()
                            },
                            ..Default::default()
                        })
                        .on_press(Message::JumpFrame(id.clone())),
                );
            }
        }
        let bubble = container(content)
            .max_width(248)
            .padding([9, 12])
            .style(move |_| container::Style {
                background: Some(bg.into()),
                text_color: Some(iced::Color::from_rgb8(20, 20, 19)),
                border: iced::Border {
                    radius: 14.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        container(bubble)
            .width(Length::Fill)
            .align_x(if local {
                Alignment::End
            } else {
                Alignment::Start
            })
            .into()
    }
}

#[test]
fn long_job_shows_completion_even_with_delayed_start_event() {
    use std::time::Duration;
    use AvatarState::*;
    let mut p = Presence::new();
    let start = serde_json::json!({"job":"a","tool":"render_frame"});
    p.event(&start);
    p.tick();
    assert_eq!(p.state, Thinking);
    p.jobs.get_mut("a").unwrap().began -= Duration::from_secs(10);
    p.tick();
    assert_eq!(p.state, Working);
    p.event(&serde_json::json!({"job":"a","tool":"render_frame","ok":true}));
    p.event(&start);
    p.tick();
    assert_eq!(p.state, Done);
    p.jobs.get_mut("a").unwrap().ended = Some(Instant::now() - Duration::from_secs(4));
    p.tick();
    assert_eq!(p.state, Idle);
}
