//! Click point taken from a brain command line, and where it sits in the window.

use freefall_client_core::lines;

/// Frame-pixel point of a pointer command, if the line has one.
pub fn point(line: &str) -> Option<(i64, i64)> {
    lines::parse(line).ok().and_then(|parsed| parsed.point())
}

/// Map a frame pixel into the widget, keeping the frame's aspect ratio.
/// Returns `None` when either size is zero or the point is outside the frame.
pub fn widget_point(frame_w: u32, frame_h: u32, widget_w: i32, widget_h: i32, x: i64, y: i64) -> Option<(f64, f64)> {
    if frame_w == 0 || frame_h == 0 || widget_w <= 0 || widget_h <= 0 {
        return None;
    }
    if x < 0 || y < 0 || x > i64::from(frame_w) || y > i64::from(frame_h) {
        return None;
    }
    let frame_w = f64::from(frame_w);
    let frame_h = f64::from(frame_h);
    let widget_w = f64::from(widget_w);
    let widget_h = f64::from(widget_h);
    let scale = (widget_w / frame_w).min(widget_h / frame_h);
    let drawn_w = frame_w * scale;
    let drawn_h = frame_h * scale;
    let origin_x = (widget_w - drawn_w) / 2.0;
    let origin_y = (widget_h - drawn_h) / 2.0;
    Some((origin_x + x as f64 * scale, origin_y + y as f64 * scale))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_line_has_a_point_and_an_element_click_does_not() {
        assert_eq!(point("click 640 360"), Some((640, 360)));
        assert_eq!(point("click #3"), None);
    }

    #[test]
    fn marker_scales_to_the_center_of_a_letterboxed_widget() {
        let at = widget_point(100, 50, 200, 200, 50, 25).unwrap();
        assert!((at.0 - 100.0).abs() < 0.01, "{at:?}");
        assert!((at.1 - 100.0).abs() < 0.01, "{at:?}");
    }

    #[test]
    fn marker_outside_the_frame_is_dropped() {
        assert!(widget_point(100, 100, 100, 100, 101, 0).is_none());
        assert!(widget_point(0, 100, 100, 100, 0, 0).is_none());
    }
}
