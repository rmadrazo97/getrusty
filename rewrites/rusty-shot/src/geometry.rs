//! Pure geometry: drags, rects, clamping, screen/image conversion, HiDPI scaling, crop
//! intersection and arrow heads. No UI or OS calls.

/// Drags shorter than this many pixels (on either axis) are ignored.
pub const MIN_DRAG: f32 = 3.0;

/// A point in image pixels or screen points, depending on context.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn distance(self, other: Pt) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }
}

/// A normalised rectangle (`min` is top-left, `max` is bottom-right).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF {
    pub min: Pt,
    pub max: Pt,
}

impl RectF {
    /// Normalises a drag from `a` to `b`, in any direction, into a rect.
    pub fn from_drag(a: Pt, b: Pt) -> Self {
        Self {
            min: Pt::new(a.x.min(b.x), a.y.min(b.y)),
            max: Pt::new(a.x.max(b.x), a.y.max(b.y)),
        }
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn contains(&self, p: Pt) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }

    /// Clamps the rect to an image of `w` x `h` pixels.
    pub fn clamp_to(&self, w: u32, h: u32) -> Self {
        let (w, h) = (w as f32, h as f32);
        Self {
            min: Pt::new(self.min.x.clamp(0.0, w), self.min.y.clamp(0.0, h)),
            max: Pt::new(self.max.x.clamp(0.0, w), self.max.y.clamp(0.0, h)),
        }
    }

    /// True when the rect is at least [`MIN_DRAG`] on both axes.
    pub fn is_big_enough(&self) -> bool {
        self.width() >= MIN_DRAG && self.height() >= MIN_DRAG
    }
}

/// A rectangle of whole pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl PixelRect {
    pub const fn new(x: u32, y: u32, w: u32, h: u32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> u32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> u32 {
        self.y + self.h
    }

    /// The overlap of two pixel rects, if any.
    pub fn intersect(&self, other: &PixelRect) -> Option<PixelRect> {
        let x0 = self.x.max(other.x);
        let y0 = self.y.max(other.y);
        let x1 = self.right().min(other.right());
        let y1 = self.bottom().min(other.bottom());
        (x1 > x0 && y1 > y0).then(|| PixelRect::new(x0, y0, x1 - x0, y1 - y0))
    }

    pub fn to_rectf(self) -> RectF {
        RectF {
            min: Pt::new(self.x as f32, self.y as f32),
            max: Pt::new(self.right() as f32, self.bottom() as f32),
        }
    }
}

/// Turns a drag in image pixels into a pixel rect inside a `w` x `h` image. Returns `None` for
/// drags under [`MIN_DRAG`] once clamped.
pub fn drag_to_pixel_rect(a: Pt, b: Pt, w: u32, h: u32) -> Option<PixelRect> {
    let r = RectF::from_drag(a, b).clamp_to(w, h);
    if !r.is_big_enough() {
        return None;
    }
    let x0 = r.min.x.floor() as u32;
    let y0 = r.min.y.floor() as u32;
    let x1 = (r.max.x.ceil() as u32).min(w);
    let y1 = (r.max.y.ceil() as u32).min(h);
    Some(PixelRect::new(x0, y0, x1 - x0, y1 - y0))
}

/// True when the pointer moved far enough from `a` to `b` to count as a drag.
pub fn is_drag(a: Pt, b: Pt) -> bool {
    (a.x - b.x).abs() >= MIN_DRAG || (a.y - b.y).abs() >= MIN_DRAG
}

/// How an image is shown on screen: `origin` is where pixel (0, 0) lands, in screen points;
/// `scale` is screen points per image pixel.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub origin: Pt,
    pub scale: f32,
}

impl View {
    /// Zoom-to-fit: the largest scale at which a `img_w` x `img_h` image fits in `avail` (screen
    /// points), never above `max_scale`, centred in `avail`.
    pub fn fit(avail: RectF, img_w: u32, img_h: u32, max_scale: f32) -> Self {
        let (iw, ih) = (img_w.max(1) as f32, img_h.max(1) as f32);
        let scale = (avail.width() / iw)
            .min(avail.height() / ih)
            .min(max_scale)
            .max(f32::EPSILON);
        let origin = Pt::new(
            avail.min.x + (avail.width() - iw * scale) / 2.0,
            avail.min.y + (avail.height() - ih * scale) / 2.0,
        );
        Self { origin, scale }
    }

