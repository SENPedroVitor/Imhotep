use iced::widget::{button, container, rule, text_input};
use iced::{Border, Color, Shadow, Theme, Vector};
use imhotep_core::parse_hex_color;

/// Paper-inspired editorial design tokens (Light alabaster default + refined Graphite Dark).
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub bg_header: Color,
    pub bg_panel: Color,
    pub bg_subtle: Color,
    pub bg_hover: Color,
    pub bg_input: Color,
    pub bg_floating: Color,
    pub bg_selection: Color,
    pub border: Color,
    pub border_subtle: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub shadow_color: Color,
}

pub const BRAND: Color = Color::from_rgb8(199, 96, 74);
pub const EDITORIAL: iced::Font = iced::Font::with_name("Newsreader");
pub const MONO: iced::Font = iced::Font::with_name("JetBrains Mono");

impl Palette {
    pub fn light() -> Self {
        Self {
            bg_header: Color::from_rgb8(246, 245, 242),
            bg_panel: Color::from_rgb8(246, 245, 242),
            bg_subtle: Color::from_rgb8(241, 240, 235),
            bg_hover: Color::from_rgb8(237, 235, 230),
            bg_input: Color::from_rgb8(255, 255, 255),
            bg_floating: Color::from_rgb8(255, 255, 255),
            bg_selection: Color::from_rgb8(234, 232, 226),
            border: Color::from_rgb8(227, 225, 219),
            border_subtle: Color::from_rgb8(227, 225, 219),
            text_primary: Color::from_rgb8(20, 20, 19),
            text_secondary: Color::from_rgb8(73, 72, 66),
            text_muted: Color::from_rgb8(94, 92, 87),
            accent: Color::from_rgb8(29, 108, 242),
            accent_text: Color::from_rgb8(21, 82, 184),
            accent_soft: Color::from_rgb8(234, 232, 226),
            danger: Color::from_rgb8(220, 38, 38),
            shadow_color: Color::from_rgba8(15, 23, 42, 0.08),
        }
    }

    pub fn dark() -> Self {
        Self {
            bg_header: Color::from_rgb8(17, 17, 16),
            bg_panel: Color::from_rgb8(17, 17, 16),
            bg_subtle: Color::from_rgb8(27, 27, 25),
            bg_hover: Color::from_rgb8(38, 37, 34),
            bg_input: Color::from_rgb8(32, 32, 30),
            bg_floating: Color::from_rgb8(30, 29, 27),
            bg_selection: Color::from_rgb8(43, 41, 37),
            border: Color::from_rgb8(57, 56, 50),
            border_subtle: Color::from_rgb8(48, 47, 44),
            text_primary: Color::from_rgb8(246, 245, 242),
            text_secondary: Color::from_rgb8(204, 201, 192),
            text_muted: Color::from_rgb8(163, 160, 152),
            accent: Color::from_rgb8(69, 144, 255),
            accent_text: Color::from_rgb8(145, 192, 255),
            accent_soft: Color::from_rgb8(43, 41, 37),
            danger: Color::from_rgb8(239, 68, 68),
            shadow_color: Color::from_rgba8(0, 0, 0, 0.38),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

pub fn header_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_header.into()),
        border: Border {
            color: p.border,
            width: 0.0,
            radius: 0.0.into(),
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn sidebar_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_panel.into()),
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn hairline_rule_style(p: Palette) -> impl Fn(&Theme) -> rule::Style {
    move |_| rule::Style {
        color: p.border,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn subtle_rule_style(p: Palette) -> impl Fn(&Theme) -> rule::Style {
    move |_| rule::Style {
        color: p.border_subtle,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn segmented_track_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_subtle.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 7.0.into(),
        },
        ..Default::default()
    }
}

pub fn floating_rail_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_floating.into()),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn agent_drawer_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_floating.into()),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: Shadow {
            color: p.shadow_color,
            offset: Vector::new(0.0, 8.0),
            blur_radius: 28.0,
        },
        text_color: Some(p.text_primary),
        ..Default::default()
    }
}

pub fn field_box_style(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(p.bg_input.into()),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 9.0.into(),
        },
        ..Default::default()
    }
}

