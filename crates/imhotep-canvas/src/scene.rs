use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping, Weight};
use imhotep_core::motion::evaluate_animation;
use imhotep_core::shapes::node_local_path;
use imhotep_core::vector::{parse_svg_path, path_to_contours, VectorAnchor};
use imhotep_core::{parse_hex_color, BlendMode, Document, Effect, Node, NodeType, Paint};
use imhotep_layout::ComputedRect;
use vello::kurbo::{Affine, BezPath, Circle, Line, Point, Rect, RoundedRect, Stroke};
use vello::peniko::{Blob, Brush, Color, ColorStop, Compose, Fill, FontData, Gradient, Mix};
use vello::{Glyph, Scene};

use crate::interaction::{selection_bounds, ResizeHandle, SmartGuide};
use crate::{CanvasProps, StudioMode};

fn bitmap(src: &str) -> Option<vello::peniko::ImageData> {
    use base64::Engine;
    use vello::peniko::{ImageAlphaType, ImageData, ImageFormat};
    static CACHE: OnceLock<Mutex<HashMap<String, ImageData>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some(data) = cache.get(src) {
        return Some(data.clone());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(src.split_once(',')?.1)
        .ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limit = image::Limits::default();
    limit.max_image_width = Some(8192);
    limit.max_image_height = Some(8192);
    limit.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limit);
    let rgba = reader.decode().ok()?.into_rgba8();
    let (width, height) = rgba.dimensions();
    let data = ImageData {
        format: ImageFormat::Rgba8,
        alpha_type: ImageAlphaType::Alpha,
        width,
        height,
        data: Blob::new(std::sync::Arc::new(rgba.into_raw())),
    };
    if cache.values().map(|v| v.data.len()).sum::<usize>() + data.data.len() > 64 * 1024 * 1024
        || cache.len() >= 128
    {
        cache.clear()
    }
    cache.insert(src.to_owned(), data.clone());
    Some(data)
}

fn selection_color(alpha: u8) -> Color {
    Color::from_rgba8(29, 108, 242, alpha)
}

static FONT_SYSTEM: OnceLock<Mutex<FontSystem>> = OnceLock::new();
static FONT_CACHE: OnceLock<Mutex<HashMap<cosmic_text::fontdb::ID, FontData>>> = OnceLock::new();

fn font_system() -> &'static Mutex<FontSystem> {
    FONT_SYSTEM.get_or_init(|| {
        let mut fs = FontSystem::new();
        for (_, font) in imhotep_core::fonts::FACES {
            fs.db_mut().load_font_data(font.to_vec());
        }
        for bytes in imhotep_core::fonts::BOLD {
            fs.db_mut().load_font_data(bytes.to_vec());
        }
        Mutex::new(fs)
    })
}

fn font_cache() -> &'static Mutex<HashMap<cosmic_text::fontdb::ID, FontData>> {
    FONT_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Default)]
pub struct OverlayState {
    pub vector: Option<(String, String)>,
    pub marquee: Option<(f64, f64, f64, f64)>,
    pub smart_guides: Vec<SmartGuide>,
    pub draft_shape: Option<(f64, f64, f64, f64)>,
    pub pen_anchors: Vec<VectorAnchor>,
    pub proto_wire: Option<(f64, f64, f64, f64)>,
}

pub(crate) fn edit_geometry(
    props: &CanvasProps,
    id: &str,
    draft: Option<&str>,
) -> Option<(Affine, Vec<imhotep_core::vector::VectorContour>)> {
    let n = props.document.node(id)?;
    let r = props.layout.get(id)?;
    if n.locked
        || !n.visible
        || r.width <= 0.
        || r.height <= 0.
        || n.page_id.as_deref().unwrap_or("page-1") != props.active_page
    {
        return None;
    }
    let tf = Affine::translate((r.x, r.y))
        * Affine::rotate_about(
            n.rotation.unwrap_or_default().to_radians(),
            (r.width / 2., r.height / 2.),
        )
        * Affine::scale_non_uniform(
            r.width / n.path_width.unwrap_or(r.width).max(1.),
            r.height / n.path_height.unwrap_or(r.height).max(1.),
        );
    Some((
        tf,
        path_to_contours(&parse_svg_path(draft.or(n.path_data.as_deref())?).ok()?),
    ))
}