    /// Plus a pan offset, in screen points.
    pub fn panned(self, dx: f32, dy: f32) -> Self {
        Self {
            origin: Pt::new(self.origin.x + dx, self.origin.y + dy),
            scale: self.scale,
        }
    }

    pub fn screen_to_image(&self, p: Pt) -> Pt {
        Pt::new(
            (p.x - self.origin.x) / self.scale,
            (p.y - self.origin.y) / self.scale,
        )
    }

    pub fn image_to_screen(&self, p: Pt) -> Pt {
        Pt::new(
            self.origin.x + p.x * self.scale,
            self.origin.y + p.y * self.scale,
        )
    }
}

/// Converts a rect selected in logical points (as the UI reports it on a HiDPI monitor) into
/// physical pixels of a captured image, clamped to that image.
pub fn logical_to_physical(
    r: RectF,
    scale_factor: f32,
    img_w: u32,
    img_h: u32,
) -> Option<PixelRect> {
    let s = scale_factor.max(f32::EPSILON);
    let a = Pt::new(r.min.x * s, r.min.y * s);
    let b = Pt::new(r.max.x * s, r.max.y * s);
    drag_to_pixel_rect(a, b, img_w, img_h)
}

/// Converts a physical-pixel position or size to logical points.
pub fn physical_to_logical(v: f32, scale_factor: f32) -> f32 {
    v / scale_factor.max(f32::EPSILON)
}

/// A monitor as the OS reports it: position and size in desktop units, plus its own scale
/// factor (physical pixels per point). Desktop units are physical pixels on Windows and X11,
/// and points on macOS.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MonitorRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
}

/// Where a window must go to cover `monitor` exactly, in the points egui uses for that window.
///
/// egui turns window positions and sizes into physical pixels by multiplying them by the
/// window's own current scale (`window_scale`), not the target monitor's. So on desktops
/// measured in physical pixels the monitor rect is divided by `window_scale` only; dividing by
/// the monitor's scale as well would apply a scale twice and miss on mixed-DPI setups. When
/// the desktop is measured in points (`desktop_in_points`, macOS), the rect is used as is.
pub fn monitor_in_window_points(
    monitor: &MonitorRect,
    desktop_in_points: bool,
    window_scale: f32,
) -> RectF {
    let s = if desktop_in_points {
        1.0
    } else {
        window_scale.max(f32::EPSILON)
    };
    RectF {
        min: Pt::new(monitor.x / s, monitor.y / s),
        max: Pt::new((monitor.x + monitor.w) / s, (monitor.y + monitor.h) / s),
    }
}

/// True when a window at `actual` (in window points) is more than one point off `target`, so
/// it must be placed again (for example after it moved to a monitor with another scale).
pub fn is_misplaced(actual: RectF, target: RectF) -> bool {
    let off = |a: f32, b: f32| (a - b).abs() > 1.0;
    off(actual.min.x, target.min.x)
        || off(actual.min.y, target.min.y)
        || off(actual.max.x, target.max.x)
        || off(actual.max.y, target.max.y)
}

