use anyhow::Result;
use eframe::egui;
use std::sync::{mpsc, Arc};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

const SHOW_ID: &str = "orange-hotspot.show";
const QUIT_ID: &str = "orange-hotspot.quit";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrayCommand {
    Show,
    Quit,
}

pub struct AppTray {
    _icon: TrayIcon,
    _menu: Menu,
    command_rx: mpsc::Receiver<TrayCommand>,
}

impl AppTray {
    /// 创建系统托盘图标，并把托盘点击与菜单操作转发到界面线程。
    pub fn create(repaint: egui::Context) -> Result<Self> {
        let show = MenuItem::with_id(SHOW_ID, "显示主窗口", true, None);
        let quit = MenuItem::with_id(QUIT_ID, "退出热橙", true, None);
        let menu = Menu::with_items(&[&show, &quit])?;
        let icon = Icon::from_rgba(branded_icon_rgba(32), 32, 32)?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu.clone()))
            .with_tooltip("热橙 · 点击打开")
            .with_icon(icon)
            .with_menu_on_left_click(false)
            .build()?;

        let (command_tx, command_rx) = mpsc::channel();
        let tray_tx = command_tx.clone();
        let tray_repaint = repaint.clone();
        TrayIconEvent::set_event_handler(Some(move |event| {
            let open = matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                } | TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            );
            if open {
                let _ = tray_tx.send(TrayCommand::Show);
                tray_repaint.request_repaint();
            }
        }));

        let menu_tx = command_tx;
        let menu_repaint = repaint;
        MenuEvent::set_event_handler(Some(Arc::new(move |event| {
            let command = if event.id.0 == SHOW_ID {
                Some(TrayCommand::Show)
            } else if event.id.0 == QUIT_ID {
                Some(TrayCommand::Quit)
            } else {
                None
            };
            if let Some(command) = command {
                let _ = menu_tx.send(command);
                menu_repaint.request_repaint();
            }
        })));

        Ok(Self {
            _icon: tray,
            _menu: menu,
            command_rx,
        })
    }

    pub fn try_recv(&self) -> Option<TrayCommand> {
        self.command_rx.try_recv().ok()
    }
}

/// 图标主体相对画布放大 7%，与常见桌面应用图标保持接近的视觉占比。
const ICON_CONTENT_SCALE: f32 = 1.07;

/// 生成与顶部品牌位、系统托盘一致的圆形橙底 WiFi RGBA 图标。
pub fn branded_icon_rgba(size: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let samples = 4u32;
    for pixel_y in 0..size {
        for pixel_x in 0..size {
            let mut red = 0.0f32;
            let mut green = 0.0f32;
            let mut blue = 0.0f32;
            let mut alpha = 0.0f32;
            for sample_y in 0..samples {
                for sample_x in 0..samples {
                    let u = ((pixel_x as f32 + (sample_x as f32 + 0.5) / samples as f32)
                        / size as f32
                        - 0.5)
                        / ICON_CONTENT_SCALE
                        + 0.5;
                    let v = ((pixel_y as f32 + (sample_y as f32 + 0.5) / samples as f32)
                        / size as f32
                        - 0.5)
                        / ICON_CONTENT_SCALE
                        + 0.5;
                    if let Some((r, g, b)) = sample_orange_orbit_icon(u, v) {
                        red += r;
                        green += g;
                        blue += b;
                        alpha += 255.0;
                    }
                }
            }
            let coverage = alpha / 255.0;
            if coverage > 0.0 {
                rgba.extend([
                    (red / coverage).round() as u8,
                    (green / coverage).round() as u8,
                    (blue / coverage).round() as u8,
                    alpha.round() as u8,
                ]);
            } else {
                rgba.extend([0, 0, 0, 0]);
            }
        }
    }
    rgba
}

