//! Pictures that are ready to be drawn.

/// Premultiplied BGRA rows without padding.
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub data: Box<[u8]>,
}

#[derive(Debug, PartialEq)]
pub struct Cover {
    pub width: u32,
    pub height: u32,
    pub x: u32,
    pub y: u32,
}

/// The size `source` is scaled to and the corner where `target` is cut out.
pub fn cover(source: (u32, u32), target: (u32, u32)) -> Cover {
    let ratio = |target: u32, source: u32| f64::from(target) / f64::from(source.max(1));
    let factor = ratio(target.0, source.0).max(ratio(target.1, source.1));
    let scaled =
        |source: u32, target: u32| ((f64::from(source) * factor).round() as u32).max(target);
    let (width, height) = (scaled(source.0, target.0), scaled(source.1, target.1));
    Cover {
        width,
        height,
        x: (width - target.0) / 2,
        y: (height - target.1) / 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn covers_the_target_and_centers_the_rest() {
        let wide = cover((1920, 1080), (160, 240));
        assert_eq!((wide.height, wide.y), (240, 0));
        assert_eq!(wide.width, 427);
        assert_eq!(wide.x, 133);
        let same = cover((160, 240), (160, 240));
        assert_eq!((same.width, same.height, same.x, same.y), (160, 240, 0, 0));
    }

    #[test]
    fn a_broken_size_does_not_divide_by_zero() {
        let broken = cover((0, 0), (10, 10));
        assert!(broken.width >= 10 && broken.height >= 10);
    }
}
