use serde::Serialize;

/// Physical-pixel rectangle in virtual-screen coordinates (right/bottom exclusive).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Rect {
    pub fn contains(&self, other: &Rect) -> bool {
        self.left <= other.left
            && self.top <= other.top
            && self.right >= other.right
            && self.bottom >= other.bottom
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: Rect = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn contains_equal_rect() {
        assert!(A.contains(&A));
    }

    #[test]
    fn larger_rect_contains_smaller() {
        let big = Rect { left: -8, top: -8, right: 1928, bottom: 1088 };
        assert!(big.contains(&A));
    }

    #[test]
    fn inner_sticking_out_by_one_px_is_not_contained() {
        for r in [
            Rect { left: -1, ..A },
            Rect { top: -1, ..A },
            Rect { right: 1921, ..A },
            Rect { bottom: 1081, ..A },
        ] {
            assert!(!A.contains(&r), "{r:?}");
        }
    }
}
