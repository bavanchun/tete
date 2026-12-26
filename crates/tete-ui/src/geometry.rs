/// An area in text cells. It may reach outside the canvas; drawing clips it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub const fn new(x: i32, y: i32, w: i32, h: i32) -> Self {
        Self { x, y, w, h }
    }

    pub const fn right(&self) -> i32 {
        self.x + self.w
    }

    pub const fn bottom(&self) -> i32 {
        self.y + self.h
    }

    pub const fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The part inside a canvas of this size.
    pub fn clip(&self, width: i32, height: i32) -> Self {
        let (x, y) = (self.x.clamp(0, width), self.y.clamp(0, height));
        Self {
            x,
            y,
            w: (self.right().clamp(0, width) - x).max(0),
            h: (self.bottom().clamp(0, height) - y).max(0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipping_never_leaves_the_canvas() {
        assert_eq!(Rect::new(-2, -1, 5, 3).clip(10, 10), Rect::new(0, 0, 3, 2));
        assert_eq!(Rect::new(8, 9, 5, 3).clip(10, 10), Rect::new(8, 9, 2, 1));
        assert_eq!(Rect::new(20, 20, 5, 3).clip(10, 10).w, 0);
    }
}