/// Builds a complete GPU-ready `vello::Scene` for the canvas viewport.
pub fn build_vello_scene(
    props: &CanvasProps,
    overlay: &OverlayState,
    viewport_w: f64,
    viewport_h: f64,
    scale_factor: f64,
) -> Scene {
    let mut scene = Scene::new();
    let dpr = Affine::scale(scale_factor);
    let cam = props.camera;
    let world_to_phys =
        dpr * Affine::translate((cam.offset_x, cam.offset_y)) * Affine::scale(cam.zoom);

    // 1. Canvas background (Paper-inspired warm alabaster light / obsidian dark)
    let bg = if props.dark_canvas {
        Color::from_rgba8(10, 10, 9, 255)
    } else {
        Color::from_rgba8(236, 234, 228, 255)
    };
    scene.fill(
        Fill::NonZero,
        dpr,
        bg,
        None,
        &Rect::new(0.0, 0.0, viewport_w, viewport_h),
    );

    // 2. Subtle dot/line pixel grid
    if props.show_grid {
        draw_grid(&mut scene, props, viewport_w, viewport_h, scale_factor);
    }

    // Scrub the timeline in Motion mode, otherwise follow live agent events.
    let mut anim_overrides = HashMap::new();
    for (node, anim, playback) in imhotep_core::semantic::tracks(&props.document) {
        let elapsed = if props.mode == crate::StudioMode::Motion {
            props.animation_time_ms
        } else if let Some(trigger) = playback.trigger.as_deref() {
            if !imhotep_core::semantic::EVENTS.contains(&(trigger, props.agent_state))
                || props.agent_state == Default::default()
            {
                continue;
            }
            props.agent_elapsed_ms
        } else {
            continue;
        };
        if let Some(t) = playback.time(anim, elapsed) {
            let mut track = anim.clone();
            track.loop_anim = false;
            anim_overrides.insert(node.id.clone(), evaluate_animation(&track, t));
        }
    }

    // 4. Render document tree for active page
    let roots: Vec<&Node> = props
        .document
        .nodes
        .iter()
        .filter(|n| {
            n.parent_id.is_none() && n.page_id.as_deref().unwrap_or("page-1") == props.active_page
        })
        .collect();

    for root in roots {
        if !root.visible {
            continue;
        }
        if root.clip == Some(true)
            && root.effects.is_empty()
            && !anim_overrides.contains_key(&root.id)
        {
            if let Some(r) = props.layout.get(&root.id) {
                let (x, y) = cam.world_to_screen(r.x, r.y);
                let (right, bottom) = cam.world_to_screen(r.right(), r.bottom());
                if right < -80. || bottom < -80. || x > viewport_w + 80. || y > viewport_h + 80. {
                    continue;
                }
            }
        }
        // Subtle ambient artboard shadow so top-level frames float cleanly on the canvas
        if root.node_type == NodeType::Frame && root.visible {
            if let Some(r) = props.layout.get(&root.id) {
                let rad = props.document.resolve_number(root, "radius").unwrap_or(0.0);
                let shadow_col = if props.dark_canvas {
                    Color::from_rgba8(0, 0, 0, 110)
                } else {
                    Color::from_rgba8(15, 23, 42, 18)
                };
                scene.draw_blurred_rounded_rect(
                    world_to_phys * Affine::translate((r.x, r.y + 4.0)),
                    Rect::new(0.0, 0.0, r.width, r.height),
                    shadow_col,
                    rad,
                    12.0,
                );
            }
        }
        draw_node_recursive(
            &mut scene,
            &props.document,
            root,
            &props.layout,
            &anim_overrides,
            props.agent_state,
            world_to_phys,
        );
        // Frame title label above top-level frames (Paper/Figma-style)
        if root.node_type == NodeType::Frame {
            if let Some(r) = props.layout.get(&root.id) {
                let (sx, sy) = cam.world_to_screen(r.x, r.y);
                let label_color = if props.selected.contains(&root.id) {
                    selection_color(255)
                } else if props.dark_canvas {
                    Color::from_rgba8(148, 148, 156, 255)
                } else {
                    Color::from_rgba8(100, 100, 108, 255)
                };
                draw_simple_text(
                    &mut scene,
                    &root.name,
                    11.0,
                    500,
                    "Inter",
                    label_color,
                    dpr * Affine::translate((sx, sy - 19.0)),
                    (r.width * cam.zoom).max(160.0),
                );
            }
        }
    }

    if let Some(preview) = &props.preview {
        for root in preview
            .document
            .nodes
            .iter()
            .filter(|n| n.parent_id.is_none() && n.page_id.as_ref() == Some(&props.active_page))
        {
            draw_node_recursive(
                &mut scene,
                &preview.document,
                root,
                &preview.layout,
                &HashMap::new(),
                props.agent_state,
                world_to_phys,
            );
            let (sx, sy) = cam.world_to_screen(root.x, root.y);
            draw_simple_text(
                &mut scene,
                "Kendrick · prévia JSX",
                12.,
                700,
                "Inter",
                selection_color(255),
                dpr * Affine::translate((sx, sy - 20.)),
                220.,
            );
        }
    }

    // 5. Prototype Mode noodle wires
    if props.mode == StudioMode::Prototype {
        draw_prototype_wires(&mut scene, props, overlay, world_to_phys);
    }

    // 6. Selection outline, 8-point resize handles & rotation handle
    if let Some(sb) = selection_bounds(&props.selected, &props.layout) {
        let accent = selection_color(255);
        let (x0, y0) = cam.world_to_screen(sb.x, sb.y);
        let (x1, y1) = cam.world_to_screen(sb.right(), sb.bottom());
        let sel_rect = Rect::new(x0, y0, x1, y1);
        scene.stroke(&Stroke::new(1.25), dpr, accent, None, &sel_rect);

        // Draw 8 resize handles + rotation handle
        if props.vector_editing.is_none() {
            let handles = ResizeHandle::handle_positions(sb, cam.zoom);
            let rot_pos = handles[8];
            let (rx, ry) = cam.world_to_screen(rot_pos.1, rot_pos.2);
            let (tx, ty) = cam.world_to_screen(sb.center_x(), sb.y);
            scene.stroke(
                &Stroke::new(1.0),
                dpr,
                accent,
                None,
                &Line::new(Point::new(tx, ty), Point::new(rx, ry)),
            );
            scene.fill(
                Fill::NonZero,
                dpr,
                Color::WHITE,
                None,
                &Circle::new((rx, ry), 4.0),
            );
            scene.stroke(
                &Stroke::new(1.35),
                dpr,
                accent,
                None,
                &Circle::new((rx, ry), 4.0),
            );

            for &(_, hx, hy) in &handles[..8] {
                let (shx, shy) = cam.world_to_screen(hx, hy);
                let hr = RoundedRect::new(shx - 3.5, shy - 3.5, shx + 3.5, shy + 3.5, 1.5);
                scene.fill(Fill::NonZero, dpr, Color::WHITE, None, &hr);
                scene.stroke(&Stroke::new(1.35), dpr, accent, None, &hr);
            }
        }

        // Dimensions pill below selection
        let dim_label = format!("{} × {}", sb.width.round() as i64, sb.height.round() as i64);
        let pill_w = (dim_label.len() as f64 * 6.2) + 12.0;
        let pill_x = (x0 + x1) / 2.0 - pill_w / 2.0;
        let pill_y = y1 + 8.0;
        scene.fill(
            Fill::NonZero,
            dpr,
            accent,
            None,
            &RoundedRect::new(pill_x, pill_y, pill_x + pill_w, pill_y + 18.0, 4.5),
        );
        draw_simple_text(
            &mut scene,
            &dim_label,
            10.5,
            500,
            "Inter",
            Color::WHITE,
            dpr * Affine::translate((pill_x + 6.0, pill_y + 2.0)),
            pill_w,
        );
    }

    // 7. Hover highlight & Dev Mode redlines (Alt + hover or Dev Mode)
    if let Some(hid) = &props.hovered {
        if !props.selected.contains(hid) {
            if let Some(hr) = props.layout.get(hid) {
                let (x0, y0) = cam.world_to_screen(hr.x, hr.y);
                let (x1, y1) = cam.world_to_screen(hr.right(), hr.bottom());
                let hover_col = if props.mode == StudioMode::Dev || props.alt_pressed {
                    Color::from_rgba8(244, 63, 94, 255)
                } else {
                    selection_color(180)
                };
                scene.stroke(
                    &Stroke::new(1.2),
                    dpr,
                    hover_col,
                    None,
                    &Rect::new(x0, y0, x1, y1),
                );
                if props.mode == StudioMode::Dev || props.alt_pressed {
                    if let Some(sb) = selection_bounds(&props.selected, &props.layout) {
                        draw_dev_redlines(&mut scene, sb, *hr, cam, dpr);
                    }
                }
            }
        }
    }

    // 8. Vector / Pen Tool anchors & Bezier handles
    if !overlay.pen_anchors.is_empty() {
        draw_vector_anchors(&mut scene, &overlay.pen_anchors, cam, dpr);
    } else if let Some(vid) = &props.vector_editing {
        let draft = overlay
            .vector
            .as_ref()
            .filter(|v| v.0 == *vid)
            .map(|v| v.1.as_str());
        if let Some((tf, paths)) = edit_geometry(props, vid, draft) {
            for mut path in paths {
                for a in &mut path.anchors {
                    let p = tf * Point::new(a.x, a.y);
                    a.x = p.x;
                    a.y = p.y;
                    for h in [&mut a.handle_in, &mut a.handle_out].into_iter().flatten() {
                        let p = tf * Point::from(*h);
                        *h = (p.x, p.y);
                    }
                }
                draw_vector_anchors(&mut scene, &path.anchors, cam, dpr);
            }
        }
    }

    // 9. Smart alignment guides
    let guide_color = Color::from_rgba8(244, 63, 94, 230);
    for g in &overlay.smart_guides {
        let (x1, y1) = cam.world_to_screen(g.x1, g.y1);
        let (x2, y2) = cam.world_to_screen(g.x2, g.y2);
        scene.stroke(
            &Stroke::new(1.0),
            dpr,
            guide_color,
            None,
            &Line::new(Point::new(x1, y1), Point::new(x2, y2)),
        );
    }

    // 10. Marquee selection box or drag-create draft preview
    if let Some((x0, y0, x1, y1)) = overlay.marquee {
        let (sx0, sy0) = cam.world_to_screen(x0.min(x1), y0.min(y1));
        let (sx1, sy1) = cam.world_to_screen(x0.max(x1), y0.max(y1));
        let r = Rect::new(sx0, sy0, sx1, sy1);
        scene.fill(Fill::NonZero, dpr, selection_color(32), None, &r);
        scene.stroke(&Stroke::new(1.0), dpr, selection_color(220), None, &r);
    }
    if let Some((x0, y0, x1, y1)) = overlay.draft_shape {
        let (sx0, sy0) = cam.world_to_screen(x0.min(x1), y0.min(y1));
        let (sx1, sy1) = cam.world_to_screen(x0.max(x1), y0.max(y1));
        let r = Rect::new(sx0, sy0, sx1, sy1);
        scene.fill(Fill::NonZero, dpr, selection_color(45), None, &r);
        scene.stroke(&Stroke::new(1.5), dpr, selection_color(255), None, &r);
    }

    // 11. Rulers
    if props.show_rulers {
        draw_rulers(&mut scene, props, viewport_w, viewport_h, dpr);
    }

    for (name, x, y) in &props.agents {
        let (sx, sy) = cam.world_to_screen(*x, *y);
        let tr = dpr * Affine::translate((sx, sy));
        let hash = name
            .bytes()
            .fold(0usize, |v, c| v.wrapping_mul(31).wrapping_add(c as usize));
        let (red, green, blue) = [
            (98, 63, 215),
            (0, 119, 108),
            (197, 67, 72),
            (32, 100, 198),
            (151, 74, 7),
            (169, 48, 148),
        ][hash % 6];
        let color = Color::from_rgba8(red, green, blue, 255);
        let mut arrow = BezPath::new();
        arrow.move_to((0., 0.));
        arrow.line_to((6., 21.));
        arrow.line_to((10., 11.));
        arrow.line_to((21., 8.));
        arrow.close_path();
        scene.stroke(&Stroke::new(3.), tr, Color::WHITE, None, &arrow);
        scene.fill(Fill::NonZero, tr, color, None, &arrow);
        let name = name.chars().take(20).collect::<String>();
        let w = 24. + name.chars().count() as f64 * 8.;
        scene.fill(
            Fill::NonZero,
            tr,
            color,
            None,
            &RoundedRect::new(12., 15., 12. + w, 39., 7.),
        );
        draw_simple_text(
            &mut scene,
            &name,
            12.,
            600,
            "Inter",
            Color::WHITE,
            tr * Affine::translate((21., 19.)),
            w,
        );
    }
    if props.show_grid {
        let ink = if props.dark_canvas {
            Color::WHITE
        } else {
            Color::from_rgb8(52, 54, 51)
        };
        let step = 10_f64.powf((66. / cam.zoom).log10().ceil());
        for vertical in [false, true] {
            let limit = if vertical { viewport_h } else { viewport_w };
            let offset = if vertical { cam.offset_y } else { cam.offset_x };
            let bounds = if vertical {
                Rect::new(0., 0., 24., limit)
            } else {
                Rect::new(0., 0., limit, 20.)
            };
            scene.fill(Fill::NonZero, dpr, bg, None, &bounds);
            let mut mark = ((24. - offset) / (cam.zoom * step)).ceil() * step;
            for _ in 0..256 {
                let px = offset + mark * cam.zoom;
                if px >= limit {
                    break;
                }
                let tr = if vertical {
                    dpr * Affine::translate((1., px)) * Affine::rotate(-std::f64::consts::FRAC_PI_2)
                } else {
                    dpr * Affine::translate((px, 2.))
                };
                draw_simple_text(
                    &mut scene,
                    &format!("{mark:.0}"),
                    11.5,
                    400,
                    "JetBrains Mono",
                    ink,
                    tr,
                    72.,
                );
                mark += step;
            }
        }
    }
    scene
}

