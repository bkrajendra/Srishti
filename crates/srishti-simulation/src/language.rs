//! Words (M5c part 2): each person names concepts (resources, animals, recipes, kin) with
//! words they were taught as children, picked up in conversation or made up for something new.
//! Copying is imperfect, so groups that rarely talk drift apart; how well two people share
//! words scales how well they can teach each other. The language is engine data, never free
//! LLM text (decision 5).

use std::collections::BTreeMap;

use rand::RngExt;
use rand_chacha::ChaCha8Rng;

pub type Lexicon = BTreeMap<String, String>;

/// Chance a child mishears a word while learning it, and an adult while picking one up.
pub const CHILD_SLIP: f64 = 0.06;
pub const ADULT_SLIP: f64 = 0.01;
/// Chance of taking up someone else's word for a thing one already has a word for, before
/// trust.
pub const ACCOMMODATE: f64 = 0.15;

const CONSONANTS: &[u8] = b"bdghjklmnprstvy";
const VOWELS: &[u8] = b"aeiou";

/// Concepts every band has words for from the start.
pub const BASIC: &[&str] = &[
    "berries", "wood", "stone", "clay", "fibre", "water", "meat", "deer", "rabbit", "boar", "wolf",
    "mother", "father", "child", "partner", "fire", "home",
];

/// A new word: two or three consonant-vowel syllables, sometimes closed by a consonant.
pub fn coin(rng: &mut ChaCha8Rng) -> String {
    let syllables = if rng.random_bool(0.3) { 3 } else { 2 };
    let mut w = String::new();
    for _ in 0..syllables {
        w.push(CONSONANTS[rng.random_range(0..CONSONANTS.len())] as char);
        w.push(VOWELS[rng.random_range(0..VOWELS.len())] as char);
    }
    if rng.random_bool(0.25) {
        w.push(CONSONANTS[rng.random_range(0..CONSONANTS.len())] as char);
    }
    w
}

/// A word as someone else hears and repeats it: one sound changed, dropped or doubled.
pub fn slip(word: &str, rng: &mut ChaCha8Rng) -> String {
    let mut c: Vec<u8> = word.bytes().collect();
    if c.is_empty() {
        return coin(rng);
    }
    let i = rng.random_range(0..c.len());
    match rng.random_range(0..4) {
        // Most slips swap a sound for one of the same kind.
        0 | 1 => {
            let set = if VOWELS.contains(&c[i]) {
                VOWELS
            } else {
                CONSONANTS
            };
            c[i] = set[rng.random_range(0..set.len())];
        }
        2 if c.len() > 3 => {
            c.remove(i);
        }
        _ => {
            let set = if VOWELS.contains(&c[i]) {
                VOWELS
            } else {
                CONSONANTS
            };
            c.insert(i, set[rng.random_range(0..set.len())]);
        }
    }
    String::from_utf8(c).unwrap_or_default()
}

/// The founding band's shared words.
pub fn founding(rng: &mut ChaCha8Rng) -> Lexicon {
    BASIC.iter().map(|c| (c.to_string(), coin(rng))).collect()
}

fn edit_distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<u8>, Vec<u8>) = (a.bytes().collect(), b.bytes().collect());
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur = vec![i + 1; b.len() + 1];
        for (j, cb) in b.iter().enumerate() {
            cur[j + 1] = (prev[j] + usize::from(ca != cb))
                .min(prev[j + 1] + 1)
                .min(cur[j] + 1);
        }
        prev = cur;
    }
    prev[b.len()]
}

/// How well two people understand each other, 0..=1: over the concepts both have words for,
/// the same word counts fully and a word one sound off counts half. With nothing in common
/// to compare, they understand each other half as well as they might.
pub fn understanding(a: &Lexicon, b: &Lexicon) -> f32 {
    let (mut n, mut score) = (0u32, 0.0f32);
    for (concept, wa) in a {
        if let Some(wb) = b.get(concept) {
            n += 1;
            score += match edit_distance(wa, wb) {
                0 => 1.0,
                1 => 0.5,
                _ => 0.0,
            };
        }
    }
    if n == 0 { 0.5 } else { score / n as f32 }
}

/// `listener` hears `speaker` use up to `n` words. A word the listener lacks is taken up (with
/// a chance of mishearing); a different word for the same thing is adopted with chance
/// `accommodate`. Returns how many words changed.
pub fn hear(
    speaker: &Lexicon,
    listener: &mut Lexicon,
    n: usize,
    slip_chance: f64,
    accommodate: f64,
    rng: &mut ChaCha8Rng,
) -> u32 {
    if speaker.is_empty() {
        return 0;
    }
    let concepts: Vec<&String> = speaker.keys().collect();
    let mut changed = 0;
    for _ in 0..n {
        let c = concepts[rng.random_range(0..concepts.len())];
        let word = &speaker[c];
        let heard = if rng.random_bool(slip_chance) {
            slip(word, rng)
        } else {
            word.clone()
        };
        match listener.get(c) {
            None => {
                listener.insert(c.clone(), heard);
                changed += 1;
            }
            Some(own) if own != word && rng.random_bool(accommodate.clamp(0.0, 1.0)) => {
                listener.insert(c.clone(), heard);
                changed += 1;
            }
            _ => {}
        }
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn words_slip_by_one_sound() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        for _ in 0..200 {
            let w = coin(&mut rng);
            assert!((4..=7).contains(&w.len()), "{w}");
            assert!(edit_distance(&w, &slip(&w, &mut rng)) <= 1);
        }
        assert_eq!(edit_distance("kalu", "kalu"), 0);
        assert_eq!(edit_distance("kalu", "kelu"), 1);
        assert_eq!(edit_distance("kalu", "kalun"), 1);
    }

    /// Two bands with one founding language, each teaching its children and talking only among
    /// themselves, drift apart over generations, while each band stays mutually intelligible.
    #[test]
    fn isolated_bands_drift_apart_over_generations() {
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        let base = founding(&mut rng);
        let mut bands: Vec<Vec<Lexicon>> = vec![vec![base.clone(); 8], vec![base.clone(); 8]];
        let mut history = Vec::new();
        for _generation in 0..40 {
            for band in &mut bands {
                // Children learn from the adults (a fresh generation replaces the old) ...
                let adults = band.clone();
                for child in band.iter_mut() {
                    child.clear();
                    let (m, f) = (
                        rng.random_range(0..adults.len()),
                        rng.random_range(0..adults.len()),
                    );
                    for parent in [m, f, m] {
                        hear(&adults[parent], child, 20, CHILD_SLIP, 0.5, &mut rng);
                    }
                }
                // ... and the band talks among itself, levelling out differences.
                for _ in 0..100 {
                    let (i, j) = (
                        rng.random_range(0..band.len()),
                        rng.random_range(0..band.len()),
                    );
                    if i != j {
                        let speaker = band[i].clone();
                        hear(&speaker, &mut band[j], 2, ADULT_SLIP, ACCOMMODATE, &mut rng);
                    }
                }
            }
            let within = understanding(&bands[0][0], &bands[0][1]);
            let between = understanding(&bands[0][0], &bands[1][0]);
            history.push((within, between));
        }
        let last = &history[history.len() - 5..];
        let within = last.iter().map(|h| h.0).sum::<f32>() / 5.0;
        let between = last.iter().map(|h| h.1).sum::<f32>() / 5.0;
        assert!(within > 0.8, "{history:?}");
        assert!(between < 0.65, "{history:?}");
    }
}
