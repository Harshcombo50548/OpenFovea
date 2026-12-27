use crate::session::Target;

const BACKGROUND: u32 = 0xff80_8080;
const MARK: u32 = 0xff00_0000;
const DISC_RADIUS_PX: u32 = 13;
const CENTRE_RADIUS_PX: u32 = 4;

pub(crate) fn draw(width_px: u32, height_px: u32, target: Target) -> Vec<u32> {
    let mut pixels = vec![BACKGROUND; (width_px * height_px) as usize];
    let left = target.x_px.saturating_sub(DISC_RADIUS_PX);
    let top = target.y_px.saturating_sub(DISC_RADIUS_PX);
    let rows = pixels.chunks_exact_mut(width_px as usize);
    for (y, row) in (top..=target.y_px + DISC_RADIUS_PX).zip(rows.skip(top as usize)) {
        let columns = left..=target.x_px + DISC_RADIUS_PX;
        for (x, pixel) in columns.zip(row.iter_mut().skip(left as usize)) {
            if is_marked(x.abs_diff(target.x_px), y.abs_diff(target.y_px)) {
                *pixel = MARK;
            }
        }
    }
    pixels
}

fn is_marked(across_px: u32, down_px: u32) -> bool {
    let within = |radius: u32| across_px * across_px + down_px * down_px <= radius * radius;
    let on_cross = across_px.min(down_px) <= CENTRE_RADIUS_PX;
    within(CENTRE_RADIUS_PX) || (within(DISC_RADIUS_PX) && !on_cross)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: u32 = 90;
    const HEIGHT: u32 = 60;

    fn marked_pixels(target: Target) -> Vec<(u32, u32)> {
        let pixels = draw(WIDTH, HEIGHT, target);
        assert_eq!(pixels.len(), (WIDTH * HEIGHT) as usize);
        (0..)
            .zip(pixels)
            .filter(|&(_, pixel)| pixel == MARK)
            .map(|(index, _)| (index % WIDTH, index / WIDTH))
            .collect()
    }

    #[test]
    fn the_mark_is_centred_on_the_target_pixel() {
        let marked = marked_pixels(Target { x_px: 40, y_px: 25 });
        let columns = marked.iter().map(|&(x, _)| x);
        let rows = marked.iter().map(|&(_, y)| y);
        assert_eq!((columns.clone().min(), columns.max()), (Some(28), Some(52)));
        assert_eq!((rows.clone().min(), rows.max()), (Some(13), Some(37)));
        for &(x, y) in &marked {
            assert!(marked.contains(&(80 - x, y)), "no mirror of {x}, {y}");
            assert!(marked.contains(&(x, 50 - y)), "no mirror of {x}, {y}");
        }
    }

    #[test]
    fn a_gap_sets_the_centre_apart_from_the_rest() {
        let marked = marked_pixels(Target { x_px: 40, y_px: 25 });
        let centre = |&&(x, y): &&(u32, u32)| x.abs_diff(40) < 7 && y.abs_diff(25) < 7;
        let across = marked.iter().filter(centre).filter(|&&(_, y)| y == 25);
        assert_eq!(across.count(), 9);
        assert!(!marked.contains(&(46, 25)));
        assert!(!marked.contains(&(40, 19)));
        assert!(marked.contains(&(47, 32)));
    }

    #[test]
    fn a_target_in_a_corner_keeps_its_centre_and_does_not_wrap_around() {
        for (x_px, y_px) in [
            (0, 0),
            (WIDTH - 1, 0),
            (0, HEIGHT - 1),
            (WIDTH - 1, HEIGHT - 1),
        ] {
            let marked = marked_pixels(Target { x_px, y_px });
            assert!(marked.contains(&(x_px, y_px)));
            for (x, y) in marked {
                let distance_px = x.abs_diff(x_px).max(y.abs_diff(y_px));
                assert!(distance_px <= 13, "{x}, {y} belongs to {x_px}, {y_px}");
            }
        }
    }
}
