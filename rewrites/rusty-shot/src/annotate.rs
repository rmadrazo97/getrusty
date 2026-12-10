//! The annotation document model and its undo/redo history. Coordinates are image pixels of
//! the captured (uncropped) image. No UI or OS calls.

use crate::geometry::{PixelRect, Pt, RectF};

/// Straight (not premultiplied) RGBA.
pub type Rgba = [u8; 4];

/// The default annotation colour (red).
pub const DEFAULT_COLOR: Rgba = [230, 40, 40, 255];
/// The default stroke width, in image pixels.
pub const DEFAULT_WIDTH: f32 = 4.0;
/// Stroke width range offered by the editor.
pub const MIN_WIDTH: f32 = 1.0;
pub const MAX_WIDTH: f32 = 20.0;
/// Highlighter opacity (about 40%).
pub const HIGHLIGHTER_ALPHA: u8 = 102;
/// Highlighter strokes are this many times the stroke width.
pub const HIGHLIGHTER_WIDTH_FACTOR: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Arrow,
    Rect,
    Text,
    Highlighter,
    Pixelate,
    Crop,
}

impl Tool {
    pub const ALL: [Tool; 6] = [
        Tool::Arrow,
        Tool::Rect,
        Tool::Text,
        Tool::Highlighter,
        Tool::Pixelate,
        Tool::Crop,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Tool::Arrow => "Arrow",
            Tool::Rect => "Rectangle",
            Tool::Text => "Text",
            Tool::Highlighter => "Highlighter",
            Tool::Pixelate => "Pixelate",
            Tool::Crop => "Crop",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ShapeKind {
    Arrow { from: Pt, to: Pt },
    Rect { rect: RectF },
    Text { pos: Pt, text: String },
    Highlighter { points: Vec<Pt> },
    Pixelate { rect: PixelRect },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    pub kind: ShapeKind,
    pub color: Rgba,
    pub width: f32,
}

impl Shape {
    pub fn new(kind: ShapeKind, color: Rgba, width: f32) -> Self {
        Self {
            kind,
            color,
            width: width.clamp(MIN_WIDTH, MAX_WIDTH),
        }
    }
}

/// Font size, in image pixels, of text drawn with stroke `width`.
pub fn text_size(width: f32) -> f32 {
    12.0 + width * 3.0
}

#[derive(Debug, Clone, PartialEq)]
pub struct Document {
    pub width: u32,
    pub height: u32,
    pub shapes: Vec<Shape>,
    pub crop: Option<PixelRect>,
    /// Image pixels per logical point of the display it was captured on (2.0 at 200%).
    pub scale: f32,
}

impl Document {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            shapes: Vec::new(),
            crop: None,
            scale: 1.0,
        }
    }

    /// The same document for an image captured at display `scale` (1.0 when not finite or
    /// not positive).
    pub fn with_scale(mut self, scale: f32) -> Self {
        self.scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };
        self
    }

    /// The area the export covers: the crop clipped to the image, or the whole image.
    pub fn output_rect(&self) -> PixelRect {
        let full = PixelRect::new(0, 0, self.width, self.height);
        self.crop.and_then(|c| c.intersect(&full)).unwrap_or(full)
    }
}

/// One undoable change.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    AddShape(Shape),
    EditText {
        index: usize,
        old: String,
        new: String,
    },
    SetCrop {
        old: Option<PixelRect>,
        new: Option<PixelRect>,
    },
}

/// The document plus undo and redo stacks.
#[derive(Debug, Clone)]
pub struct History {
    doc: Document,
    undo: Vec<Action>,
    redo: Vec<Action>,
    revision: u64,
}

impl History {
    pub fn new(doc: Document) -> Self {
        Self {
            doc,
            undo: Vec::new(),
            redo: Vec::new(),
            revision: 0,
        }
    }

    pub fn doc(&self) -> &Document {
        &self.doc
    }

    /// Increases on every change, so the UI knows when to re-render.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Applies a new action. Clears the redo stack.
    pub fn apply(&mut self, action: Action) {
        Self::run(&mut self.doc, &action, false);
        self.undo.push(action);
        self.redo.clear();
        self.revision += 1;
    }

    pub fn add_shape(&mut self, shape: Shape) {
        self.apply(Action::AddShape(shape));
    }

    /// Sets or clears the crop. A new crop replaces the old one.
    pub fn set_crop(&mut self, crop: Option<PixelRect>) {
        let old = self.doc.crop;
        if old != crop {
            self.apply(Action::SetCrop { old, new: crop });
        }
    }

    /// Replaces the text of the text shape at `index`. Returns false when there is none.
    pub fn edit_text(&mut self, index: usize, new: String) -> bool {
        let old = match self.doc.shapes.get(index).map(|s| &s.kind) {
            Some(ShapeKind::Text { text, .. }) => text.clone(),
            _ => return false,
        };
        if old != new {
            self.apply(Action::EditText { index, old, new });
        }
        true
    }

    pub fn undo(&mut self) -> bool {
        let Some(action) = self.undo.pop() else {
            return false;
        };
        Self::run(&mut self.doc, &action, true);
        self.redo.push(action);
        self.revision += 1;
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(action) = self.redo.pop() else {
            return false;
        };
        Self::run(&mut self.doc, &action, false);
        self.undo.push(action);
        self.revision += 1;
        true
    }