fn draw_node_recursive(
    scene: &mut Scene,
    doc: &Document,
    node: &Node,
    layout: &HashMap<String, ComputedRect>,
    anim_overrides: &HashMap<String, imhotep_core::motion::AnimatedValues>,
    agent_state: imhotep_core::avatar::AvatarState,
    world_to_phys: Affine,
) {
    if !node.visible {
        return;
    }
    let Some(&base_rect) = layout.get(&node.id) else {
        return;
    };

    let anim = anim_overrides.get(&node.id);
    let rx = base_rect.x + anim.and_then(|a| a.x).unwrap_or(0.0);
    let ry = base_rect.y + anim.and_then(|a| a.y).unwrap_or(0.0);
    let rw = anim.and_then(|a| a.width).unwrap_or(base_rect.width);
    let rh = anim.and_then(|a| a.height).unwrap_or(base_rect.height);
    let rot = anim
        .and_then(|a| a.rotation)
        .or(node.rotation)
        .unwrap_or(0.0);
    let opacity = anim
        .and_then(|a| a.opacity)
        .or(node.opacity)
        .unwrap_or(1.0)
        .clamp(0.0, 1.0) as f32;

    let mut local_tf = world_to_phys * Affine::translate((rx, ry));
    if let Some(scale) = anim.and_then(|a| a.scale) {
        local_tf = local_tf
            * Affine::translate((rw / 2., rh / 2.))
            * Affine::scale(scale)
            * Affine::translate((-rw / 2., -rh / 2.));
    }
    if rot.abs() > 1e-4 {
        local_tf = local_tf
            * Affine::translate((rw / 2.0, rh / 2.0))
            * Affine::rotate(rot.to_radians())
            * Affine::translate((-rw / 2.0, -rh / 2.0));
    }

    let shape_path = node_local_path(node, rw, rh);

    // Push blend/opacity layer if needed
    let needs_layer = opacity < 0.999 || node.blend_mode != BlendMode::Normal;
    if needs_layer {
        let mix = to_vello_mix(node.blend_mode);
        let bounds = Rect::new(-64.0, -64.0, rw + 64.0, rh + 64.0);
        scene.push_layer(
            Fill::NonZero,
            vello::peniko::BlendMode::new(mix, Compose::SrcOver),
            opacity,
            local_tf,
            &bounds,
        );
    }

    // Drop shadows (soft multi-ring approximation for crisp GPU shadow)
    for eff in node.effects.iter().rev() {
        if let Effect::DropShadow {
            spread,
            x,
            y,
            blur,
            color,
            visible: true,
            ..
        } = eff
        {
            if let Some(col) = hex_to_vello_color(color, 1.0) {
                let rad = doc.resolve_number(node, "radius").unwrap_or(0.0);
                let rect = Rect::new(x - spread, y - spread, x + rw + spread, y + rh + spread);
                if rect.width() <= 0. || rect.height() <= 0. {
                    continue;
                }
                let rad = (rad + spread).max(0.);
                scene.draw_blurred_rounded_rect(local_tf, rect, col, rad, (*blur / 2.0).max(0.5));
            }
        }
    }

    // Fills
    match node.node_type {
        NodeType::Image => {
            if let Some(data) = node.src.as_deref().and_then(bitmap) {
                let scale = (rw / data.width as f64).max(rh / data.height as f64);
                let tf = local_tf
                    * Affine::translate((
                        (rw - data.width as f64 * scale) / 2.,
                        (rh - data.height as f64 * scale) / 2.,
                    ))
                    * Affine::scale(scale);
                scene.push_layer(
                    Fill::NonZero,
                    Mix::Normal,
                    1.,
                    local_tf,
                    &Rect::new(0., 0., rw, rh),
                );
                scene.draw_image(&data, tf);
                scene.pop_layer();
            }
        }
        NodeType::Text => {
            let color_hex = anim
                .and_then(|a| a.fill.clone())
                .or_else(|| doc.resolve_color(node, "fill"))
                .unwrap_or_else(|| "#181920".into());
            let col = hex_to_vello_color(&color_hex, 1.0).unwrap_or(Color::BLACK);
            let fs = doc.resolve_number(node, "fontSize").unwrap_or(16.0);
            let fw = node.font_weight.unwrap_or(400);
            let fam = node.font_family.as_deref().unwrap_or("Inter");
            let origin = imhotep_layout::responsive::cell_origin(node, rh, fs);
            draw_text_runs(
                node.emphasis(),
                scene,
                node.text.as_deref().unwrap_or(""),
                fs as f32,
                fw,
                fam,
                col,
                local_tf * Affine::translate(origin),
                rw,
            );
        }
        NodeType::Avatar => {
            if let Some(props) = node.avatar.as_ref() {
                let mut avatar = props.clone();
                if node.semantic.as_ref().is_some_and(|s| s.agent) {
                    avatar.state = agent_state;
                }
                draw_avatar(scene, &node.name, &avatar, rw, rh, local_tf);
            }
        }
        NodeType::Icon => {
            let color_hex = doc
                .resolve_color(node, "fill")
                .unwrap_or_else(|| "#242735".into());
            let col = hex_to_vello_color(&color_hex, 1.0).unwrap_or(Color::BLACK);
            let circle = Circle::new((rw / 2.0, rh / 2.0), rw.min(rh) * 0.38);
            scene.stroke(&Stroke::new(1.8), local_tf, col, None, &circle);
        }
        _ => {
            let fills = if let Some(af) = anim.and_then(|a| a.fill.as_ref()) {
                vec![Paint::Solid {
                    color: af.clone(),
                    opacity: 1.0,
                    visible: true,
                }]
            } else {
                node.effective_fills(doc)
            };
            for paint in &fills {
                if let Some(brush) = paint_to_vello_brush(paint, rw, rh) {
                    scene.fill(
                        Fill::NonZero,
                        local_tf,
                        &brush,
                        texture_transform(paint, rw, rh),
                        &shape_path,
                    );
                }
            }
            for st in &node.effective_strokes(doc) {
                if let Some(brush) = paint_to_vello_brush(&st.paint, rw, rh) {
                    let mut stroke = Stroke::new(st.width);
                    if !st.dash.is_empty() {
                        stroke = stroke.with_dashes(0.0, st.dash.clone());
                    }
                    scene.stroke(
                        &stroke,
                        local_tf,
                        &brush,
                        texture_transform(&st.paint, rw, rh),
                        &shape_path,
                    );
                }
            }
        }
    }

    // Children (with optional frame clipping or sibling mask!)
    if node.node_type == NodeType::Frame {
        let children = doc.children_of(&node.id);
        if !children.is_empty() {
            let clipped = node.clip == Some(true);
            if clipped {
                scene.push_clip_layer(Fill::NonZero, local_tf, &shape_path);
            }
            let mut active_mask = false;
            for child in children {
                if child.is_mask && child.visible {
                    if let Some(cr) = layout.get(&child.id) {
                        let mpath = node_local_path(child, cr.width, cr.height);
                        if active_mask {
                            scene.pop_layer();
                        }
                        let mtf = world_to_phys
                            * Affine::translate((cr.x, cr.y))
                            * Affine::rotate_about(
                                child.rotation.unwrap_or_default().to_radians(),
                                (cr.width / 2., cr.height / 2.),
                            );
                        scene.push_clip_layer(Fill::NonZero, mtf, &mpath);
                        active_mask = true;
                        continue;
                    }
                }
                draw_node_recursive(
                    scene,
                    doc,
                    child,
                    layout,
                    anim_overrides,
                    agent_state,
                    world_to_phys,
                );
            }
            if active_mask {
                scene.pop_layer();
            }
            if clipped {
                scene.pop_layer();
            }
        }
    }

    if needs_layer {
        scene.pop_layer();
    }
}

