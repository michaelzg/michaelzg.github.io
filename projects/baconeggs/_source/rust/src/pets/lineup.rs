//! Shuffle the party sizes, coats and places independently.
use super::{Fur, Guests, Rng, CATS, DOGS, MAX_PETS, SPOTS};

// Pick uniformly from the eligible entries without retrying a random draw.
fn take<T: Copy>(pool: &mut Vec<T>, rng: &mut Rng, eligible: impl Fn(T) -> bool) -> T {
    let mut choices = pool.iter().enumerate().filter(|&(_, &v)| eligible(v));
    let draw = (rng.next() * choices.clone().count() as f32) as usize;
    let (index, _) = choices.nth(draw).unwrap();
    pool.swap_remove(index)
}

/// Everything comes round once before anything comes back.
pub(crate) struct Rotation<T> {
    remaining: Vec<T>,
    last: Option<T>,
}

impl<T: Copy + PartialEq> Rotation<T> {
    pub(crate) fn new() -> Self {
        Self { remaining: Vec::new(), last: None }
    }

    pub(crate) fn draw(&mut self, rng: &mut Rng, all: &[T], group: &[T]) -> T {
        if self.remaining.is_empty() {
            self.remaining.extend_from_slice(all);
        }
        // A refill can happen halfway through a group.
        let item = take(&mut self.remaining, rng, |v| Some(v) != self.last && !group.contains(&v));
        self.last = Some(item);
        item
    }
}

pub(super) struct Lineup {
    groups: Vec<(usize, usize)>,
    last_size: usize,
    cats: Rotation<Fur>,
    dogs: Rotation<Fur>,
    spots: Rotation<f32>,
}

impl Lineup {
    pub(super) fn new() -> Self {
        Self { groups: Vec::new(), last_size: 0, cats: Rotation::new(), dogs: Rotation::new(), spots: Rotation::new() }
    }

    pub(super) fn draw(&mut self, rng: &mut Rng) -> Guests {
        if self.groups.is_empty() {
            for size in 1..=MAX_PETS {
                self.groups.extend((0..=size).map(|dogs| (size, dogs)));
            }
        }
        // A size with more than half the remaining entries must go next
        // to leave enough other sizes to separate its visits.
        let mut counts = [0; MAX_PETS + 1];
        for &(size, _) in &self.groups {
            counts[size] += 1;
        }
        let must = counts.iter().position(|&n| 2 * n > self.groups.len());
        let (size, mut dogs) = take(&mut self.groups, rng, |(n, _)| {
            n != self.last_size && must.is_none_or(|m| m == n)
        });
        self.last_size = size;

        // Shuffle species first so the visible order preserves each coat rotation.
        let mut fur = Vec::with_capacity(size);
        for left in (1..=size).rev() {
            let coat = if rng.next() * (left as f32) < dogs as f32 {
                dogs -= 1;
                self.dogs.draw(rng, &DOGS, &fur)
            } else {
                self.cats.draw(rng, &CATS, &fur)
            };
            fur.push(coat);
        }
        Guests {
            fur,
            angle: self.spots.draw(rng, &SPOTS, &[]) + rng.range(-0.06, 0.06),
            mirrored: rng.next() < 0.5,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mix_visits_once_per_cycle_and_neighbors_change_size() {
        for seed in [0, 1, 231, 4627, 0x93e2fb07] {
            let mut lineup = Lineup::new();
            let mut rng = Rng(seed);
            let mut last_size = 0;
            for _ in 0..20 {
                let mut seen = Vec::new();
                for _ in 0..14 {
                    let pets = lineup.draw(&mut rng).fur;
                    assert!((1..=4).contains(&pets.len()));
                    assert_ne!(pets.len(), last_size);
                    last_size = pets.len();
                    let dogs = pets.iter().filter(|p| p.dog()).count();
                    let mix = (pets.len() - dogs, dogs);
                    assert!(!seen.contains(&mix));
                    seen.push(mix);
                }
            }
        }
    }

    #[test]
    fn groups_stay_distinct_across_coat_and_spot_refills() {
        let mut lineup = Lineup::new();
        let mut rng = Rng(231);
        let visits: Vec<_> = (0..280).map(|_| lineup.draw(&mut rng)).collect();
        for v in &visits {
            for (i, coat) in v.fur.iter().enumerate() {
                assert!(!v.fur[..i].contains(coat));
            }
        }
        for all in [&CATS[..], &DOGS[..]] {
            let coats: Vec<_> = visits.iter().flat_map(|v| &v.fur).filter(|f| all.contains(f)).collect();
            for cycle in coats.chunks_exact(all.len()) {
                assert!(all.iter().all(|coat| cycle.contains(&coat)));
            }
            assert!(coats.windows(2).all(|pair| pair[0] != pair[1]));
        }
        for cycle in visits.chunks_exact(SPOTS.len()) {
            assert!(SPOTS.iter().all(|spot| cycle.iter().any(|v| (v.angle - spot).abs() <= 0.06)));
        }
        assert!(visits.windows(2).all(|v| (v[0].angle - v[1].angle).abs() > 0.15));
        for dog in [false, true] {
            assert!(visits.iter().any(|v| v.mirrored == dog));
            assert!(visits.iter().any(|v| v.fur.len() == 2 && v.fur[0].dog() == dog && v.fur[1].dog() != dog));
        }
    }
}
