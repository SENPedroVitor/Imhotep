use iced::widget::svg;
use iced::{Color, Length};

fn svg_icon<'a>(path_body: &'static str, size: f32, color: Color) -> svg::Svg<'a> {
    let markup = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.85" stroke-linecap="round" stroke-linejoin="round">{path_body}</svg>"#
    );
    let handle = svg::Handle::from_memory(markup.into_bytes());
    svg(handle)
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_, _| svg::Style { color: Some(color) })
}

pub fn cursor<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M4.037 4.688a.495.495 0 0 1 .651-.651l16 6.5a.5.5 0 0 1-.063.947l-6.124 1.58a2 2 0 0 0-1.438 1.435l-1.579 6.126a.5.5 0 0 1-.947.063z"/>"#,
        size,
        color,
    )
}

pub fn hand<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M18 11V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2"/><path d="M14 10V4a2 2 0 0 0-2-2 2 2 0 0 0-2 2v2"/><path d="M10 10.5V6a2 2 0 0 0-2-2 2 2 0 0 0-2 2v8"/><path d="M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15"/>"#,
        size,
        color,
    )
}

pub fn frame<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="22" x2="2" y1="6" y2="6"/><line x1="22" x2="2" y1="18" y2="18"/><line x1="6" x2="6" y1="2" y2="22"/><line x1="18" x2="18" y1="2" y2="22"/>"#,
        size,
        color,
    )
}

pub fn rect<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect width="18" height="18" x="3" y="3" rx="2.5"/>"#,
        size,
        color,
    )
}

pub fn ellipse<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(r#"<circle cx="12" cy="12" r="9"/>"#, size, color)
}

pub fn line<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(r#"<line x1="5" y1="19" x2="19" y2="5"/>"#, size, color)
}

pub fn arrow<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M7 17 17 7"/><path d="M7 7h10v10"/>"#,
        size,
        color,
    )
}

pub fn polygon<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M21 16V8a2 2 0 0 0-1-1.73l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.73l7 4a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16z"/>"#,
        size,
        color,
    )
}

pub fn star<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/>"#,
        size,
        color,
    )
}

pub fn pen<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="m12 19 7-7 3 3-7 7-3-3z"/><path d="m18 13-1.5-7.5L2 2l3.5 14.5L13 18l5-5z"/><path d="m2 2 7.586 7.586"/><circle cx="11" cy="11" r="2"/>"#,
        size,
        color,
    )
}

pub fn text_tool<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<polyline points="4 7 4 4 20 4 20 7"/><line x1="9" x2="15" y1="20" y2="20"/><line x1="12" x2="12" y1="4" y2="20"/>"#,
        size,
        color,
    )
}

pub fn comment<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>"#,
        size,
        color,
    )
}

pub fn component<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M5.5 8.5 9 12l-3.5 3.5L2 12l3.5-3.5Z"/><path d="m12 2 3.5 3.5L12 9 8.5 5.5 12 2Z"/><path d="M18.5 8.5 22 12l-3.5 3.5L15 12l3.5-3.5Z"/><path d="m12 15 3.5 3.5L12 22l-3.5-3.5L12 15Z"/>"#,
        size,
        color,
    )
}

pub fn eye<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/>"#,
        size,
        color,
    )
}

pub fn eye_off<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M10.733 5.076a10.744 10.744 0 0 1 11.205 6.575 1 1 0 0 1 0 .696 10.747 10.747 0 0 1-1.444 2.49"/><path d="M14.084 14.158a3 3 0 0 1-4.242-4.242"/><path d="M17.479 17.499a10.75 10.75 0 0 1-15.417-5.151 1 1 0 0 1 0-.696 10.75 10.75 0 0 1 4.446-5.143"/><path d="m2 2 20 20"/>"#,
        size,
        color,
    )
}

pub fn lock<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect width="18" height="11" x="3" y="11" rx="2" ry="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/>"#,
        size,
        color,
    )
}

pub fn plus<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#, size, color)
}

pub fn play<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(r#"<polygon points="6 3 20 12 6 21 6 3"/>"#, size, color)
}

pub fn pause<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect x="6" y="4" width="4" height="16"/><rect x="14" y="4" width="4" height="16"/>"#,
        size,
        color,
    )
}

pub fn undo<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M3 7v6h6"/><path d="M21 17a9 9 0 0 0-9-9 9 9 0 0 0-6 2.3L3 13"/>"#,
        size,
        color,
    )
}

pub fn redo<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M21 7v6h-6"/><path d="M3 17a9 9 0 0 1 9-9 9 9 0 0 1 6 2.3l3 2.7"/>"#,
        size,
        color,
    )
}

pub fn sun<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2"/><path d="M12 20v2"/><path d="m4.93 4.93 1.41 1.41"/><path d="m17.66 17.66 1.41 1.41"/><path d="M2 12h2"/><path d="M20 12h2"/><path d="m6.34 17.66-1.41 1.41"/><path d="m19.07 4.93-1.41 1.41"/>"#,
        size,
        color,
    )
}

