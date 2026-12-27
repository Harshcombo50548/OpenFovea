use crate::session::Target;

const BACKGROUND: [u8; 3] = [32, 32, 32];
const RED: [u8; 3] = [255, 42, 42];
const WHITE: [u8; 3] = [255, 255, 255];
const CENTRE_RADIUS_PX: f32 = 4.0;
const DISC_RADIUS_PX: f32 = 13.0;
const GLOW_RADIUS_PX: u32 = 60;
const GLOW_BESIDE_THE_DISC: f32 = 0.7;

pub(crate) fn draw(width_px: u32, height_px: u32, target: Target) -> Vec<u32> {
    let mut pixels = vec![opaque(BACKGROUND); (width_px * height_px) as usize];
    let left = target.x_px.saturating_sub(GLOW_RADIUS_PX);
    let top = target.y_px.saturating_sub(GLOW_RADIUS_PX);
    let rows = pixels.chunks_exact_mut(width_px as usize);
    for (y, row) in (top..=target.y_px + GLOW_RADIUS_PX).zip(rows.skip(top as usize)) {
        let columns = left..=target.x_px + GLOW_RADIUS_PX;
        for (x, pixel) in columns.zip(row.iter_mut().skip(left as usize)) {
            *pixel = opaque(colour(x.abs_diff(target.x_px), y.abs_diff(target.y_px)));
        }
    }
    pixels
}

fn colour(across_px: u32, down_px: u32) -> [u8; 3] {
    let from_centre_px = (across_px as f32).hypot(down_px as f32);
    let on_cross = across_px.min(down_px) as f32 <= CENTRE_RADIUS_PX;
    if from_centre_px <= CENTRE_RADIUS_PX {
        WHITE
    } else if from_centre_px > DISC_RADIUS_PX {
        glow(from_centre_px)
    } else if on_cross {
        BACKGROUND
    } else {
        RED
    }
}

fn glow(from_centre_px: f32) -> [u8; 3] {
    let fade_px = GLOW_RADIUS_PX as f32 - DISC_RADIUS_PX;
    let left = ((GLOW_RADIUS_PX as f32 - from_centre_px) / fade_px).max(0.0);
    let strength = GLOW_BESIDE_THE_DISC * left * left;
    std::array::from_fn(|channel| {
        let (dark, red) = (f32::from(BACKGROUND[channel]), f32::from(RED[channel]));
        (dark + (red - dark) * strength).round() as u8
    })
}

fn opaque([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([255, red, green, blue])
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
            .filter(|&(_, pixel)| pixel == opaque(RED) || pixel == opaque(WHITE))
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

    #[test]
    fn the_glow_fades_into_the_background() {
        let red_at = |from_centre_px: u32| colour(from_centre_px, 0)[0];
        let beside_the_disc = DISC_RADIUS_PX as u32 + 1;
        let fades = (beside_the_disc..GLOW_RADIUS_PX).all(|px| red_at(px + 1) <= red_at(px));
        assert!(fades);
        assert!(red_at(beside_the_disc) > 150);
        assert_eq!(colour(GLOW_RADIUS_PX, 0), BACKGROUND);
        assert_eq!(colour(GLOW_RADIUS_PX, GLOW_RADIUS_PX), BACKGROUND);
    }

    #[test]
    fn the_disc_and_the_centre_stand_out_from_the_background() {
        let luminance = |colour: [u8; 3]| {
            let [red, green, blue] = colour.map(|value| (f64::from(value) / 255.0).powf(2.2));
            0.2126 * red + 0.7152 * green + 0.0722 * blue
        };
        let contrast = |colour| (luminance(colour) + 0.05) / (luminance(BACKGROUND) + 0.05);
        assert!(contrast(RED) > 4.0);
        assert!(contrast(WHITE) > 15.0);
    }
}