fn draw_simple_text(
    scene: &mut Scene,
    text: &str,
    font_size: f32,
    weight: u16,
    family_name: &str,
    color: Color,
    transform: Affine,
    max_width: f64,
) {
    draw_text_runs(
        None,
        scene,
        text,
        font_size,
        weight,
        family_name,
        color,
        transform,
        max_width,
    )
}
fn draw_text_runs(
    emphasis: Option<&str>,
    scene: &mut Scene,
    text: &str,
    font_size: f32,
    weight: u16,
    family_name: &str,
    color: Color,
    transform: Affine,
    max_width: f64,
) {
    if text.is_empty() {
        return;
    }
    let Ok(mut fs) = font_system().lock() else {
        return;
    };
    let line_height = (font_size * 1.35).max(12.0);
    let mut buffer = Buffer::new(&mut fs, Metrics::new(font_size, line_height));
    buffer.set_size(&mut fs, Some(max_width.max(24.0) as f32), None);

    let family = match family_name {
        "JetBrains Mono" | "monospace" => Family::Name("JetBrains Mono"),
        "Inter" | "Newsreader" => Family::Name(family_name),
        _ => Family::SansSerif,
    };
    let weight = match family_name {
        "Inter" | "Newsreader" | "JetBrains Mono" | "monospace" => {
            if weight >= 600 {
                700
            } else {
                400
            }
        }
        _ => weight,
    };
    let attrs = Attrs::new().family(family).weight(Weight(weight));
    if let Some(phrase) = emphasis {
        let mut parts = Vec::new();
        let mut start = 0;
        for (i, part) in text.match_indices(phrase) {
            if start < i {
                parts.push((&text[start..i], attrs.clone()))
            }
            parts.push((part, attrs.clone().weight(Weight(700))));
            start = i + part.len();
        }
        if start < text.len() {
            parts.push((&text[start..], attrs.clone()))
        }
        buffer.set_rich_text(&mut fs, parts, &attrs, Shaping::Advanced, None);
    } else {
        buffer.set_text(&mut fs, text, &attrs, Shaping::Advanced, None);
    }
    buffer.shape_until_scroll(&mut fs, false);

    let mut runs: Vec<(cosmic_text::fontdb::ID, Vec<Glyph>)> = Vec::new();
    for run in buffer.layout_runs() {
        for glyph in run.glyphs.iter() {
            let phys = glyph.physical((0.0, 0.0), 1.0);
            let g = Glyph {
                id: phys.cache_key.glyph_id as u32,
                x: phys.x as f32,
                y: run.line_y + phys.y as f32,
            };
            if let Some(last) = runs.last_mut() {
                if last.0 == phys.cache_key.font_id {
                    last.1.push(g);
                    continue;
                }
            }
            runs.push((phys.cache_key.font_id, vec![g]));
        }
    }

    let Ok(mut cache) = font_cache().lock() else {
        return;
    };
    for (font_id, glyphs) in runs {
        let font_data = cache.entry(font_id).or_insert_with(|| {
            let mut data = Vec::new();
            let mut index = 0u32;
            fs.db().with_face_data(font_id, |bytes, face_idx| {
                data = bytes.to_vec();
                index = face_idx;
            });
            FontData::new(Blob::new(Arc::new(data)), index)
        });
        if !font_data.data.as_ref().is_empty() {
            scene
                .draw_glyphs(font_data)
                .font_size(font_size)
                .transform(transform)
                .brush(color)
                .draw(Fill::NonZero, glyphs.into_iter());
        }
    }
}

