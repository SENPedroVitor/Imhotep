//! Software rendering for hosts without a usable graphics adapter.
//! Share interaction state, hit testing, layout and the headless SVG renderer.
use crate::{program::CanvasWidgetState, Camera, DesignCanvas};
use iced::widget::{
    canvas::{self, Frame, Path, Stroke},
    image::Handle,
    shader::{Action, Program},
};
use iced::{mouse, Color, Event, Point, Rectangle, Renderer, Size, Theme};
use std::{cell::RefCell, sync::Arc};

pub struct Software(pub DesignCanvas);
struct Raster {
    doc: Arc<imhotep_core::Document>,
    camera: Camera,
    page: String,
    size: [u32; 2],
    dark: bool,
    handle: Handle,
}
#[derive(Default)]
pub struct State {
    controls: CanvasWidgetState,
}
impl canvas::Program<crate::CanvasEvent> for Software {
    type State = State;
    fn update(
        &self,
        state: &mut State,
        event: &Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<crate::CanvasEvent>> {
        self.0.update(&mut state.controls, event, bounds, cursor)
    }
    fn mouse_interaction(
        &self,
        state: &State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        self.0.mouse_interaction(&state.controls, bounds, cursor)
    }
    fn draw(
        &self,
        state: &State,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let model = self.0.draw(&state.controls, cursor, bounds);
        let p = model.props;
        let camera = p.camera;
        let mut frame = Frame::new(renderer, bounds.size());
        let point = |x, y| {
            let (a, b) = camera.world_to_screen(x, y);
            Point::new(a as f32, b as f32)
        };
        let blue = Color::from_rgb8(32, 115, 255);
        let line = Stroke::default().with_color(blue).with_width(1.5);
        let mut outline = |x, y, w, h, handles| {
            let a = point(x, y);
            let b = point(x + w, y + h);
            frame.stroke(&Path::rectangle(a, Size::new(b.x - a.x, b.y - a.y)), line);
            if handles {
                for x in [a.x, (a.x + b.x) / 2., b.x] {
                    for y in [a.y, (a.y + b.y) / 2., b.y] {
                        if x == a.x || x == b.x || y == a.y || y == b.y {
                            frame.fill_rectangle(
                                Point::new(x - 3., y - 3.),
                                Size::new(6., 6.),
                                blue,
                            );
                        }
                    }
                }
            }
        };
        if let Some(id) = p.hovered.as_ref().and_then(|id| p.layout.get(id)) {
            outline(id.x, id.y, id.width, id.height, false);
        }
        if let Some(r) = crate::interaction::selection_bounds(&p.selected, &p.layout) {
            outline(r.x, r.y, r.width, r.height, true);
        }
        for (x, y, w, h) in [model.overlay.draft_shape, model.overlay.marquee]
            .into_iter()
            .flatten()
        {
            outline(x.min(w), y.min(h), (w - x).abs(), (h - y).abs(), false);
        }
        for g in &model.overlay.smart_guides {
            frame.stroke(&Path::line(point(g.x1, g.y1), point(g.x2, g.y2)), line);
        }
        if let Some(id) = &p.vector_editing {
            let draft = model
                .overlay
                .vector
                .as_ref()
                .filter(|(node, _)| node == id)
                .map(|(_, d)| d.as_str());
            if let Some((tf, curves)) = crate::scene::edit_geometry(&p, id, draft) {
                let anchor = |x, y| {
                    let world = tf * vello::kurbo::Point::new(x, y);
                    point(world.x, world.y)
                };
                for path in curves {
                    for a in path.anchors {
                        let at = anchor(a.x, a.y);
                        for (x, y) in [a.handle_in, a.handle_out].into_iter().flatten() {
                            let control = anchor(x, y);
                            frame.stroke(&Path::line(at, control), line);
                            frame.fill(&Path::circle(control, 3.), blue);
                        }
                        frame.fill(&Path::circle(at, 4.), blue);
                    }
                }
            }
        }
        for a in &model.overlay.pen_anchors {
            frame.fill(&Path::circle(point(a.x, a.y), 4.), blue);
        }
        for (_, x, y) in p.agents {
            frame.fill(&Path::circle(point(x, y), 5.), blue);
        }
        vec![frame.into_geometry()]
    }
}

pub struct Background(pub crate::CanvasProps);
#[derive(Default)]
pub struct BackgroundState(RefCell<Option<Raster>>);
impl canvas::Program<crate::CanvasEvent> for Background {
    type State = BackgroundState;
    fn draw(
        &self,
        state: &BackgroundState,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let p = &self.0;
        let mut frame = Frame::new(renderer, bounds.size());
        let size = [bounds.width.ceil() as u32, bounds.height.ceil() as u32];
        let camera = p.camera;
        let mut cache = state.0.borrow_mut();
        if !cache.as_ref().is_some_and(|r| {
            Arc::ptr_eq(&r.doc, &p.document)
                && r.camera == camera
                && r.page == p.active_page
                && r.size == size
                && r.dark == p.dark_canvas
        }) {
            *cache = imhotep_export::png::viewport_rgba(
                &p.document,
                &p.active_page,
                &p.layout,
                size,
                [camera.offset_x, camera.offset_y, camera.zoom],
                p.dark_canvas,
            )
            .ok()
            .map(|rgba| Raster {
                camera,
                page: p.active_page.clone(),
                doc: p.document.clone(),
                size,
                dark: p.dark_canvas,
                handle: Handle::from_rgba(size[0], size[1], rgba),
            });
        }
        if let Some(r) = cache.as_ref() {
            frame.draw_image(
                Rectangle::new(Point::ORIGIN, bounds.size()),
                iced::advanced::image::Image::new(r.handle.clone()),
            );
        }
        vec![frame.into_geometry()]
    }
}