fn sample_orange_orbit_icon(u: f32, v: f32) -> Option<(f32, f32, f32)> {
    let badge_distance = distance(u, v, 0.5, 0.5);
    if badge_distance > 0.46 {
        return None;
    }

    let glow = mix_rgb(
        (25, 74, 88),
        (6, 25, 34),
        (u * 0.35 + v * 0.65).clamp(0.0, 1.0),
    );
    let mut color = glow;
    if badge_distance > 0.437 {
        color = mix_overlay(color, (104, 190, 201), 0.18);
    }

    let orbit_gold = (0.5, 0.574, 0.389, 0.137, -19.0f32.to_radians());
    if ellipse_ring(u, v, orbit_gold) < 0.0138 {
        color = mix_rgb((255, 217, 128), (190, 143, 69), 0.32);
    }
    let orbit_teal = (0.5, 0.574, 0.377, 0.119, 34.0f32.to_radians());
    if ellipse_ring(u, v, orbit_teal) < 0.0108 {
        color = mix_rgb((85, 198, 209), (49, 133, 153), 0.35);
    }

    for (cx, cy, radius, rgb) in [
        (0.178, 0.695, 0.029, (255, 217, 128)),
        (0.793, 0.412, 0.027, (102, 210, 219)),
        (0.810, 0.664, 0.021, (255, 179, 71)),
    ] {
        if distance(u, v, cx, cy) <= radius {
            color = mix_rgb(rgb, (255, 245, 210), 0.08);
        }
    }

    let fruit_center = (0.5, 0.590);
    let fruit_radius = 0.258;
    let fruit_distance = distance(u, v, fruit_center.0, fruit_center.1);
    if fruit_distance <= fruit_radius {
        let highlight_distance = distance(u, v, 0.405, 0.465) / (fruit_radius * 1.56);
        color = if highlight_distance < 0.36 {
            mix_rgb((255, 224, 106), (255, 180, 58), highlight_distance / 0.36)
        } else if highlight_distance < 0.74 {
            mix_rgb(
                (255, 180, 58),
                (255, 139, 36),
                (highlight_distance - 0.36) / 0.38,
            )
        } else {
            mix_rgb(
                (255, 139, 36),
                (239, 103, 30),
                ((highlight_distance - 0.74) / 0.26).clamp(0.0, 1.0),
            )
        };
        if fruit_distance > fruit_radius - 0.019 {
            color = mix_overlay(color, (255, 225, 153), 0.5);
        }
        for (px, py, radius) in [
            (0.324, 0.555, 0.010),
            (0.357, 0.709, 0.008),
            (0.426, 0.785, 0.008),
            (0.648, 0.439, 0.010),
            (0.699, 0.572, 0.008),
            (0.646, 0.754, 0.010),
            (0.523, 0.807, 0.008),
            (0.387, 0.635, 0.007),
            (0.590, 0.404, 0.007),
        ] {
            if distance(u, v, px, py) <= radius {
                color = mix_overlay(color, (255, 226, 154), 0.62);
            }
        }
    }

    let stem = [(0.5, 0.346), (0.502, 0.322), (0.506, 0.298), (0.520, 0.279)];
    if polyline_distance(u, v, &stem) < 0.012 {
        color = mix_rgb((112, 64, 25), (82, 47, 23), (v - 0.27).clamp(0.0, 0.075));
    }

    if rotated_ellipse_distance(u, v, 0.633, 0.257, 0.124, 0.047, -22.0f32.to_radians()) <= 1.0 {
        color = mix_rgb((53, 160, 106), (110, 209, 139), (v - 0.20).clamp(0.0, 0.14));
        let vein = [(0.55, 0.289), (0.644, 0.250), (0.717, 0.250)];
        if polyline_distance(u, v, &vein) < 0.008 {
            color = mix_overlay(color, (196, 241, 201), 0.82);
        }
    }

    let core_distance = distance(u, v, 0.5, 0.613);
    if core_distance < 0.055 {
        let intensity = (1.0 - core_distance / 0.055).powf(1.6);
        color = mix_overlay(color, (255, 224, 128), intensity * 0.32);
    }
    if core_distance < 0.022 {
        color = mix_rgb((255, 243, 182), (255, 224, 128), core_distance / 0.022);
    }
    if distance(u, v, 0.492, 0.607) < 0.007 {
        color = (255.0, 255.0, 255.0);
    }

    Some(color)
}

fn distance(u: f32, v: f32, cx: f32, cy: f32) -> f32 {
    ((u - cx).powi(2) + (v - cy).powi(2)).sqrt()
}

fn mix_rgb(from: (u8, u8, u8), to: (u8, u8, u8), amount: f32) -> (f32, f32, f32) {
    let amount = amount.clamp(0.0, 1.0);
    (
        from.0 as f32 + (to.0 as f32 - from.0 as f32) * amount,
        from.1 as f32 + (to.1 as f32 - from.1 as f32) * amount,
        from.2 as f32 + (to.2 as f32 - from.2 as f32) * amount,
    )
}

fn mix_overlay(from: (f32, f32, f32), to: (u8, u8, u8), amount: f32) -> (f32, f32, f32) {
    let amount = amount.clamp(0.0, 1.0);
    (
        from.0 + (to.0 as f32 - from.0) * amount,
        from.1 + (to.1 as f32 - from.1) * amount,
        from.2 + (to.2 as f32 - from.2) * amount,
    )
}

fn rotated_ellipse_distance(u: f32, v: f32, cx: f32, cy: f32, rx: f32, ry: f32, angle: f32) -> f32 {
    let (dx, dy) = (u - cx, v - cy);
    let (sin, cos) = angle.sin_cos();
    let x = dx * cos + dy * sin;
    let y = -dx * sin + dy * cos;
    ((x / rx).powi(2) + (y / ry).powi(2)).sqrt()
}

fn ellipse_ring(u: f32, v: f32, (cx, cy, rx, ry, angle): (f32, f32, f32, f32, f32)) -> f32 {
    let q = rotated_ellipse_distance(u, v, cx, cy, rx, ry, angle);
    (q - 1.0).abs() * rx.min(ry)
}

fn polyline_distance(u: f32, v: f32, points: &[(f32, f32)]) -> f32 {
    let mut best = f32::MAX;
    for pair in points.windows(2) {
        let (ax, ay) = pair[0];
        let (bx, by) = pair[1];
        let (dx, dy) = (bx - ax, by - ay);
        let length_squared = dx * dx + dy * dy;
        let t = if length_squared == 0.0 {
            0.0
        } else {
            (((u - ax) * dx + (v - ay) * dy) / length_squared).clamp(0.0, 1.0)
        };
        let px = ax + dx * t;
        let py = ay + dy * t;
        best = best.min(distance(u, v, px, py));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_tray_icon_is_circular_and_has_transparent_corners() {
        let bytes = branded_icon_rgba(32);
        assert_eq!(bytes.len(), 32 * 32 * 4);
        assert_eq!(&bytes[0..4], &[0, 0, 0, 0]);
        let center = ((15 * 32 + 15) * 4) as usize;
        assert!(bytes[center + 3] > 0);
    }

    #[test]
    fn generated_icon_fills_nearly_the_whole_canvas() {
        let size = 128usize;
        let bytes = branded_icon_rgba(size as u32);
        let mut min_x = size;
        let mut max_x = 0usize;
        for y in 0..size {
            for x in 0..size {
                if bytes[(y * size + x) * 4 + 3] > 0 {
                    min_x = min_x.min(x);
                    max_x = max_x.max(x);
                }
            }
        }
        assert!(max_x - min_x + 1 >= 124);
    }
}