fn draw_avatar(
    scene: &mut Scene,
    name: &str,
    props: &imhotep_core::AvatarProps,
    rw: f64,
    rh: f64,
    local_tf: Affine,
) {
    let Ok(frame) = imhotep_core::avatar_frame(name, props) else {
        return;
    };
    let fit = local_tf * Affine::scale_non_uniform(rw / 100.0, rh / 100.0);
    let root = Affine::new(frame.root);
    let body =
        hex_to_vello_color(&frame.color, 1.0).unwrap_or(Color::from_rgba8(255, 106, 26, 255));
    let ink = hex_to_vello_color(&frame.ink, 1.0).unwrap_or(Color::from_rgba8(21, 21, 21, 255));
    let paths: HashMap<&str, (&str, bool)> = frame
        .paths
        .iter()
        .map(|p| (p.id.as_str(), (p.d.as_str(), p.even_odd)))
        .collect();
    for shape in &frame.shapes {
        match shape {
            imhotep_core::FrameShape::Slice { path, matrix } => {
                let Some((d, even_odd)) = paths.get(path.as_str()) else {
                    continue;
                };
                let Ok(bez) = parse_svg_path(d) else {
                    continue;
                };
                let tf = fit * root * Affine::new(*matrix);
                let fill = if *even_odd {
                    Fill::EvenOdd
                } else {
                    Fill::NonZero
                };
                scene.fill(fill, tf, body, None, &bez);
            }
            imhotep_core::FrameShape::Eye { matrix, mark } => {
                let tf = fit * root * Affine::new(*matrix);
                match mark {
                    imhotep_core::EyeMark::Pill {
                        x,
                        y,
                        width,
                        height,
                        radius,
                    } => {
                        let rect = RoundedRect::new(*x, *y, *x + *width, *y + *height, *radius);
                        scene.fill(Fill::NonZero, tf, ink, None, &rect);
                    }
                    imhotep_core::EyeMark::Arc { d, stroke_width } => {
                        if let Ok(bez) = parse_svg_path(d) {
                            scene.stroke(
                                &Stroke::new(*stroke_width).with_caps(vello::kurbo::Cap::Round),
                                tf,
                                ink,
                                None,
                                &bez,
                            );
                        }
                    }
                    imhotep_core::EyeMark::Path { d } => {
                        if let Ok(bez) = parse_svg_path(d) {
                            scene.fill(Fill::NonZero, tf, ink, None, &bez);
                        }
                    }
                }
            }
        }
    }
}

