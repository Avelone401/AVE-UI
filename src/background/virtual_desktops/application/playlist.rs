use rand::{SeedableRng, rngs::StdRng, seq::SliceRandom};

/// Order on which the wallpapers of a collection are shown.
#[derive(Debug, Clone, Copy)]
pub enum PlaylistOrder {
    AsListed,
    /// All the wallpapers are shown once, on a random order, before any of them is repeated.
    /// The same seed always gives the same order, so it's possible to go back.
    Shuffled {
        seed: u64,
    },
}

impl PlaylistOrder {
    /// Index of the wallpaper to show after `steps` changes, that are negative when going back.
    /// `None` if there are no wallpapers.
    pub fn index_after(&self, steps: i64, wallpapers: usize) -> Option<usize> {
        let round = steps.checked_div_euclid(wallpapers as i64)?;
        let position = steps.rem_euclid(wallpapers as i64) as usize;
        match self {
            // with two wallpapers, the only order that doesn't repeat them is the listed one
            Self::Shuffled { seed } if wallpapers > 2 => {
                Some(shuffled_round(*seed, round, wallpapers)[position])
            }
            _ => Some(position),
        }
    }
}

fn shuffled_round(seed: u64, round: i64, wallpapers: usize) -> Vec<usize> {
    let mut order = shuffled(seed, round, wallpapers);
    let last_shown = shuffled(seed, round - 1, wallpapers).pop();
    if last_shown.as_ref() == order.first() {
        order.swap(0, 1);
    }
    order
}

fn shuffled(seed: u64, round: i64, wallpapers: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..wallpapers).collect();
    order.shuffle(&mut StdRng::seed_from_u64(seed.wrapping_add_signed(round)));
    order
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    const WALLPAPERS: usize = 263;

    fn shown(order: PlaylistOrder, steps: std::ops::Range<i64>, wallpapers: usize) -> Vec<usize> {
        steps
            .map(|step| order.index_after(step, wallpapers).unwrap())
            .collect()
    }

    #[test]
    fn the_listed_order_goes_around_in_both_directions() {
        assert_eq!(
            shown(PlaylistOrder::AsListed, -2..5, 3),
            [1, 2, 0, 1, 2, 0, 1]
        );
    }

    #[test]
    fn all_the_wallpapers_are_shown_before_repeating_one() {
        let order = PlaylistOrder::Shuffled { seed: 7 };
        let round = WALLPAPERS as i64;
        for start in [-round, 0, round] {
            let shown = shown(order, start..start + round, WALLPAPERS);
            assert_eq!(shown.iter().collect::<HashSet<_>>().len(), WALLPAPERS);
        }
        // not the same order on every round
        assert_ne!(
            shown(order, 0..round, WALLPAPERS),
            shown(order, round..round * 2, WALLPAPERS)
        );
    }

    #[test]
    fn a_wallpaper_is_never_shown_twice_in_a_row() {
        for seed in 0..50 {
            for wallpapers in 2..6 {
                let shown = shown(PlaylistOrder::Shuffled { seed }, -30..30, wallpapers);
                assert!(
                    shown.windows(2).all(|pair| pair[0] != pair[1]),
                    "{wallpapers} wallpapers, seed {seed}: {shown:?}"
                );
            }
        }
    }

    #[test]
    fn it_does_not_start_always_with_the_same_wallpaper() {
        let first = (0..20)
            .map(|seed| PlaylistOrder::Shuffled { seed }.index_after(0, WALLPAPERS))
            .collect::<HashSet<_>>();
        assert!(first.len() > 10, "{first:?}");
    }

    #[test]
    fn an_empty_collection_has_nothing_to_show() {
        assert_eq!(PlaylistOrder::AsListed.index_after(1, 0), None);
        assert_eq!(PlaylistOrder::Shuffled { seed: 1 }.index_after(1, 0), None);
    }
}
