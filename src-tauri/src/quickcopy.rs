//! Placement for the quick copy window. Physical pixels throughout.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Right-align the window with the tray icon and open away from the screen
/// edge the icon sits on: above a bottom taskbar, below a top menu bar.
pub fn anchor(icon: Area, size: (i32, i32), monitor: Area, gap: i32) -> (i32, i32) {
    let (width, height) = size;
    let y = if icon.y + icon.height / 2 > monitor.y + monitor.height / 2 {
        icon.y - gap - height
    } else {
        icon.y + icon.height + gap
    };
    clamp((icon.x + icon.width - width, y), size, monitor, gap)
}

/// Without an icon to anchor to, sit centred in the upper third.
pub fn centred(size: (i32, i32), monitor: Area) -> (i32, i32) {
    (
        monitor.x + (monitor.width - size.0) / 2,
        monitor.y + monitor.height / 6,
    )
}

// Keep the whole window on the monitor, with a gap from the edges when it fits.
fn clamp((x, y): (i32, i32), (width, height): (i32, i32), m: Area, gap: i32) -> (i32, i32) {
    let min_x = m.x + gap;
    let max_x = (m.x + m.width - width - gap).max(min_x);
    let min_y = m.y + gap;
    let max_y = (m.y + m.height - height - gap).max(min_y);
    (x.clamp(min_x, max_x), y.clamp(min_y, max_y))
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: (i32, i32) = (420, 480);

    #[test]
    fn anchors_above_a_bottom_tray_icon() {
        let monitor = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let icon = Area {
            x: 1800,
            y: 1050,
            width: 24,
            height: 24,
        };
        assert_eq!(anchor(icon, WINDOW, monitor, 8), (1404, 562));
    }

    #[test]
    fn anchors_below_a_top_menu_bar_icon() {
        let monitor = Area {
            x: 0,
            y: 0,
            width: 1512,
            height: 982,
        };
        let icon = Area {
            x: 1300,
            y: 0,
            width: 24,
            height: 24,
        };
        assert_eq!(anchor(icon, WINDOW, monitor, 8), (904, 32));
    }

    #[test]
    fn stays_inside_a_monitor_with_a_negative_origin() {
        let monitor = Area {
            x: -1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let icon = Area {
            x: -10,
            y: 1050,
            width: 24,
            height: 24,
        };
        assert_eq!(anchor(icon, WINDOW, monitor, 8), (-428, 562));
    }

    #[test]
    fn keeps_an_icon_near_the_left_edge_on_screen() {
        let monitor = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let icon = Area {
            x: 20,
            y: 1050,
            width: 24,
            height: 24,
        };
        assert_eq!(anchor(icon, WINDOW, monitor, 8).0, 8);
    }

    #[test]
    fn pins_to_the_origin_when_the_monitor_is_smaller_than_the_window() {
        let monitor = Area {
            x: 0,
            y: 0,
            width: 400,
            height: 300,
        };
        let icon = Area {
            x: 380,
            y: 280,
            width: 20,
            height: 20,
        };
        assert_eq!(anchor(icon, WINDOW, monitor, 8), (8, 8));
    }

    #[test]
    fn centres_in_the_upper_third_without_an_icon() {
        let monitor = Area {
            x: 0,
            y: 0,
            width: 1920,
            height: 1080,
        };
        assert_eq!(centred(WINDOW, monitor), (750, 180));
    }
}