    fn run(doc: &mut Document, action: &Action, reverse: bool) {
        match action {
            Action::AddShape(shape) => {
                if reverse {
                    doc.shapes.pop();
                } else {
                    doc.shapes.push(shape.clone());
                }
            }
            Action::EditText { index, old, new } => {
                if let Some(Shape {
                    kind: ShapeKind::Text { text, .. },
                    ..
                }) = doc.shapes.get_mut(*index)
                {
                    *text = if reverse { old.clone() } else { new.clone() };
                }
            }
            Action::SetCrop { old, new } => doc.crop = if reverse { *old } else { *new },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_shape(x: f32) -> Shape {
        Shape::new(
            ShapeKind::Rect {
                rect: RectF::from_drag(Pt::new(x, x), Pt::new(x + 10.0, x + 10.0)),
            },
            DEFAULT_COLOR,
            DEFAULT_WIDTH,
        )
    }

    #[test]
    fn tools_have_labels_and_the_pixelate_tool_says_so() {
        let labels: Vec<&str> = Tool::ALL.iter().map(|t| t.label()).collect();
        assert_eq!(
            labels,
            [
                "Arrow",
                "Rectangle",
                "Text",
                "Highlighter",
                "Pixelate",
                "Crop"
            ]
        );
    }

    #[test]
    fn add_undo_redo() {
        let mut h = History::new(Document::new(100, 100));
        assert!(!h.can_undo() && !h.can_redo());
        h.add_shape(rect_shape(1.0));
        h.add_shape(rect_shape(2.0));
        assert_eq!(h.doc().shapes.len(), 2);
        assert!(h.undo());
        assert_eq!(h.doc().shapes, vec![rect_shape(1.0)]);
        assert!(h.can_redo());
        assert!(h.redo());
        assert_eq!(h.doc().shapes, vec![rect_shape(1.0), rect_shape(2.0)]);
        assert!(!h.redo());
        assert!(h.undo() && h.undo());
        assert!(h.doc().shapes.is_empty());
        assert!(!h.undo());
    }

    #[test]
    fn new_action_clears_redo() {
        let mut h = History::new(Document::new(100, 100));
        h.add_shape(rect_shape(1.0));
        h.undo();
        assert!(h.can_redo());
        h.add_shape(rect_shape(3.0));
        assert!(!h.can_redo());
        assert_eq!(h.doc().shapes, vec![rect_shape(3.0)]);
    }

    #[test]
    fn crop_set_replace_and_undo() {
        let mut h = History::new(Document::new(200, 100));
        assert_eq!(h.doc().output_rect(), PixelRect::new(0, 0, 200, 100));
        let first = PixelRect::new(10, 10, 50, 50);
        let second = PixelRect::new(20, 30, 100, 40);
        h.set_crop(Some(first));
        h.set_crop(Some(second));
        assert_eq!(h.doc().crop, Some(second));
        assert!(h.undo());
        assert_eq!(h.doc().crop, Some(first));
        assert!(h.undo());
        assert_eq!(h.doc().crop, None);
        assert!(h.redo());
        assert_eq!(h.doc().crop, Some(first));
        h.set_crop(None);
        assert_eq!(h.doc().crop, None);
        h.undo();
        assert_eq!(h.doc().crop, Some(first));
    }

    #[test]
    fn document_keeps_a_valid_display_scale() {
        assert_eq!(Document::new(4, 4).scale, 1.0);
        assert_eq!(Document::new(4, 4).with_scale(2.0).scale, 2.0);
        assert_eq!(Document::new(4, 4).with_scale(0.0).scale, 1.0);
        assert_eq!(Document::new(4, 4).with_scale(f32::NAN).scale, 1.0);
    }

    #[test]
    fn crop_is_clipped_to_the_image() {
        let mut doc = Document::new(100, 100);
        doc.crop = Some(PixelRect::new(50, 50, 100, 100));
        assert_eq!(doc.output_rect(), PixelRect::new(50, 50, 50, 50));
    }

    #[test]
    fn edit_text_is_undoable() {
        let mut h = History::new(Document::new(100, 100));
        h.add_shape(Shape::new(
            ShapeKind::Text {
                pos: Pt::new(5.0, 5.0),
                text: "Hello".into(),
            },
            DEFAULT_COLOR,
            DEFAULT_WIDTH,
        ));
        assert!(h.edit_text(0, "Hello there".into()));
        let text = |h: &History| match &h.doc().shapes[0].kind {
            ShapeKind::Text { text, .. } => text.clone(),
            _ => unreachable!(),
        };
        assert_eq!(text(&h), "Hello there");
        h.undo();
        assert_eq!(text(&h), "Hello");
        h.redo();
        assert_eq!(text(&h), "Hello there");
        assert!(!h.edit_text(5, "x".into()));
    }

    #[test]
    fn width_is_clamped_and_revision_moves() {
        let s = Shape::new(
            ShapeKind::Arrow {
                from: Pt::new(0.0, 0.0),
                to: Pt::new(1.0, 1.0),
            },
            DEFAULT_COLOR,
            99.0,
        );
        assert_eq!(s.width, MAX_WIDTH);
        let mut h = History::new(Document::new(10, 10));
        let r0 = h.revision();
        h.add_shape(s);
        h.undo();
        assert_eq!(h.revision(), r0 + 2);
    }
}
