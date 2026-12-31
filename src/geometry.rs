//! Rectangles and points in physical pixels.

/// A point in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point {
    /// Horizontal position; grows to the right.
    pub x: i32,
    /// Vertical position; grows downwards.
    pub y: i32,
}

/// A rectangle in physical pixels. `left`/`top` are inside it,
/// `right`/`bottom` are just outside, as in Win32.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    /// Left edge (inclusive).
    pub left: i32,
    /// Top edge (inclusive).
    pub top: i32,
    /// Right edge (exclusive).
    pub right: i32,
    /// Bottom edge (exclusive).
    pub bottom: i32,
}

impl Rect {
    /// Width in pixels; 0 for an inverted rectangle.
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left).max(0)
    }

    /// Height in pixels; 0 for an inverted rectangle.
    pub fn height(self) -> i32 {
        self.bottom.saturating_sub(self.top).max(0)
    }

    /// Whether the pixel at (`x`, `y`) is inside.
    pub fn contains(self, x: i32, y: i32) -> bool {
        (self.left..self.right).contains(&x)
            && (self.top..self.bottom).contains(&y)
    }

    /// Whether the two rectangles share any pixels.
    pub fn intersects(self, other: Self) -> bool {
        self.left < other.right
            && other.left < self.right
            && self.top < other.bottom
            && other.top < self.bottom
    }

    /// The pixels both rectangles share, if any.
    pub fn intersection(self, other: Self) -> Option<Self> {
        self.intersects(other).then(|| Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        })
    }

    /// Whether this rectangle covers every pixel of `other`.
    pub fn covers(self, other: Self) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }

    /// The pixel of `other` that's as far across and down it as (`x`, `y`)
    /// is this one.
    pub fn counterpart(self, x: i32, y: i32, other: Self) -> Point {
        let map = |at: i32, from: (i32, i32), to: (i32, i32)| {
            let along = i64::from(at.saturating_sub(from.0));
            let moved = along
                .saturating_mul(i64::from(to.1))
                .checked_div(i64::from(from.1))
                .unwrap_or(0);
            to.0.saturating_add(i32::try_from(moved).unwrap_or(0))
        };
        Point {
            x: map(x, (self.left, self.width()), (other.left, other.width())),
            y: map(y, (self.top, self.height()), (other.top, other.height())),
        }
    }

    /// The pixel in the middle (rounded up and left).
    pub fn center(self) -> Point {
        Point {
            x: self.left.saturating_add(self.width() / 2),
            y: self.top.saturating_add(self.height() / 2),
        }
    }

    /// The same rectangle measured from `origin` instead of from the
    /// desktop's (0, 0). Used to turn a monitor's desktop position into a
    /// position inside a parent window whose top-left is at `origin`.
    pub fn relative_to(self, origin: Point) -> Self {
        Self {
            left: self.left.saturating_sub(origin.x),
            top: self.top.saturating_sub(origin.y),
            right: self.right.saturating_sub(origin.x),
            bottom: self.bottom.saturating_sub(origin.y),
        }
    }

    /// The same rectangle moved by `by`: the opposite of
    /// [`Rect::relative_to`].
    pub fn moved_by(self, by: Point) -> Self {
        Self {
            left: self.left.saturating_add(by.x),
            top: self.top.saturating_add(by.y),
            right: self.right.saturating_add(by.x),
            bottom: self.bottom.saturating_add(by.y),
        }
    }

    /// This work area with the strip that `pane`, docked against one of
    /// its sides, took from it given back. Unchanged if `pane` isn't
    /// docked there.
    pub fn with_strip_of(self, pane: Self) -> Self {
        let beside = pane.top < self.bottom && pane.bottom > self.top;
        if beside && pane.left == self.right {
            Self {
                right: pane.right,
                ..self
            }
        } else if beside && pane.right == self.left {
            Self {
                left: pane.left,
                ..self
            }
        } else {
            self
        }
    }

    /// The smallest rectangle holding both.
    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

