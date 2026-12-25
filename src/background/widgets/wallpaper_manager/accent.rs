//! Chooses the accent color that represents a picture.

pub type Rgb = [u8; 3];

/// The similar hues are counted together, these are the groups that the whole circle has.
const GROUPS: usize = 36;

/// Lowest saturation and brightness of a color, the others are seen as grays or as black.
const MIN_SATURATION: f32 = 0.25;
const MIN_BRIGHTNESS: f32 = 0.25;

/// Smallest part of the picture that a color has to cover.
const MIN_AREA: f32 = 0.005;

/// Pixels of similar hues.
#[derive(Debug, Default, Clone, Copy)]
struct Group {
    pixels: f32,
    weight: f32,
    /// Every color multiplied by its weight.
    sum: [f32; 3],
}

impl Group {
    fn add(&mut self, other: &Group) {
        self.pixels += other.pixels;
        self.weight += other.weight;
        for (sum, other) in self.sum.iter_mut().zip(other.sum) {
            *sum += other;
        }
    }

    fn color(&self) -> Rgb {
        self.sum.map(|sum| (sum / self.weight).round() as u8)
    }
}

/// Returns `None` if the picture has no color that stands out, as a black and white one. The
/// pixels are red, green, blue and opacity.
pub fn accent_of(pixels: impl IntoIterator<Item = [u8; 4]>) -> Option<Rgb> {
    let mut groups = [Group::default(); GROUPS];
    let mut total = 0.0;
    for [r, g, b, opacity] in pixels {
        if opacity < 128 {
            continue;
        }
        total += 1.0;
        let color = [r, g, b].map(f32::from);
        if let Some((hue, vividness)) = hue_and_vividness(color) {
            // the vivid colors stand out much more than their area
            let weight = vividness * vividness;
            groups[(hue * GROUPS as f32) as usize % GROUPS].add(&Group {
                pixels: 1.0,
                weight,
                sum: color.map(|channel| channel * weight),
            });
        }
    }

    // the tones of a color can fall on both sides of the limit of a group
    let with_neighbors = |index: usize| {
        let mut joined = groups[index];
        joined.add(&groups[(index + 1) % GROUPS]);
        joined.add(&groups[(index + GROUPS - 1) % GROUPS]);
        joined
    };
    (0..GROUPS)
        .map(with_neighbors)
        .filter(|group| group.pixels > 0.0 && group.pixels >= total * MIN_AREA)
        .max_by(|a, b| a.weight.total_cmp(&b.weight))
        .map(|group| group.color())
}

/// The hue and how far the color is from a gray, both from 0 to 1. `None` for grays and blacks.
fn hue_and_vividness([r, g, b]: [f32; 3]) -> Option<(f32, f32)> {
    let max = r.max(g).max(b);
    let range = max - r.min(g).min(b);
    if max < MIN_BRIGHTNESS * 255.0 || range < MIN_SATURATION * max {
        return None;
    }
    let hue = if max == r {
        (g - b) / range
    } else if max == g {
        (b - r) / range + 2.0
    } else {
        (r - g) / range + 4.0
    };
    Some(((hue / 6.0).rem_euclid(1.0), range / 255.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAY: Rgb = [120, 120, 124];
    const ORANGE: Rgb = [235, 120, 30];
    const BLUE: Rgb = [40, 90, 220];

    /// A picture with this many pixels of each color.
    fn accent(areas: &[(Rgb, usize)]) -> Option<Rgb> {
        let pixels = areas
            .iter()
            .flat_map(|([r, g, b], pixels)| std::iter::repeat_n([*r, *g, *b, 255], *pixels));
        accent_of(pixels.collect::<Vec<_>>())
    }

    #[test]
    fn a_picture_of_one_color_has_it_as_accent() {
        assert_eq!(accent(&[(BLUE, 500)]), Some(BLUE));
    }

    #[test]
    fn grays_are_never_the_accent() {
        assert_eq!(accent(&[(GRAY, 950), (ORANGE, 50)]), Some(ORANGE));
        assert_eq!(accent(&[(GRAY, 500), ([0; 3], 300), ([255; 3], 200)]), None);
    }

    #[test]
    fn some_loose_pixels_are_not_enough() {
        assert_eq!(accent(&[(GRAY, 998), (ORANGE, 2)]), None);
    }

    #[test]
    fn the_largest_area_wins_if_both_are_vivid() {
        assert_eq!(accent(&[(ORANGE, 300), (BLUE, 600)]), Some(BLUE));
    }

    #[test]
    fn a_vivid_area_wins_over_a_larger_dull_one() {
        let dull = [90, 105, 125];
        assert_eq!(accent(&[(dull, 700), (ORANGE, 200)]), Some(ORANGE));
    }

    #[test]
    fn the_reds_of_both_ends_of_the_circle_of_hues_are_together() {
        let (rose, vermilion, green) = ([220, 30, 46], [220, 46, 30], [30, 220, 60]);
        let accent = accent(&[(rose, 300), (vermilion, 300), (green, 500)]);
        assert_eq!(accent, Some([220, 38, 38]));
    }

    #[test]
    fn what_is_transparent_is_not_seen() {
        let pixels = [[235, 120, 30, 0], [40, 90, 220, 255]];
        assert_eq!(accent_of(pixels), Some(BLUE));
        assert_eq!(accent_of([]), None);
    }
}