pub fn swatch_style(hex: &str, p: Palette) -> impl Fn(&Theme) -> container::Style {
    let col = parse_hex_color(hex)
        .map(|(r, g, b, a)| Color::from_rgba8(r, g, b, (a as f32) / 255.0))
        .unwrap_or(Color::TRANSPARENT);
    move |_| container::Style {
        background: Some(col.into()),
        border: Border {
            color: p.border,
            width: 1.0,
            radius: 4.0.into(),
        },
        ..Default::default()
    }
}

pub fn segmented_item_style(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if active {
                Some(p.bg_panel.into())
            } else if hovered {
                Some(p.bg_hover.into())
            } else {
                None
            },
            text_color: if active {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                color: if active { p.border } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 5.5.into(),
            },
            shadow: if active {
                Shadow {
                    color: Color::from_rgba8(0, 0, 0, 0.04),
                    offset: Vector::new(0.0, 1.0),
                    blur_radius: 2.0,
                }
            } else {
                Shadow::default()
            },
            ..Default::default()
        }
    }
}

pub fn icon_button_style(
    p: Palette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if active {
                Some(p.accent_soft.into())
            } else if hovered {
                Some(p.bg_subtle.into())
            } else {
                None
            },
            text_color: if active {
                p.accent_text
            } else {
                p.text_secondary
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.5.into(),
            },
            ..Default::default()
        }
    }
}

pub fn layer_row_style(
    p: Palette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if selected {
                Some(p.bg_selection.into())
            } else if hovered {
                Some(p.bg_subtle.into())
            } else {
                None
            },
            text_color: if selected {
                p.accent_text
            } else {
                p.text_primary
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 5.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn tab_style(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if active {
                Some(p.bg_panel.into())
            } else if hovered {
                Some(p.bg_hover.into())
            } else {
                None
            },
            text_color: if active {
                p.text_primary
            } else {
                p.text_secondary
            },
            border: Border {
                color: if active { p.border } else { Color::TRANSPARENT },
                width: if active { 1.0 } else { 0.0 },
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn pill_button_style(
    p: Palette,
    primary: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        if primary {
            button::Style {
                background: Some(Color::from_rgb8(20, 20, 19).into()),
                text_color: Color::WHITE,
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 100.into(),
                },
                ..Default::default()
            }
        } else {
            button::Style {
                background: Some(if hovered { p.bg_hover } else { p.bg_floating }.into()),
                text_color: p.text_primary,
                border: Border {
                    color: p.border,
                    width: 1.0,
                    radius: 100.into(),
                },
                ..Default::default()
            }
        }
    }
}

pub fn danger_ghost_style(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: if hovered {
                Some(Color::from_rgba8(220, 38, 38, 0.10).into())
            } else {
                None
            },
            text_color: p.danger,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn flat_input_style(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let focused = matches!(status, text_input::Status::Focused { .. });
        text_input::Style {
            background: p.bg_input.into(),
            border: Border {
                color: if focused {
                    p.accent
                } else {
                    Color::TRANSPARENT
                },
                width: if focused { 1.0 } else { 0.0 },
                radius: 8.0.into(),
            },
            icon: p.text_muted,
            placeholder: p.text_muted,
            value: p.text_primary,
            selection: p.accent_soft,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn luminance(c: Color) -> f32 {
        let [r, g, b, _] = c.into_linear();
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    #[test]
    fn muted_labels_meet_aa() {
        for p in [Palette::light(), Palette::dark()] {
            for fg in [luminance(p.text_muted), luminance(p.accent_text)] {
                for bg in [
                    p.bg_panel,
                    p.bg_input,
                    p.bg_header,
                    p.bg_floating,
                    p.bg_hover,
                    p.bg_subtle,
                    p.bg_selection,
                ] {
                    let mix = |a: f32, b: f32| a * bg.a + b * (1. - bg.a);
                    let l = luminance(Color::from_rgb(
                        mix(bg.r, p.bg_panel.r),
                        mix(bg.g, p.bg_panel.g),
                        mix(bg.b, p.bg_panel.b),
                    ));
                    let contrast = (l.max(fg) + 0.05) / (l.min(fg) + 0.05);
                    assert!(contrast >= 4.5, "{contrast} on {bg:?}");
                }
            }
        }
    }
}