fn draw_grid(scene: &mut Scene, props: &CanvasProps, vw: f64, vh: f64, scale_factor: f64) {
    let cam = props.camera;
    let dpr = Affine::scale(scale_factor);
    let step = if cam.zoom < 0.35 {
        64.0
    } else if cam.zoom < 0.8 {
        32.0
    } else {
        20.0
    };
    let (wx0, wy0) = cam.screen_to_world(0.0, 0.0);
    let (wx1, wy1) = cam.screen_to_world(vw, vh);
    let col = if props.dark_canvas {
        Color::from_rgba8(255, 255, 255, 28)
    } else {
        Color::from_rgba8(24, 24, 27, 28)
    };
    let mut x = (wx0 / step).floor() * step;
    while x <= wx1 {
        let (sx, _) = cam.world_to_screen(x, 0.0);
        let mut y = (wy0 / step).floor() * step;
        while y <= wy1 {
            let (_, sy) = cam.world_to_screen(0.0, y);
            scene.fill(Fill::NonZero, dpr, col, None, &Circle::new((sx, sy), 0.9));
            y += step;
        }
        x += step;
    }
}

fn draw_rulers(scene: &mut Scene, props: &CanvasProps, vw: f64, vh: f64, dpr: Affine) {
    let size = 20.0;
    let bg = if props.dark_canvas {
        Color::from_rgba8(32, 34, 42, 235)
    } else {
        Color::from_rgba8(248, 250, 252, 240)
    };
    let tick_col = if props.dark_canvas {
        Color::from_rgba8(148, 163, 184, 180)
    } else {
        Color::from_rgba8(100, 116, 139, 200)
    };
    scene.fill(Fill::NonZero, dpr, bg, None, &Rect::new(0.0, 0.0, vw, size));
    scene.fill(
        Fill::NonZero,
        dpr,
        bg,
        None,
        &Rect::new(0.0, size, size, vh),
    );

    let cam = props.camera;
    let step = if cam.zoom < 0.4 { 100.0 } else { 50.0 };
    let (wx0, wy0) = cam.screen_to_world(size, size);
    let (wx1, wy1) = cam.screen_to_world(vw, vh);

    let mut x = (wx0 / step).floor() * step;
    while x <= wx1 {
        let (sx, _) = cam.world_to_screen(x, 0.0);
        if sx >= size {
            scene.stroke(
                &Stroke::new(1.0),
                dpr,
                tick_col,
                None,
                &Line::new((sx, size - 6.0), (sx, size)),
            );
        }
        x += step;
    }
    let mut y = (wy0 / step).floor() * step;
    while y <= wy1 {
        let (_, sy) = cam.world_to_screen(0.0, y);
        if sy >= size {
            scene.stroke(
                &Stroke::new(1.0),
                dpr,
                tick_col,
                None,
                &Line::new((size - 6.0, sy), (size, sy)),
            );
        }
        y += step;
    }
}

