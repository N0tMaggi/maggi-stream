use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScrollId {
    Page,
    Sidebar,
    /// A horizontal row of cards, counted from the top of the page.
    Row(u32),
    Panel,
    Menu(usize),
}

impl ScrollId {
    pub fn is_horizontal(self) -> bool {
        matches!(self, Self::Row(_))
    }
}

/// Moves towards `goal` over a few frames.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Scroll {
    pub now: f32,
    pub goal: f32,
    pub max: f32,
}

impl Scroll {
    fn step(&mut self) -> bool {
        let rest = self.goal - self.now;
        // Whole pixels keep text sharp, so the last bit is taken at once.
        self.now = if rest.abs() < 1.5 {
            self.goal
        } else {
            (self.now + rest * 0.35).round()
        };
        rest != 0.0
    }
}

#[derive(Default)]
pub struct Scrolls(HashMap<ScrollId, Scroll>);

impl Scrolls {
    pub fn get(&self, id: ScrollId) -> Scroll {
        self.0.get(&id).copied().unwrap_or_default()
    }

    /// Called by the view once it knows how much there is to scroll. Returns
    /// true when the position had to be corrected.
    pub fn set_max(&mut self, id: ScrollId, max: f32) -> bool {
        let scroll = self.0.entry(id).or_default();
        scroll.max = max.max(0.0);
        let before = scroll.now;
        scroll.goal = scroll.goal.min(scroll.max);
        scroll.now = scroll.now.min(scroll.max);
        scroll.now != before
    }

    pub fn by(&mut self, id: ScrollId, distance: f32) {
        let scroll = self.0.entry(id).or_default();
        scroll.goal = (scroll.goal + distance).clamp(0.0, scroll.max);
    }

    /// Without the animation, for example while dragging a scroll bar.
    pub fn jump(&mut self, id: ScrollId, position: f32) {
        let scroll = self.0.entry(id).or_default();
        scroll.now = position.max(0.0).round();
        scroll.goal = scroll.now;
        // The view corrects this once the content is known.
        scroll.max = scroll.max.max(scroll.now);
    }

    pub fn forget(&mut self, id: ScrollId) {
        self.0.remove(&id);
    }

    pub fn forget_page(&mut self) {
        self.0
            .retain(|id, _| !matches!(id, ScrollId::Page | ScrollId::Row(_)));
    }

    /// Advances all animations and returns what has moved.
    pub fn step(&mut self) -> Vec<ScrollId> {
        self.0
            .iter_mut()
            .filter_map(|(id, scroll)| scroll.step().then_some(*id))
            .collect()
    }

    pub fn moving(&self) -> bool {
        self.0.values().any(|scroll| scroll.now != scroll.goal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_the_goal_and_stops() {
        let mut scrolls = Scrolls::default();
        scrolls.set_max(ScrollId::Page, 500.0);
        scrolls.by(ScrollId::Page, 900.0);
        let mut steps = 0;
        while scrolls.moving() {
            scrolls.step();
            steps += 1;
            assert!(steps < 60);
        }
        assert_eq!(scrolls.get(ScrollId::Page).now, 500.0);
    }

    #[test]
    fn a_shorter_page_pulls_the_position_back() {
        let mut scrolls = Scrolls::default();
        scrolls.jump(ScrollId::Page, 300.0);
        assert!(!scrolls.set_max(ScrollId::Page, 400.0));
        assert!(scrolls.set_max(ScrollId::Page, 100.0));
        assert_eq!(scrolls.get(ScrollId::Page).now, 100.0);
    }
}
