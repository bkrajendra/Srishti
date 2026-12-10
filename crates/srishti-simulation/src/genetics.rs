//! Simplified genetics and initial state for new individuals.

use std::collections::BTreeSet;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    Activity, AnimalState, Emotions, Genome, HumanState, Inventory, Life, LifeStats, Needs,
    Personality, Relations, Species, Vitals,
};

use crate::rules;

/// Approximately normal noise with mean 0 and the given standard deviation.
pub fn noise(rng: &mut ChaCha8Rng, sd: f32) -> f32 {
    let s: f32 = (0..4).map(|_| rng.random_range(-1.0f32..1.0)).sum();
    // Sum of 4 U(-1,1) has variance 4/3.
    s * sd / (4.0f32 / 3.0).sqrt()
}

/// Founders: traits centred on 0.5 with individual variation.
pub fn founder_genome(rng: &mut ChaCha8Rng) -> Genome {
    let mut a = [0.0; Genome::LEN];
    for v in &mut a {
        *v = 0.5 + noise(rng, 0.15);
    }
    Genome::from_array(a)
}

/// Child genome: per-gene parent mean plus a small mutation.
pub fn child_genome(rng: &mut ChaCha8Rng, mother: &Genome, father: &Genome) -> Genome {
    let (m, f) = (mother.to_array(), father.to_array());
    let mut a = [0.0; Genome::LEN];
    for i in 0..Genome::LEN {
        a[i] = (m[i] + f[i]) / 2.0 + noise(rng, rules::GENE_MUTATION);
    }
    Genome::from_array(a)
}

/// Lifespan varies by individual: longevity gene plus noise, 30 to 95 years.
pub fn human_lifespan_days(rng: &mut ChaCha8Rng, g: &Genome) -> u32 {
    let years = (50.0 + 25.0 * g.longevity + noise(rng, 6.0)).clamp(30.0, 95.0);
    (years * 365.0) as u32
}

pub fn animal_lifespan_days(rng: &mut ChaCha8Rng, s: Species) -> u32 {
    let base = rules::species(s).lifespan_years;
    ((base * (1.0 + noise(rng, 0.15))).max(1.0) * 365.0) as u32
}

pub fn new_human_state(
    rng: &mut ChaCha8Rng,
    genome: Genome,
    relations: Relations,
    generation: u32,
) -> HumanState {
    let lifespan_days = human_lifespan_days(rng, &genome);
    let personality = Personality::from(&genome);
    HumanState {
        genome,
        personality,
        needs: Needs {
            hunger: rng.random_range(0.0..0.3),
            thirst: rng.random_range(0.0..0.3),
            ..Default::default()
        },
        vitals: Vitals::default(),
        emotions: Emotions {
            joy: 0.3,
            curiosity: personality.curiosity * 0.5,
            affection: 0.3,
            trust: 0.3,
            ..Default::default()
        },
        inventory: Inventory::default(),
        skills: Default::default(),
        knowledge: Default::default(),
        memory: Vec::new(),
        social: Default::default(),
        relations,
        activity: Activity::default(),
        life: Life {
            lifespan_days,
            generation,
            pregnancy: None,
            last_birth_tick: None,
            stats: LifeStats::default(),
        },
    }
}

pub fn new_animal_state(
    rng: &mut ChaCha8Rng,
    species: Species,
    generation: u32,
    mother: Option<srishti_domain::EntityId>,
) -> AnimalState {
    AnimalState {
        needs: Needs {
            hunger: rng.random_range(0.0..0.3),
            thirst: rng.random_range(0.0..0.3),
            ..Default::default()
        },
        vitals: Vitals::default(),
        activity: Activity::default(),
        life: Life {
            lifespan_days: animal_lifespan_days(rng, species),
            generation,
            pregnancy: None,
            last_birth_tick: None,
            stats: LifeStats::default(),
        },
        mother,
        tame: None,
    }
}

const SYLLABLES_A: &[&str] = &[
    "A", "Ka", "Ma", "Ra", "Su", "De", "Vi", "Na", "Ta", "Ja", "Ri", "Pa", "Ish", "Ud", "Om", "Ga",
    "Lo", "Shi", "Bha", "Ve",
];
const SYLLABLES_B: &[&str] = &[
    "ru", "ya", "vi", "la", "sha", "ni", "dha", "ka", "ma", "ra", "ti", "va", "na", "ji", "ha",
    "mi", "lo", "su", "pa", "de",
];

/// A new name never used before in this world.
pub fn unique_name(rng: &mut ChaCha8Rng, used: &mut BTreeSet<String>) -> String {
    for attempt in 0.. {
        let mut name = String::from(SYLLABLES_A[rng.random_range(0..SYLLABLES_A.len())]);
        let parts = 1 + rng.random_range(0..2) + attempt / 50;
        for _ in 0..parts {
            name.push_str(SYLLABLES_B[rng.random_range(0..SYLLABLES_B.len())]);
        }
        if used.insert(name.clone()) {
            return name;
        }
    }
    unreachable!()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn children_resemble_parents() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let tall = Genome::from_array([0.9; Genome::LEN]);
        let short = Genome::from_array([0.1; Genome::LEN]);
        let mut mean = 0.0;
        for _ in 0..200 {
            let c = child_genome(&mut rng, &tall, &tall);
            assert!(c.strength > 0.7);
            mean += child_genome(&mut rng, &tall, &short).strength;
        }
        assert!((mean / 200.0 - 0.5).abs() < 0.03);
    }

    #[test]
    fn lifespans_vary_and_track_longevity() {
        let mut rng = ChaCha8Rng::seed_from_u64(2);
        let long = Genome {
            longevity: 1.0,
            ..founder_genome(&mut rng)
        };
        let short = Genome {
            longevity: 0.0,
            ..long
        };
        let l: Vec<u32> = (0..50)
            .map(|_| human_lifespan_days(&mut rng, &long))
            .collect();
        let s: Vec<u32> = (0..50)
            .map(|_| human_lifespan_days(&mut rng, &short))
            .collect();
        assert!(l.iter().sum::<u32>() > s.iter().sum::<u32>());
        assert!(l.iter().min() != l.iter().max());
    }

    #[test]
    fn names_are_unique() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let mut used = BTreeSet::new();
        for _ in 0..2000 {
            unique_name(&mut rng, &mut used);
        }
        assert_eq!(used.len(), 2000);
    }
}