fn draw_prototype_wires(
    scene: &mut Scene,
    props: &CanvasProps,
    overlay: &OverlayState,
    world_to_phys: Affine,
) {
    let wire_col = Color::from_rgba8(59, 130, 246, 235);
    for inter in &props.document.interactions {
        let (Some(src), Some(dst)) = (
            props.layout.get(&inter.source_id),
            inter.target_id.as_deref().and_then(|t| props.layout.get(t)),
        ) else {
            continue;
        };
        let p0 = Point::new(src.right(), src.center_y());
        let p3 = Point::new(dst.x, dst.center_y());
        draw_bezier_wire(scene, p0, p3, wire_col, world_to_phys);
    }
    if let Some((x0, y0, x1, y1)) = overlay.proto_wire {
        draw_bezier_wire(
            scene,
            Point::new(x0, y0),
            Point::new(x1, y1),
            Color::from_rgba8(16, 185, 129, 240),
            world_to_phys,
        );
    }
}

fn draw_bezier_wire(scene: &mut Scene, p0: Point, p3: Point, col: Color, tf: Affine) {
    let dx = ((p3.x - p0.x).abs() * 0.45).max(40.0);
    let mut path = BezPath::new();
    path.move_to(p0);
    path.curve_to(Point::new(p0.x + dx, p0.y), Point::new(p3.x - dx, p3.y), p3);
    scene.stroke(&Stroke::new(2.2), tf, col, None, &path);
    scene.fill(Fill::NonZero, tf, col, None, &Circle::new(p0, 4.5));
    // Arrowhead
    let mut head = BezPath::new();
    head.move_to(Point::new(p3.x - 10.0, p3.y - 5.0));
    head.line_to(p3);
    head.line_to(Point::new(p3.x - 10.0, p3.y + 5.0));
    scene.stroke(&Stroke::new(2.2), tf, col, None, &head);
}

fn draw_dev_redlines(
    scene: &mut Scene,
    sel: ComputedRect,
    other: ComputedRect,
    cam: crate::Camera,
    dpr: Affine,
) {
    let red = Color::from_rgba8(244, 63, 94, 240);
    // Horizontal gap
    if sel.right() < other.x {
        let gap = (other.x - sel.right()).round();
        let y = sel.center_y();
        let (x0, sy) = cam.world_to_screen(sel.right(), y);
        let (x1, _) = cam.world_to_screen(other.x, y);
        scene.stroke(
            &Stroke::new(1.2),
            dpr,
            red,
            None,
            &Line::new((x0, sy), (x1, sy)),
        );
        draw_simple_text(
            scene,
            &format!("{gap:.0}px"),
            10.0,
            600,
            "JetBrains Mono",
            red,
            dpr * Affine::translate(((x0 + x1) / 2.0 - 12.0, sy - 14.0)),
            60.0,
        );
    } else if other.right() < sel.x {
        let gap = (sel.x - other.right()).round();
        let y = sel.center_y();
        let (x0, sy) = cam.world_to_screen(other.right(), y);
        let (x1, _) = cam.world_to_screen(sel.x, y);
        scene.stroke(
            &Stroke::new(1.2),
            dpr,
            red,
            None,
            &Line::new((x0, sy), (x1, sy)),
        );
        draw_simple_text(
            scene,
            &format!("{gap:.0}px"),
            10.0,
            600,
            "JetBrains Mono",
            red,
            dpr * Affine::translate(((x0 + x1) / 2.0 - 12.0, sy - 14.0)),
            60.0,
        );
    }
    // Vertical gap
    if sel.bottom() < other.y {
        let gap = (other.y - sel.bottom()).round();
        let x = sel.center_x();
        let (sx, y0) = cam.world_to_screen(x, sel.bottom());
        let (_, y1) = cam.world_to_screen(x, other.y);
        scene.stroke(
            &Stroke::new(1.2),
            dpr,
            red,
            None,
            &Line::new((sx, y0), (sx, y1)),
        );
        draw_simple_text(
            scene,
            &format!("{gap:.0}px"),
            10.0,
            600,
            "JetBrains Mono",
            red,
            dpr * Affine::translate((sx + 6.0, (y0 + y1) / 2.0 - 6.0)),
            60.0,
        );
    }
}

