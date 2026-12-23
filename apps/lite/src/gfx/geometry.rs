/// Position and size in device independent pixels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn contains(&self, (x, y): (f32, f32)) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn intersect(&self, other: &Self) -> Self {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        Self {
            x,
            y,
            w: (self.right().min(other.right()) - x).max(0.0),
            h: (self.bottom().min(other.bottom()) - y).max(0.0),
        }
    }

    pub fn inset(&self, x: f32, y: f32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            w: (self.w - 2.0 * x).max(0.0),
            h: (self.h - 2.0 * y).max(0.0),
        }
    }

    pub fn offset(&self, x: f32, y: f32) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..*self
        }
    }

    /// A box of the given size in the middle.
    pub fn center(&self, w: f32, h: f32) -> Self {
        Self {
            x: self.x + (self.w - w) / 2.0,
            y: self.y + (self.h - h) / 2.0,
            w,
            h,
        }
    }

    /// Cuts a strip off the left and returns it.
    pub fn take_left(&mut self, w: f32) -> Self {
        let strip = Self { w, ..*self };
        self.x += w;
        self.w = (self.w - w).max(0.0);
        strip
    }

    /// Cuts a strip off the right and returns it.
    pub fn take_right(&mut self, w: f32) -> Self {
        self.w = (self.w - w).max(0.0);
        Self {
            x: self.right(),
            w,
            ..*self
        }
    }

    /// Cuts a strip off the top and returns it.
    pub fn take_top(&mut self, h: f32) -> Self {
        let strip = Self { h, ..*self };
        self.y += h;
        self.h = (self.h - h).max(0.0);
        strip
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_add_up_to_the_whole() {
        let mut rest = Rect::new(10.0, 20.0, 100.0, 50.0);
        assert_eq!(rest.take_left(30.0), Rect::new(10.0, 20.0, 30.0, 50.0));
        assert_eq!(rest.take_right(20.0), Rect::new(90.0, 20.0, 20.0, 50.0));
        assert_eq!(rest.take_top(10.0), Rect::new(40.0, 20.0, 50.0, 10.0));
        assert_eq!(rest, Rect::new(40.0, 30.0, 50.0, 40.0));
    }

    #[test]
    fn separate_boxes_do_not_intersect() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(a.intersect(&Rect::new(20.0, 0.0, 5.0, 5.0)).is_empty());
        assert_eq!(
            a.intersect(&Rect::new(5.0, 5.0, 10.0, 10.0)),
            Rect::new(5.0, 5.0, 5.0, 5.0)
        );
    }
}