pub fn moon<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#,
        size,
        color,
    )
}

pub fn layout_row<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect x="3" y="5" width="7" height="14" rx="1.5"/><rect x="14" y="5" width="7" height="14" rx="1.5"/>"#,
        size,
        color,
    )
}

pub fn layout_col<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect x="5" y="3" width="14" height="7" rx="1.5"/><rect x="5" y="14" width="14" height="7" rx="1.5"/>"#,
        size,
        color,
    )
}

pub fn layout_grid<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect x="3" y="3" width="7" height="7" rx="1.2"/><rect x="14" y="3" width="7" height="7" rx="1.2"/><rect x="3" y="14" width="7" height="7" rx="1.2"/><rect x="14" y="14" width="7" height="7" rx="1.2"/>"#,
        size,
        color,
    )
}

pub fn layout_free<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<rect x="4" y="4" width="16" height="16" rx="2" stroke-dasharray="3 3"/>"#,
        size,
        color,
    )
}

pub fn terminal<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<polyline points="4 17 10 11 4 5"/><line x1="12" x2="20" y1="19" y2="19"/>"#,
        size,
        color,
    )
}

pub fn trash<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/>"#,
        size,
        color,
    )
}

pub fn page<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#,
        size,
        color,
    )
}

pub fn check<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(r#"<path d="M20 6 9 17l-5-5"/>"#, size, color)
}

pub fn align_left<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="4" y1="4" x2="4" y2="20"/><rect x="8" y="6" width="12" height="4" rx="1"/><rect x="8" y="14" width="8" height="4" rx="1"/>"#,
        size,
        color,
    )
}

pub fn align_center_x<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="12" y1="3" x2="12" y2="21"/><rect x="5" y="6" width="14" height="4" rx="1"/><rect x="7" y="14" width="10" height="4" rx="1"/>"#,
        size,
        color,
    )
}

pub fn align_right<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="20" y1="4" x2="20" y2="20"/><rect x="4" y="6" width="12" height="4" rx="1"/><rect x="8" y="14" width="8" height="4" rx="1"/>"#,
        size,
        color,
    )
}

pub fn align_top<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="4" y1="4" x2="20" y2="4"/><rect x="6" y="8" width="4" height="12" rx="1"/><rect x="14" y="8" width="4" height="8" rx="1"/>"#,
        size,
        color,
    )
}

pub fn align_center_y<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="3" y1="12" x2="21" y2="12"/><rect x="6" y="5" width="4" height="14" rx="1"/><rect x="14" y="7" width="4" height="10" rx="1"/>"#,
        size,
        color,
    )
}

pub fn align_bottom<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<line x1="4" y1="20" x2="20" y2="20"/><rect x="6" y="4" width="4" height="12" rx="1"/><rect x="14" y="8" width="4" height="8" rx="1"/>"#,
        size,
        color,
    )
}

pub fn grid_dots<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<circle cx="6" cy="6" r="1.2"/><circle cx="12" cy="6" r="1.2"/><circle cx="18" cy="6" r="1.2"/><circle cx="6" cy="12" r="1.2"/><circle cx="12" cy="12" r="1.2"/><circle cx="18" cy="12" r="1.2"/><circle cx="6" cy="18" r="1.2"/><circle cx="12" cy="18" r="1.2"/><circle cx="18" cy="18" r="1.2"/>"#,
        size,
        color,
    )
}

pub fn ruler<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M21.3 15.3a2.4 2.4 0 0 1 0 3.4l-2.6 2.6a2.4 2.4 0 0 1-3.4 0L2.7 8.7a2.41 2.41 0 0 1 0-3.4l2.6-2.6a2.41 2.41 0 0 1 3.4 0Z"/><path d="m14.5 12.5 2-2"/><path d="m11.5 9.5 2-2"/><path d="m8.5 6.5 2-2"/><path d="m17.5 15.5 2-2"/>"#,
        size,
        color,
    )
}

pub fn magnet<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="m6 15-4-4 6.75-6.77a7.79 7.79 0 0 1 11 11L13 22l-4-4 6.39-6.36a2.14 2.14 0 0 0-3-3L6 15"/><path d="m5 8 4 4"/><path d="m12 15 4 4"/>"#,
        size,
        color,
    )
}

pub fn save<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<path d="M5 3h11l5 5v11a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2Z M7 3v6h9V3 M7 21v-8h10v8"/>"#,
        size,
        color,
    )
}

pub fn globe<'a>(size: f32, color: Color) -> svg::Svg<'a> {
    svg_icon(
        r#"<circle cx="12" cy="12" r="9"/><ellipse cx="12" cy="12" rx="4" ry="9"/><path d="M3 12h18"/>"#,
        size,
        color,
    )
}