fn draw_vector_anchors(
    scene: &mut Scene,
    anchors: &[VectorAnchor],
    cam: crate::Camera,
    dpr: Affine,
) {
    let accent = selection_color(255);
    let handle_col = selection_color(255);

    if anchors.len() >= 2 {
        let mut p = BezPath::new();
        let (sx0, sy0) = cam.world_to_screen(anchors[0].x, anchors[0].y);
        p.move_to(Point::new(sx0, sy0));
        for pair in anchors.windows(2) {
            let a = &pair[0];
            let b = &pair[1];
            let (bx, by) = cam.world_to_screen(b.x, b.y);
            match (a.handle_out, b.handle_in) {
                (Some((c1x, c1y)), Some((c2x, c2y))) => {
                    let (sc1x, sc1y) = cam.world_to_screen(c1x, c1y);
                    let (sc2x, sc2y) = cam.world_to_screen(c2x, c2y);
                    p.curve_to((sc1x, sc1y), (sc2x, sc2y), (bx, by));
                }
                _ => p.line_to((bx, by)),
            }
        }
        scene.stroke(&Stroke::new(2.0), dpr, accent, None, &p);
    }

    for a in anchors {
        let (ax, ay) = cam.world_to_screen(a.x, a.y);
        for h in [a.handle_in, a.handle_out].into_iter().flatten() {
            let (hx, hy) = cam.world_to_screen(h.0, h.1);
            scene.stroke(
                &Stroke::new(1.0),
                dpr,
                handle_col,
                None,
                &Line::new((ax, ay), (hx, hy)),
            );
            scene.fill(
                Fill::NonZero,
                dpr,
                Color::WHITE,
                None,
                &Circle::new((hx, hy), 3.5),
            );
            scene.stroke(
                &Stroke::new(1.2),
                dpr,
                handle_col,
                None,
                &Circle::new((hx, hy), 3.5),
            );
        }
        let r = Rect::new(ax - 4.0, ay - 4.0, ax + 4.0, ay + 4.0);
        scene.fill(Fill::NonZero, dpr, Color::WHITE, None, &r);
        scene.stroke(&Stroke::new(1.5), dpr, accent, None, &r);
    }
}

fn hex_to_vello_color(hex: &str, extra_opacity: f64) -> Option<Color> {
    if hex.eq_ignore_ascii_case("none") {
        return None;
    }
    let (r, g, b, a) = parse_hex_color(hex)?;
    let alpha = ((a as f64) * extra_opacity.clamp(0.0, 1.0))
        .round()
        .clamp(0.0, 255.0) as u8;
    Some(Color::from_rgba8(r, g, b, alpha))
}

fn texture_transform(p: &Paint, w: f64, h: f64) -> Option<Affine> {
    let (width, height) = Paint::texture_size(w, h);
    matches!(
        p,
        Paint::MeshGradient { .. } | Paint::AngularGradient { .. }
    )
    .then(|| Affine::scale_non_uniform(w / width as f64, h / height as f64))
}

fn paint_to_vello_brush(paint: &Paint, w: f64, h: f64) -> Option<Brush> {
    match paint {
        Paint::MeshGradient { visible: true, .. }
        | Paint::AngularGradient { visible: true, .. } => {
            use vello::peniko::{ImageAlphaType, ImageBrush, ImageData, ImageFormat};
            static CACHE: OnceLock<Mutex<HashMap<String, ImageData>>> = OnceLock::new();
            let aspect = if matches!(paint, Paint::AngularGradient { .. }) {
                w / h
            } else {
                1.
            };
            let (width, height) = Paint::texture_size(w, h);
            let key = serde_json::to_string(&(paint, aspect, width, height)).ok()?;
            let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
            if cache.len() >= 128
                || cache.values().map(|v| v.data.len()).sum::<usize>() >= 64 * 1024 * 1024
            {
                cache.clear();
            }
            if !cache.contains_key(&key) {
                cache.insert(
                    key.clone(),
                    ImageData {
                        format: ImageFormat::Rgba8,
                        alpha_type: ImageAlphaType::AlphaPremultiplied,
                        width,
                        height,
                        data: Blob::new(Arc::new(paint.texture_pixels(w, h)?)),
                    },
                );
            }
            Some(Brush::Image(ImageBrush::new(cache.get(&key)?.clone())))
        }
        Paint::Solid {
            color,
            opacity,
            visible: true,
        } => hex_to_vello_color(color, *opacity).map(Brush::Solid),
        Paint::LinearGradient {
            angle,
            stops,
            opacity,
            visible: true,
        } => {
            let rad = angle.to_radians();
            let cx = w / 2.0;
            let cy = h / 2.0;
            let dx = (w / 2.0) * rad.cos();
            let dy = (h / 2.0) * rad.sin();
            let cs: Vec<ColorStop> = stops
                .iter()
                .filter_map(|s| {
                    hex_to_vello_color(&s.color, *opacity).map(|c| ColorStop {
                        offset: s.offset as f32,
                        color: c.into(),
                    })
                })
                .collect();
            if cs.is_empty() {
                return None;
            }
            let grad = Gradient::new_linear((cx - dx, cy - dy), (cx + dx, cy + dy))
                .with_stops(cs.as_slice());
            Some(Brush::Gradient(grad))
        }
        Paint::RadialGradient {
            cx,
            cy,
            r: radius,
            stops,
            opacity,
            visible: true,
        } => {
            let cs: Vec<ColorStop> = stops
                .iter()
                .filter_map(|s| {
                    hex_to_vello_color(&s.color, *opacity).map(|c| ColorStop {
                        offset: s.offset as f32,
                        color: c.into(),
                    })
                })
                .collect();
            if cs.is_empty() {
                return None;
            }
            let grad = Gradient::new_radial((cx * w, cy * h), (radius * w.max(h)).max(1.0) as f32)
                .with_stops(cs.as_slice());
            Some(Brush::Gradient(grad))
        }
        _ => None,
    }
}

fn to_vello_mix(b: BlendMode) -> Mix {
    match b {
        BlendMode::Normal => Mix::Normal,
        BlendMode::Multiply => Mix::Multiply,
        BlendMode::Screen => Mix::Screen,
        BlendMode::Overlay => Mix::Overlay,
        BlendMode::Darken => Mix::Darken,
        BlendMode::Lighten => Mix::Lighten,
        BlendMode::ColorDodge => Mix::ColorDodge,
        BlendMode::ColorBurn => Mix::ColorBurn,
        BlendMode::HardLight => Mix::HardLight,
        BlendMode::SoftLight => Mix::SoftLight,
        BlendMode::Difference => Mix::Difference,
        BlendMode::Exclusion => Mix::Exclusion,
    }
}