/// Joins rectangles that sit exactly on top of each other. Windows keeps
/// the areas to repaint as rows across the whole window, so one tall
/// area comes back in slices wherever another, beside it, starts or
/// ends. `slices` are in Windows' order, top row first.
pub fn join_slices(slices: Vec<Rect>) -> Vec<Rect> {
    let mut joined: Vec<Rect> = Vec::with_capacity(slices.len());
    for slice in slices {
        let above = joined.iter_mut().find(|rect| {
            rect.bottom == slice.top
                && rect.left == slice.left
                && rect.right == slice.right
        });
        match above {
            Some(rect) => rect.bottom = slice.bottom,
            None => joined.push(slice),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::{Point, Rect, join_slices};

    #[test]
    fn joins_slices_of_neighbours() {
        let rect = |left, top, right, bottom| Rect {
            left,
            top,
            right,
            bottom,
        };
        // Two areas side by side, one starting and ending lower.
        let slices = vec![
            rect(0, 0, 10, 5),
            rect(0, 5, 10, 20),
            rect(30, 5, 40, 20),
            rect(30, 20, 40, 25),
        ];
        let whole = vec![rect(0, 0, 10, 20), rect(30, 5, 40, 25)];
        assert_eq!(join_slices(slices), whole);
        // A gap, or another width, keeps them apart.
        let apart =
            vec![rect(0, 0, 10, 5), rect(0, 6, 10, 9), rect(0, 9, 11, 12)];
        assert_eq!(join_slices(apart.clone()), apart);
    }

    #[test]
    fn moves_and_joins() {
        let by = Point { x: 10, y: -5 };
        let moved = UPPER.moved_by(by);
        assert_eq!(moved.relative_to(by), UPPER);
        assert_eq!(moved.left, 236);
        let small = Rect {
            left: 0,
            top: 0,
            right: 1,
            bottom: 1,
        };
        assert_eq!(
            small.union(UPPER),
            Rect {
                left: 0,
                top: -1440,
                right: 3666,
                bottom: 1,
            }
        );
    }

    /// The upper 3440x1440 monitor from the plan, above the main one.
    const UPPER: Rect = Rect {
        left: 226,
        top: -1440,
        right: 3666,
        bottom: 0,
    };

    #[test]
    fn measures_size() {
        assert_eq!(UPPER.width(), 3440);
        assert_eq!(UPPER.height(), 1440);
    }

    #[test]
    fn inverted_rect_has_no_size() {
        let r = Rect {
            left: 10,
            top: 10,
            right: 0,
            bottom: 0,
        };
        assert_eq!((r.width(), r.height()), (0, 0));
    }

    #[test]
    fn detects_overlap() {
        let panel = Rect {
            left: 100,
            top: 100,
            right: 200,
            bottom: 200,
        };
        let touching = Rect {
            left: 200,
            top: 100,
            right: 300,
            bottom: 200,
        };
        let overlapping = Rect {
            left: 150,
            top: 150,
            right: 160,
            bottom: 160,
        };
        assert!(!panel.intersects(touching));
        assert!(panel.intersects(overlapping));
        assert!(overlapping.intersects(panel));
    }

    #[test]
    fn moves_into_parent_space() {
        // A parent covering the whole desktop starts at the top-left of
        // the upper monitor's row: (0, -1440).
        let origin = Point { x: 0, y: -1440 };
        let inside = UPPER.relative_to(origin);
        assert_eq!(
            inside,
            Rect {
                left: 226,
                top: 0,
                right: 3666,
                bottom: 1440,
            }
        );
    }

    #[test]
    fn covers_only_whole_rectangles() {
        let full = UPPER;
        let bigger = Rect {
            left: 0,
            top: -1500,
            right: 4000,
            bottom: 10,
        };
        let short = Rect {
            bottom: -40,
            ..UPPER
        };
        assert!(full.covers(UPPER));
        assert!(bigger.covers(UPPER));
        assert!(!short.covers(UPPER));
        assert!(!UPPER.covers(bigger));
    }

    #[test]
    fn finds_the_middle() {
        assert_eq!(UPPER.center(), Point { x: 1946, y: -720 });
    }

    #[test]
    fn gives_back_a_docked_strip() {
        let rect = |left, right| Rect {
            left,
            top: 0,
            right,
            bottom: 100,
        };
        let whole = rect(0, 400);
        assert_eq!(rect(0, 300).with_strip_of(rect(300, 400)), whole);
        assert_eq!(rect(100, 400).with_strip_of(rect(0, 100)), whole);
        // Floating over it, or on a monitor below.
        assert_eq!(whole.with_strip_of(rect(250, 390)), whole);
        let below = Rect {
            top: 100,
            bottom: 200,
            ..rect(400, 500)
        };
        assert_eq!(whole.with_strip_of(below), whole);
    }
}
