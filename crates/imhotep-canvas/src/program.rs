use std::collections::{HashMap, HashSet};
use std::time::Instant;

use iced::keyboard::Modifiers;
use iced::mouse::{self, Button, ScrollDelta};
use iced::widget::shader::{self, Action};
use iced::{Event, Rectangle};
use imhotep_core::vector::{VectorAnchor, VectorContour};
use imhotep_layout::ComputedRect;

use crate::interaction::{
    compute_smart_snap, hit_test_handle, selection_bounds, Camera, ResizeHandle,
};
use crate::renderer::VelloCanvasPrimitive;
use crate::scene::OverlayState;
use crate::CanvasProps;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasTool {
    Select,
    Hand,
    Frame,
    Rectangle,
    Ellipse,
    Line,
    Arrow,
    Polygon,
    Star,
    Text,
    Pen,
    Comment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioMode {
    Design,
    Prototype,
    Dev,
    Motion,
}

#[derive(Debug, Clone)]
pub enum CanvasEvent {
    CameraChanged(Camera),
    SelectNodes(Vec<String>),
    HoverNode(Option<String>),
    MoveNodes {
        deltas: Vec<(String, f64, f64)>,
        commit: bool,
    },
    ResizeNode {
        id: String,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        commit: bool,
    },
    RotateNode {
        id: String,
        rotation: f64,
        commit: bool,
    },
    CreateShape {
        tool: CanvasTool,
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    },
    CreatePath {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        path_data: String,
    },
    StartInlineEdit(String),
    StartVectorEdit(String),
    FinishVector(String, String),
    ConnectPrototype {
        source_id: String,
        target_frame_id: String,
    },
    AddCommentAt {
        node_id: Option<String>,
    },
    ModifiersChanged(bool),
}

#[derive(Debug, Clone)]
enum DragMode {
    Anchor {
        id: String,
        contour: usize,
        index: usize,
        part: u8,
    },
    Pan {
        start_screen: (f64, f64),
        start_camera: Camera,
    },
    Move {
        start_world: (f64, f64),
        initial_rects: HashMap<String, ComputedRect>,
        initial_bounds: ComputedRect,
    },
    Resize {
        node_id: String,
        handle: ResizeHandle,
        start_world: (f64, f64),
        start_rect: ComputedRect,
    },
    Marquee {
        start_world: (f64, f64),
    },
    Create {
        tool: CanvasTool,
        start_world: (f64, f64),
    },
    ProtoConnect {
        source_id: String,
        start_world: (f64, f64),
    },
}

#[derive(Debug, Default)]
pub struct CanvasWidgetState {
    index: crate::spatial::SpatialIndex,
    drag: Option<DragMode>,
    overlay: OverlayState,
    modifiers: Modifiers,
    last_click: Option<(Instant, String)>,
}

pub struct DesignCanvas {
    props: CanvasProps,
}

impl DesignCanvas {
    pub fn new(props: CanvasProps) -> Self {
        Self { props }
    }
}

impl shader::Program<CanvasEvent> for DesignCanvas {
    type State = CanvasWidgetState;
    type Primitive = VelloCanvasPrimitive;

    fn update(
        &self,
        state: &mut Self::State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<CanvasEvent>> {
        match event {
            Event::Keyboard(iced::keyboard::Event::ModifiersChanged(m)) => {
                let prev_alt = state.modifiers.alt();
                state.modifiers = *m;
                if prev_alt != m.alt() {
                    return Some(Action::publish(CanvasEvent::ModifiersChanged(m.alt())));
                }
                return None;
            }
            Event::Keyboard(iced::keyboard::Event::KeyPressed { key, .. }) => {
                if matches!(
                    key,
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Enter)
                ) && state.overlay.pen_anchors.len() >= 2
                {
                    let anchors = std::mem::take(&mut state.overlay.pen_anchors);
                    if let Some(ev) = finalize_pen_path(anchors, false) {
                        return Some(Action::publish(ev).and_capture());
                    }
                }
                if matches!(
                    key,
                    iced::keyboard::Key::Named(iced::keyboard::key::Named::Escape)
                ) && !state.overlay.pen_anchors.is_empty()
                {
                    state.overlay.pen_anchors.clear();
                    return Some(Action::request_redraw().and_capture());
                }
                return None;
            }
            _ => {}
        }

        let Event::Mouse(mouse_event) = event else {
            return None;
        };

        let local_pos = cursor.position_in(bounds);

        match mouse_event {
            mouse::Event::WheelScrolled { delta } => {
                let pos = local_pos?;
                let dy = match delta {
                    ScrollDelta::Lines { y, .. } => *y as f64 * 36.0,
                    ScrollDelta::Pixels { y, .. } => *y as f64,
                };
                let mut cam = self.props.camera;
                if state.modifiers.control() || state.modifiers.command() || dy.abs() > 0.0 {
                    let factor = if dy > 0.0 { 1.12 } else { 1.0 / 1.12 };
                    cam.zoom_around(pos.x as f64, pos.y as f64, factor);
                }
                return Some(Action::publish(CanvasEvent::CameraChanged(cam)).and_capture());
            }

            mouse::Event::ButtonPressed(Button::Middle) => {
                let pos = local_pos?;
                state.drag = Some(DragMode::Pan {
                    start_screen: (pos.x as f64, pos.y as f64),
                    start_camera: self.props.camera,
                });
                return Some(Action::request_redraw().and_capture());
            }

            mouse::Event::ButtonPressed(Button::Left) => {
                let pos = local_pos?;
                let sx = pos.x as f64;
                let sy = pos.y as f64;
                let (wx, wy) = self.props.camera.screen_to_world(sx, sy);

                if self.props.tool == CanvasTool::Select {
                    if let Some(id) = &self.props.vector_editing {
                        if let Some((tf, paths)) =
                            crate::scene::edit_geometry(&self.props, id, None)
                        {
                            for (contour, path) in paths.iter().enumerate() {
                                for (index, a) in path.anchors.iter().enumerate() {
                                    for (part, point) in
                                        [Some((a.x, a.y)), a.handle_in, a.handle_out]
                                            .into_iter()
                                            .enumerate()
                                    {
                                        if let Some(xy) = point {
                                            let p = tf * vello::kurbo::Point::from(xy);
                                            if (p.x - wx).hypot(p.y - wy) * self.props.camera.zoom
                                                <= 6.
                                            {
                                                state.drag = Some(DragMode::Anchor {
                                                    id: id.clone(),
                                                    contour,
                                                    index,
                                                    part: part as u8,
                                                });
                                                return Some(
                                                    Action::request_redraw().and_capture(),
                                                );
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if self.props.tool == CanvasTool::Hand {
                    state.drag = Some(DragMode::Pan {
                        start_screen: (sx, sy),
                        start_camera: self.props.camera,
                    });
                    return Some(Action::request_redraw().and_capture());
                }

                if self.props.tool == CanvasTool::Pen {
                    // Close path if clicking near first anchor
                    if state.overlay.pen_anchors.len() >= 3 {
                        let first = &state.overlay.pen_anchors[0];
                        let dist = ((first.x - wx).hypot(first.y - wy)) * self.props.camera.zoom;
                        if dist < 10.0 {
                            let anchors = std::mem::take(&mut state.overlay.pen_anchors);
                            if let Some(ev) = finalize_pen_path(anchors, true) {
                                return Some(Action::publish(ev).and_capture());
                            }
                        }
                    }
                    state.overlay.pen_anchors.push(VectorAnchor {
                        x: wx,
                        y: wy,
                        handle_in: None,
                        handle_out: None,
                    });
                    return Some(Action::request_redraw().and_capture());
                }

                if self.props.tool == CanvasTool::Comment {
                    let hit = state.index.hit(
                        &self.props.document,
                        &self.props.layout,
                        &self.props.active_page,
                        wx,
                        wy,
                        true,
                    );
                    return Some(
                        Action::publish(CanvasEvent::AddCommentAt { node_id: hit }).and_capture(),
                    );
                }

                if self.props.tool != CanvasTool::Select {
                    state.drag = Some(DragMode::Create {
                        tool: self.props.tool,
                        start_world: (wx, wy),
                    });
                    state.overlay.draft_shape = Some((wx, wy, wx + 1.0, wy + 1.0));
                    return Some(Action::request_redraw().and_capture());
                }

                // Prototype mode: drag from a node to connect to a frame
                if self.props.mode == StudioMode::Prototype {
                    if let Some(hit) = state.index.hit(
                        &self.props.document,
                        &self.props.layout,
                        &self.props.active_page,
                        wx,
                        wy,
                        true,
                    ) {
                        state.drag = Some(DragMode::ProtoConnect {
                            source_id: hit.clone(),
                            start_world: (wx, wy),
                        });
                        state.overlay.proto_wire = Some((wx, wy, wx, wy));
                        return Some(
                            Action::publish(CanvasEvent::SelectNodes(vec![hit])).and_capture(),
                        );
                    }
                }

                // Check 8-point resize & rotation handles for single selection
                if self.props.selected.len() == 1 {
                    let sel_id = self.props.selected.iter().next().unwrap().clone();
                    if let Some(&r) = self.props.layout.get(&sel_id) {
                        if let Some(handle) = hit_test_handle(r, wx, wy, self.props.camera.zoom) {
                            state.drag = Some(DragMode::Resize {
                                node_id: sel_id,
                                handle,
                                start_world: (wx, wy),
                                start_rect: r,
                            });
                            return Some(Action::request_redraw().and_capture());
                        }
                    }
                }

                // Hit-test node
                let deep = state.modifiers.control() || state.modifiers.command();
                if let Some(hit_id) = state.index.hit(
                    &self.props.document,
                    &self.props.layout,
                    &self.props.active_page,
                    wx,
                    wy,
                    deep,
                ) {
                    // Double-click detection for inline text / vector editing
                    let now = Instant::now();
                    if let Some((prev_t, ref prev_id)) = state.last_click {
                        if prev_id == &hit_id && now.duration_since(prev_t).as_millis() < 360 {
                            state.last_click = None;
                            if let Some(n) = self.props.document.node(&hit_id) {
                                if n.node_type == imhotep_core::NodeType::Text {
                                    return Some(
                                        Action::publish(CanvasEvent::StartInlineEdit(hit_id))
                                            .and_capture(),
                                    );
                                } else if n.node_type == imhotep_core::NodeType::Path {
                                    return Some(
                                        Action::publish(CanvasEvent::StartVectorEdit(hit_id))
                                            .and_capture(),
                                    );
                                }
                            }
                        }
                    }
                    state.last_click = Some((now, hit_id.clone()));

                    let mut next_sel: Vec<String> = if state.modifiers.shift() {
                        let mut set: HashSet<String> = self.props.selected.clone();
                        if !set.remove(&hit_id) {
                            set.insert(hit_id.clone());
                        }
                        set.into_iter().collect()
                    } else if self.props.selected.contains(&hit_id) {
                        self.props.selected.iter().cloned().collect()
                    } else {
                        vec![hit_id.clone()]
                    };
                    next_sel.sort();

                    let sel_set: HashSet<String> = next_sel.iter().cloned().collect();
                    let initial_rects: HashMap<String, ComputedRect> = sel_set
                        .iter()
                        .filter_map(|id| self.props.layout.get(id).map(|r| (id.clone(), *r)))
                        .collect();
                    if let Some(initial_bounds) = selection_bounds(&sel_set, &self.props.layout) {
                        state.drag = Some(DragMode::Move {
                            start_world: (wx, wy),
                            initial_rects,
                            initial_bounds,
                        });
                    }
                    return Some(Action::publish(CanvasEvent::SelectNodes(next_sel)).and_capture());
                }

                // Clicked empty space -> marquee selection
                state.drag = Some(DragMode::Marquee {
                    start_world: (wx, wy),
                });
                state.overlay.marquee = Some((wx, wy, wx, wy));
                return Some(Action::publish(CanvasEvent::SelectNodes(Vec::new())).and_capture());
            }

            mouse::Event::CursorMoved { .. } => {
                let Some(pos) = local_pos else {
                    return None;
                };
                let sx = pos.x as f64;
                let sy = pos.y as f64;
                let (wx, wy) = self.props.camera.screen_to_world(sx, sy);

                if let Some(drag) = state.drag.clone() {
                    match drag {
                        DragMode::Anchor {
                            id,
                            contour,
                            index,
                            part,
                        } => {
                            if let Some((tf, mut paths)) =
                                crate::scene::edit_geometry(&self.props, &id, None)
                            {
                                let p = tf.inverse() * vello::kurbo::Point::new(wx, wy);
                                let a = paths.get_mut(contour)?.anchors.get_mut(index)?;
                                match part {
                                    1 => a.handle_in = Some((p.x, p.y)),
                                    2 => a.handle_out = Some((p.x, p.y)),
                                    _ if state.modifiers.shift() => {
                                        let from = (a.x, a.y);
                                        imhotep_core::vector::move_junction(
                                            &mut paths,
                                            from,
                                            (p.x, p.y),
                                        );
                                    }
                                    _ => {
                                        for h in [&mut a.handle_in, &mut a.handle_out]
                                            .into_iter()
                                            .flatten()
                                        {
                                            h.0 += p.x - a.x;
                                            h.1 += p.y - a.y;
                                        }
                                        a.x = p.x;
                                        a.y = p.y;
                                    }
                                }
                                state.overlay.vector = Some((
                                    id,
                                    paths
                                        .iter()
                                        .map(|p| p.to_svg_d())
                                        .collect::<Vec<_>>()
                                        .join(" "),
                                ));
                                return Some(Action::request_redraw().and_capture());
                            }
                        }
                        DragMode::Pan {
                            start_screen,
                            start_camera,
                        } => {
                            let mut cam = start_camera;
                            cam.offset_x += sx - start_screen.0;
                            cam.offset_y += sy - start_screen.1;
                            return Some(
                                Action::publish(CanvasEvent::CameraChanged(cam)).and_capture(),
                            );
                        }
                        DragMode::Move {
                            start_world,
                            initial_rects,
                            initial_bounds,
                        } => {
                            let raw_dx = wx - start_world.0;
                            let raw_dy = wy - start_world.1;
                            let candidate = ComputedRect {
                                x: initial_bounds.x + raw_dx,
                                y: initial_bounds.y + raw_dy,
                                width: initial_bounds.width,
                                height: initial_bounds.height,
                            };
                            let moving: HashSet<String> = initial_rects.keys().cloned().collect();
                            let (sdx, sdy, guides) = compute_smart_snap(
                                &moving,
                                candidate,
                                &self.props.layout,
                                self.props.snap_to_grid,
                                self.props.camera.zoom,
                            );
                            state.overlay.smart_guides = guides;
                            let deltas = initial_rects
                                .into_iter()
                                .map(|(id, r)| (id, r.x + raw_dx + sdx, r.y + raw_dy + sdy))
                                .collect();
                            return Some(
                                Action::publish(CanvasEvent::MoveNodes {
                                    deltas,
                                    commit: false,
                                })
                                .and_capture(),
                            );
                        }
                        DragMode::Resize {
                            node_id,
                            handle,
                            start_world,
                            start_rect,
                        } => {
                            if handle == ResizeHandle::Rotate {
                                let cx = start_rect.center_x();
                                let cy = start_rect.center_y();
                                let angle = (wy - cy).atan2(wx - cx).to_degrees() + 90.0;
                                let rot = if state.modifiers.shift() {
                                    (angle / 15.0).round() * 15.0
                                } else {
                                    angle
                                };
                                return Some(
                                    Action::publish(CanvasEvent::RotateNode {
                                        id: node_id,
                                        rotation: rot,
                                        commit: false,
                                    })
                                    .and_capture(),
                                );
                            }
                            let dx = wx - start_world.0;
                            let dy = wy - start_world.1;
                            let (nx, ny, nw, nh) = apply_handle_resize(
                                start_rect,
                                handle,
                                dx,
                                dy,
                                state.modifiers.shift(),
                            );
                            return Some(
                                Action::publish(CanvasEvent::ResizeNode {
                                    id: node_id,
                                    x: nx,
                                    y: ny,
                                    width: nw,
                                    height: nh,
                                    commit: false,
                                })
                                .and_capture(),
                            );
                        }
                        DragMode::Marquee { start_world } => {
                            state.overlay.marquee = Some((start_world.0, start_world.1, wx, wy));
                            return Some(Action::request_redraw().and_capture());
                        }
                        DragMode::Create { start_world, .. } => {
                            state.overlay.draft_shape =
                                Some((start_world.0, start_world.1, wx, wy));
                            return Some(Action::request_redraw().and_capture());
                        }
                        DragMode::ProtoConnect { start_world, .. } => {
                            state.overlay.proto_wire = Some((start_world.0, start_world.1, wx, wy));
                            return Some(Action::request_redraw().and_capture());
                        }
                    }
                }

                // Hover update
                let hit = state.index.hit(
                    &self.props.document,
                    &self.props.layout,
                    &self.props.active_page,
                    wx,
                    wy,
                    true,
                );
                if hit != self.props.hovered {
                    return Some(Action::publish(CanvasEvent::HoverNode(hit)));
                }
                None
            }

            mouse::Event::ButtonReleased(Button::Left | Button::Middle) => {
                let drag = state.drag.take()?;
                state.overlay.smart_guides.clear();
                let pos = local_pos.unwrap_or(iced::Point::ORIGIN);
                let (wx, wy) = self
                    .props
                    .camera
                    .screen_to_world(pos.x as f64, pos.y as f64);

                match drag {
                    DragMode::Anchor { id, .. } => {
                        if let Some((key, path)) = state.overlay.vector.take() {
                            if key == id && self.props.vector_editing.as_ref() == Some(&id) {
                                return Some(
                                    Action::publish(CanvasEvent::FinishVector(id, path))
                                        .and_capture(),
                                );
                            }
                        }
                        return Some(Action::request_redraw().and_capture());
                    }
                    DragMode::Move {
                        start_world,
                        initial_rects,
                        ..
                    } => {
                        let dx = wx - start_world.0;
                        let dy = wy - start_world.1;
                        if dx.abs() > 0.5 || dy.abs() > 0.5 {
                            let deltas = initial_rects
                                .into_iter()
                                .map(|(id, r)| (id, r.x + dx, r.y + dy))
                                .collect();
                            return Some(
                                Action::publish(CanvasEvent::MoveNodes {
                                    deltas,
                                    commit: true,
                                })
                                .and_capture(),
                            );
                        }
                    }
                    DragMode::Resize {
                        node_id,
                        handle,
                        start_world,
                        start_rect,
                    } => {
                        if handle == ResizeHandle::Rotate {
                            let cx = start_rect.center_x();
                            let cy = start_rect.center_y();
                            let angle = (wy - cy).atan2(wx - cx).to_degrees() + 90.0;
                            return Some(
                                Action::publish(CanvasEvent::RotateNode {
                                    id: node_id,
                                    rotation: angle,
                                    commit: true,
                                })
                                .and_capture(),
                            );
                        }
                        let (nx, ny, nw, nh) = apply_handle_resize(
                            start_rect,
                            handle,
                            wx - start_world.0,
                            wy - start_world.1,
                            state.modifiers.shift(),
                        );
                        return Some(
                            Action::publish(CanvasEvent::ResizeNode {
                                id: node_id,
                                x: nx,
                                y: ny,
                                width: nw,
                                height: nh,
                                commit: true,
                            })
                            .and_capture(),
                        );
                    }
                    DragMode::Marquee { start_world } => {
                        state.overlay.marquee = None;
                        let min_x = start_world.0.min(wx);
                        let min_y = start_world.1.min(wy);
                        let max_x = start_world.0.max(wx);
                        let max_y = start_world.1.max(wy);
                        let mut hits = Vec::new();
                        for n in &self.props.document.nodes {
                            if !n.visible
                                || n.page_id.as_deref().unwrap_or("page-1")
                                    != self.props.active_page
                            {
                                continue;
                            }
                            if let Some(r) = self.props.layout.get(&n.id) {
                                if r.x < max_x
                                    && r.right() > min_x
                                    && r.y < max_y
                                    && r.bottom() > min_y
                                {
                                    hits.push(n.id.clone());
                                }
                            }
                        }
                        return Some(Action::publish(CanvasEvent::SelectNodes(hits)).and_capture());
                    }
                    DragMode::Create { tool, start_world } => {
                        state.overlay.draft_shape = None;
                        let x = start_world.0.min(wx);
                        let y = start_world.1.min(wy);
                        let w = (wx - start_world.0).abs().max(if tool == CanvasTool::Text {
                            180.0
                        } else {
                            120.0
                        });
                        let h = (wy - start_world.1).abs().max(if tool == CanvasTool::Text {
                            36.0
                        } else {
                            90.0
                        });
                        return Some(
                            Action::publish(CanvasEvent::CreateShape {
                                tool,
                                x,
                                y,
                                width: w,
                                height: h,
                            })
                            .and_capture(),
                        );
                    }
                    DragMode::ProtoConnect { source_id, .. } => {
                        state.overlay.proto_wire = None;
                        if let Some(target) = self.props.document.nodes.iter().find(|n| {
                            n.node_type == imhotep_core::NodeType::Frame
                                && n.parent_id.is_none()
                                && self
                                    .props
                                    .layout
                                    .get(&n.id)
                                    .is_some_and(|r| r.contains(wx, wy))
                        }) {
                            return Some(
                                Action::publish(CanvasEvent::ConnectPrototype {
                                    source_id,
                                    target_frame_id: target.id.clone(),
                                })
                                .and_capture(),
                            );
                        }
                    }
                    DragMode::Pan { .. } => {}
                }
                Some(Action::request_redraw().and_capture())
            }
            _ => None,
        }
    }

    fn draw(
        &self,
        state: &Self::State,
        _cursor: mouse::Cursor,
        _bounds: Rectangle,
    ) -> Self::Primitive {
        VelloCanvasPrimitive {
            props: self.props.clone(),
            overlay: state.overlay.clone(),
        }
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if !cursor.is_over(bounds) {
            return mouse::Interaction::default();
        }
        if matches!(state.drag, Some(DragMode::Pan { .. })) || self.props.tool == CanvasTool::Hand {
            return mouse::Interaction::Grab;
        }
        if self.props.tool != CanvasTool::Select {
            return mouse::Interaction::Crosshair;
        }
        mouse::Interaction::default()
    }
}

fn apply_handle_resize(
    r: ComputedRect,
    handle: ResizeHandle,
    dx: f64,
    dy: f64,
    lock_aspect: bool,
) -> (f64, f64, f64, f64) {
    let mut x = r.x;
    let mut y = r.y;
    let mut w = r.width;
    let mut h = r.height;
    let aspect = (r.width / r.height.max(1.0)).max(0.05);

    match handle {
        ResizeHandle::Right => w = (r.width + dx).max(4.0),
        ResizeHandle::Bottom => h = (r.height + dy).max(4.0),
        ResizeHandle::BottomRight => {
            w = (r.width + dx).max(4.0);
            h = if lock_aspect {
                w / aspect
            } else {
                (r.height + dy).max(4.0)
            };
        }
        ResizeHandle::Left => {
            let nw = (r.width - dx).max(4.0);
            x = r.right() - nw;
            w = nw;
        }
        ResizeHandle::Top => {
            let nh = (r.height - dy).max(4.0);
            y = r.bottom() - nh;
            h = nh;
        }
        ResizeHandle::TopLeft => {
            let nw = (r.width - dx).max(4.0);
            let nh = if lock_aspect {
                nw / aspect
            } else {
                (r.height - dy).max(4.0)
            };
            x = r.right() - nw;
            y = r.bottom() - nh;
            w = nw;
            h = nh;
        }
        ResizeHandle::TopRight => {
            w = (r.width + dx).max(4.0);
            let nh = if lock_aspect {
                w / aspect
            } else {
                (r.height - dy).max(4.0)
            };
            y = r.bottom() - nh;
            h = nh;
        }
        ResizeHandle::BottomLeft => {
            let nw = (r.width - dx).max(4.0);
            x = r.right() - nw;
            w = nw;
            h = if lock_aspect {
                nw / aspect
            } else {
                (r.height + dy).max(4.0)
            };
        }
        ResizeHandle::Rotate => {}
    }
    (x, y, w, h)
}

fn finalize_pen_path(mut anchors: Vec<VectorAnchor>, closed: bool) -> Option<CanvasEvent> {
    if anchors.len() < 2 {
        return None;
    }
    let min_x = anchors.iter().map(|a| a.x).fold(f64::INFINITY, f64::min);
    let min_y = anchors.iter().map(|a| a.y).fold(f64::INFINITY, f64::min);
    let max_x = anchors
        .iter()
        .map(|a| a.x)
        .fold(f64::NEG_INFINITY, f64::max);
    let max_y = anchors
        .iter()
        .map(|a| a.y)
        .fold(f64::NEG_INFINITY, f64::max);
    for a in &mut anchors {
        a.x -= min_x;
        a.y -= min_y;
    }
    let contour = VectorContour { anchors, closed };
    Some(CanvasEvent::CreatePath {
        x: min_x,
        y: min_y,
        width: (max_x - min_x).max(4.0),
        height: (max_y - min_y).max(4.0),
        path_data: contour.to_svg_d(),
    })
}
