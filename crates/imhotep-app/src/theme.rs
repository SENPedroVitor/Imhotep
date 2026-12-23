use iced::widget::{button, container};
use iced::{Border, Color, Theme};

pub const ACCENT: Color = Color::from_rgb(0.337, 0.357, 1.0);
pub const PANEL_DARK: Color = Color::from_rgb(0.114, 0.118, 0.149);
pub const SURFACE_DARK: Color = Color::from_rgb(0.153, 0.161, 0.204);
pub const BORDER_DARK: Color = Color::from_rgb(0.22, 0.23, 0.28);

pub const PANEL_LIGHT: Color = Color::from_rgb(0.985, 0.987, 0.995);
pub const BORDER_LIGHT: Color = Color::from_rgb(0.86, 0.88, 0.92);

pub fn panel_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(if dark { PANEL_DARK } else { PANEL_LIGHT }.into()),
        border: Border {
            color: if dark { BORDER_DARK } else { BORDER_LIGHT },
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn floating_bar_style(dark: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(if dark { SURFACE_DARK } else { Color::WHITE }.into()),
        border: Border {
            color: if dark { BORDER_DARK } else { BORDER_LIGHT },
            width: 1.0,
            radius: 12.0.into(),
        },
        ..Default::default()
    }
}

pub fn tool_button_style(active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let mut base = if active {
            button::primary(theme, status)
        } else {
            button::subtle(theme, status)
        };
        if active {
            base.background = Some(ACCENT.into());
            base.text_color = Color::WHITE;
        }
        base.border.radius = 7.0.into();
        base
    }
}