/// The two back corners of an arrow head for an arrow from `from` to `to` with stroke `width`.
/// Returns `[left, tip, right]`.
pub fn arrow_head(from: Pt, to: Pt, width: f32) -> [Pt; 3] {
    let len = from.distance(to).max(f32::EPSILON);
    let (ux, uy) = ((to.x - from.x) / len, (to.y - from.y) / len);
    let head_len = (width * 4.0 + 8.0).min(len * 0.6).max(width);
    let half = head_len * 0.5;
    let base = Pt::new(to.x - ux * head_len, to.y - uy * head_len);
    [
        Pt::new(base.x - uy * half, base.y + ux * half),
        to,
        Pt::new(base.x + uy * half, base.y - ux * half),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    #[test]
    fn drag_normalises_in_all_four_directions() {
        let expected = RectF {
            min: Pt::new(10.0, 20.0),
            max: Pt::new(50.0, 80.0),
        };
        let corners = [
            (Pt::new(10.0, 20.0), Pt::new(50.0, 80.0)),
            (Pt::new(50.0, 80.0), Pt::new(10.0, 20.0)),
            (Pt::new(50.0, 20.0), Pt::new(10.0, 80.0)),
            (Pt::new(10.0, 80.0), Pt::new(50.0, 20.0)),
        ];
        for (a, b) in corners {
            assert_eq!(RectF::from_drag(a, b), expected);
            assert_eq!(
                drag_to_pixel_rect(a, b, 100, 100),
                Some(PixelRect::new(10, 20, 40, 60))
            );
        }
    }

    #[test]
    fn clamps_to_image_bounds() {
        let r = RectF::from_drag(Pt::new(-20.0, -5.0), Pt::new(300.0, 50.0)).clamp_to(200, 100);
        assert_eq!(r.min, Pt::new(0.0, 0.0));
        assert_eq!(r.max, Pt::new(200.0, 50.0));
        assert_eq!(
            drag_to_pixel_rect(Pt::new(-20.0, -5.0), Pt::new(300.0, 500.0), 200, 100),
            Some(PixelRect::new(0, 0, 200, 100))
        );
    }

    #[test]
    fn tiny_drags_are_ignored() {
        assert_eq!(
            drag_to_pixel_rect(Pt::new(5.0, 5.0), Pt::new(7.0, 50.0), 100, 100),
            None
        );
        assert_eq!(
            drag_to_pixel_rect(Pt::new(5.0, 5.0), Pt::new(50.0, 6.0), 100, 100),
            None
        );
        // Entirely outside the image: clamps to nothing.
        assert_eq!(
            drag_to_pixel_rect(Pt::new(200.0, 5.0), Pt::new(300.0, 50.0), 100, 100),
            None
        );
        assert!(!is_drag(Pt::new(1.0, 1.0), Pt::new(2.0, 3.0)));
        assert!(is_drag(Pt::new(1.0, 1.0), Pt::new(1.0, 4.0)));
    }

    #[test]
    fn hidpi_selection_maps_points_to_pixels() {
        let sel = RectF::from_drag(Pt::new(10.0, 10.0), Pt::new(110.0, 60.0));
        assert_eq!(
            logical_to_physical(sel, 2.0, 400, 400),
            Some(PixelRect::new(20, 20, 200, 100))
        );
        assert_eq!(
            logical_to_physical(sel, 1.5, 400, 400),
            Some(PixelRect::new(15, 15, 150, 75))
        );
        // Clamped to the captured image.
        assert_eq!(
            logical_to_physical(sel, 2.0, 100, 100),
            Some(PixelRect::new(20, 20, 80, 80))
        );
        assert!(close(physical_to_logical(3024.0, 2.0), 1512.0));
    }

    /// A 200% primary display (3840x2160 physical) with a 100% secondary (1920x1080) to its
    /// right, as Windows and X11 report them (physical pixels).
    const PRIMARY: MonitorRect = MonitorRect {
        x: 0.0,
        y: 0.0,
        w: 3840.0,
        h: 2160.0,
        scale: 2.0,
    };
    const SECONDARY: MonitorRect = MonitorRect {
        x: 3840.0,
        y: 0.0,
        w: 1920.0,
        h: 1080.0,
        scale: 1.0,
    };

    /// What egui does with a window rect: points times the window's own scale.
    fn to_physical(r: RectF, window_scale: f32) -> (f32, f32, f32, f32) {
        (
            r.min.x * window_scale,
            r.min.y * window_scale,
            r.width() * window_scale,
            r.height() * window_scale,
        )
    }

    #[test]
    fn overlay_lands_on_the_right_monitor_with_mixed_dpi() {
        // The window still sits on the 200% primary when the overlay moves to the secondary.
        let r = monitor_in_window_points(&SECONDARY, false, PRIMARY.scale);
        assert_eq!(to_physical(r, 2.0), (3840.0, 0.0, 1920.0, 1080.0));
        // Once on the secondary, its scale is 1: same physical rect.
        let r = monitor_in_window_points(&SECONDARY, false, SECONDARY.scale);
        assert_eq!(to_physical(r, 1.0), (3840.0, 0.0, 1920.0, 1080.0));
        // From the secondary back to the 200% primary.
        let r = monitor_in_window_points(&PRIMARY, false, SECONDARY.scale);
        assert_eq!(to_physical(r, 1.0), (0.0, 0.0, 3840.0, 2160.0));
        let r = monitor_in_window_points(&PRIMARY, false, PRIMARY.scale);
        assert_eq!(to_physical(r, 2.0), (0.0, 0.0, 3840.0, 2160.0));
        // Converting with the monitor's scale first, then egui's (the old bug), gives x = 7680.
        let twice = physical_to_logical(SECONDARY.x, SECONDARY.scale) * PRIMARY.scale;
        assert_eq!(twice, 7680.0);
    }

    #[test]
    fn macos_monitors_are_already_in_points() {
        let m = MonitorRect {
            x: 1512.0,
            y: 0.0,
            w: 1920.0,
            h: 1080.0,
            scale: 1.0,
        };
        let r = monitor_in_window_points(&m, true, 2.0);
        assert_eq!(r.min, Pt::new(1512.0, 0.0));
        assert_eq!((r.width(), r.height()), (1920.0, 1080.0));
    }

    #[test]
    fn misplaced_windows_are_detected() {
        let target = monitor_in_window_points(&SECONDARY, false, 1.0);
        assert!(!is_misplaced(target, target));
        let nearly = RectF::from_drag(Pt::new(3840.5, 0.0), Pt::new(5760.0, 1080.5));
        assert!(!is_misplaced(nearly, target));
        // Moved right, but resized by the scale change: placed again.
        let shrunk = RectF::from_drag(Pt::new(3840.0, 0.0), Pt::new(4800.0, 540.0));
        assert!(is_misplaced(shrunk, target));
        let shifted = RectF::from_drag(Pt::new(7680.0, 0.0), Pt::new(9600.0, 1080.0));
        assert!(is_misplaced(shifted, target));
    }

    #[test]
    fn screen_image_round_trip() {
        let avail = RectF::from_drag(Pt::new(0.0, 40.0), Pt::new(800.0, 640.0));
        let view = View::fit(avail, 1600, 900, 1.0);
        assert!(close(view.scale, 0.5));
        // Centred vertically: 900 px * 0.5 = 450 points in 600.
        assert!(close(view.origin.x, 0.0));
        assert!(close(view.origin.y, 40.0 + 75.0));
        let view = view.panned(12.0, -7.0);
        for p in [
            Pt::new(0.0, 0.0),
            Pt::new(123.5, 456.25),
            Pt::new(1600.0, 900.0),
        ] {
            let back = view.screen_to_image(view.image_to_screen(p));
            assert!(
                close(back.x, p.x) && close(back.y, p.y),
                "{p:?} -> {back:?}"
            );
        }
    }

    #[test]
    fn fit_never_upscales_past_max() {
        let avail = RectF::from_drag(Pt::new(0.0, 0.0), Pt::new(1000.0, 1000.0));
        let view = View::fit(avail, 100, 50, 0.5);
        assert!(close(view.scale, 0.5));
        assert!(close(view.origin.x, 475.0));
    }

    #[test]
    fn crop_intersection() {
        let a = PixelRect::new(10, 10, 100, 100);
        assert_eq!(
            a.intersect(&PixelRect::new(50, 60, 100, 100)),
            Some(PixelRect::new(50, 60, 60, 50))
        );
        assert_eq!(a.intersect(&PixelRect::new(110, 0, 10, 10)), None);
        assert_eq!(a.intersect(&PixelRect::new(0, 0, 500, 500)), Some(a));
    }

    #[test]
    fn arrow_head_points_back_from_the_tip() {
        let [l, tip, r] = arrow_head(Pt::new(0.0, 0.0), Pt::new(100.0, 0.0), 4.0);
        assert_eq!(tip, Pt::new(100.0, 0.0));
        assert!(l.x < 100.0 && r.x < 100.0);
        assert!(close(l.x, r.x));
        assert!(close(l.y, -r.y));
        assert!(l.y.abs() > 1.0);
    }
}
