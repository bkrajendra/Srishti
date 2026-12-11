//! Effects of crafting, building and learning. Outcomes are decided here by the engine from
//! recipe data, circumstances and skill; agents only choose what to try.

use rand::RngExt;
use rand_chacha::ChaCha8Rng;
use srishti_domain::{
    Condition, EntityId, EventKind, Inventory, Knowledge, KnowledgeState, Position, ResourceKind,
};

use crate::components::{Discoveries, EventLog, Index, Mind, Skills};
use crate::recipes::{Book, Recipe};

/// Materials gathered from the land (as opposed to crafted items).
pub fn is_raw(kind: ResourceKind) -> bool {
    matches!(
        kind,
        ResourceKind::Wood
            | ResourceKind::Stone
            | ResourceKind::Clay
            | ResourceKind::Fibre
            | ResourceKind::Ore
    )
}

pub fn water_near(index: &Index, pos: Position) -> bool {
    index
        .resources
        .iter()
        .any(|r| r.kind == ResourceKind::Water && r.pos.distance(pos) <= 4.0)
}

/// Holding the materials for a recipe one does not know may make a person wonder about it;
/// the curious are more likely to.
pub fn wonder(
    mind: &mut Mind,
    inv: &Inventory,
    book: &Book,
    curiosity: f32,
    tick: u64,
    rng: &mut ChaCha8Rng,
) {
    for r in &book.0 {
        if r.idea.is_some() || mind.0.contains_key(&r.id) {
            continue;
        }
        let ready = r
            .requires
            .iter()
            .all(|q| mind.0.get(q).is_some_and(Knowledge::proven));
        if ready
            && r.inputs.keys().all(|k| inv.count(*k) > 0)
            && rng.random_bool(f64::from((0.1 + 0.3 * curiosity) * r.wonder))
        {
            mind.0.insert(
                r.id.clone(),
                Knowledge::new(KnowledgeState::Hypothesised, tick),
            );
        }
    }
}

/// A special observation (a recipe's `idea`) may spark that recipe's idea, once the person
/// has proven what it requires.
pub fn notice(
    mind: &mut Mind,
    book: &Book,
    observation: &str,
    chance: f64,
    tick: u64,
    rng: &mut ChaCha8Rng,
) {
    for r in &book.0 {
        if r.idea.as_deref() != Some(observation) || mind.0.contains_key(&r.id) {
            continue;
        }
        let ready = r
            .requires
            .iter()
            .all(|q| mind.0.get(q).is_some_and(Knowledge::proven));
        if ready && rng.random_bool(chance.clamp(0.0, 1.0)) {
            mind.0.insert(
                r.id.clone(),
                Knowledge::new(KnowledgeState::Hypothesised, tick),
            );
        }
    }
}

/// Materials worth trying together in a deliberate experiment (M5h): raw materials and the
/// simpler made things. Food, water and tools are kept out; nobody smashes their axe to see
/// what happens.
pub const RESEARCH_KINDS: [ResourceKind; 9] = [
    ResourceKind::Wood,
    ResourceKind::Stone,
    ResourceKind::Clay,
    ResourceKind::Fibre,
    ResourceKind::Ore,
    ResourceKind::Brick,
    ResourceKind::Cord,
    ResourceKind::Copper,
    ResourceKind::Wheel,
];

/// A note's key for two materials tried together, in a fixed order.
pub fn pair_key(a: ResourceKind, b: ResourceKind) -> String {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    format!("{}+{}", kind_name(a), kind_name(b))
}

/// The two materials named by a note's key.
pub fn parse_pair(key: &str) -> Option<[ResourceKind; 2]> {
    let (a, b) = key.split_once('+')?;
    Some([kind_from(a)?, kind_from(b)?])
}

fn kind_name(k: ResourceKind) -> String {
    serde_json::to_value(k)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn kind_from(s: &str) -> Option<ResourceKind> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

/// What trying two materials together suggests (M5h): the first craft this person has not
/// thought of, whose prerequisites they have proven, that uses both. Special observations
/// (`idea` recipes) and buildings are not found this way.
pub fn insight<'a>(book: &'a Book, mind: &Mind, pair: [ResourceKind; 2]) -> Option<&'a Recipe> {
    book.0.iter().find(|r| {
        r.structure.is_none()
            && r.idea.is_none()
            && !mind.0.contains_key(&r.id)
            && r.requires
                .iter()
                .all(|q| mind.0.get(q).is_some_and(Knowledge::proven))
            && pair.iter().all(|k| r.inputs.contains_key(k))
    })
}

/// Circumstances at the moment of an attempt.
pub struct Circumstances {
    pub near_water: bool,
    pub daylight: bool,
    pub tool: bool,
    pub at_kiln: bool,
}

impl Circumstances {
    pub fn meet(&self, conditions: &[Condition]) -> bool {
        conditions.iter().all(|c| match c {
            Condition::NearWater => self.near_water,
            Condition::Daylight => self.daylight,
            Condition::Tool => self.tool,
            Condition::AtKiln => self.at_kiln,
        })
    }
}

/// Holding something that cuts or shapes: a stone tool or an axe.
pub fn has_tool(inv: &Inventory) -> bool {
    inv.count(ResourceKind::StoneTool) > 0 || axe(inv).is_some()
}

/// The axe a person would use: copper if they have one (it lasts longer), else stone.
pub fn axe(inv: &Inventory) -> Option<ResourceKind> {
    [ResourceKind::CopperAxe, ResourceKind::StoneAxe]
        .into_iter()
        .find(|k| inv.count(*k) > 0)
}

/// Wear on whichever axe is in use (M5h: copper wears more slowly).
pub fn wear_axe(inv: &mut Inventory, rng: &mut ChaCha8Rng) -> bool {
    use crate::rules::{AXE_BREAK_CHANCE, COPPER_AXE_BREAK_CHANCE};
    match axe(inv) {
        Some(ResourceKind::CopperAxe) => {
            wear(inv, ResourceKind::CopperAxe, COPPER_AXE_BREAK_CHANCE, rng)
        }
        Some(k) => wear(inv, k, AXE_BREAK_CHANCE, rng),
        None => false,
    }
}

/// How much a person can carry: a cart, pulled by an adult, takes a load of its own (M5h).
pub fn carry_capacity(adult: bool, inv: &Inventory) -> u32 {
    use crate::rules::{ADULT_CAPACITY, CART_CAPACITY, CHILD_CAPACITY};
    if !adult {
        CHILD_CAPACITY
    } else if inv.count(ResourceKind::Cart) > 0 {
        ADULT_CAPACITY + CART_CAPACITY
    } else {
        ADULT_CAPACITY
    }
}

/// A finished production area of `skill` within reach of `pos`, if any.
pub fn workshop_at<'a>(
    index: &'a Index,
    book: &Book,
    skill: srishti_domain::Skill,
    pos: Position,
    range: f32,
) -> Option<&'a crate::components::SeenStructure> {
    index
        .structures
        .iter()
        .filter(|s| s.complete && s.pos.distance(pos) <= range)
        .filter(|s| {
            book.get(&s.kind)
                .and_then(|r| r.structure.as_ref())
                .is_some_and(|x| x.workshop == Some(skill))
        })
        .min_by(|a, b| {
            a.pos
                .distance(pos)
                .total_cmp(&b.pos.distance(pos))
                .then(a.id.cmp(&b.id))
        })
}

/// A finished kiln within reach of `pos`.
pub fn kiln_near(index: &Index, pos: Position, range: f32) -> bool {
    index
        .structures
        .iter()
        .any(|s| s.complete && s.kind == "kiln" && s.pos.distance(pos) <= range)
}

/// A tool wears with each use and may break.
pub fn wear(inv: &mut Inventory, kind: ResourceKind, chance: f64, rng: &mut ChaCha8Rng) -> bool {
    if inv.count(kind) > 0 && rng.random_bool(chance) {
        inv.take(kind, 1);
        true
    } else {
        false
    }
}

/// Record one attempt in a person's knowledge and skill. Returns true when this was their
/// first success (a discovery for them).
#[allow(clippy::too_many_arguments)]
pub fn record_attempt(
    mind: &mut Mind,
    skills: &mut Skills,
    recipe: &Recipe,
    success: bool,
    tick: u64,
    who: (EntityId, &str),
    discoveries: &mut Discoveries,
    log: &mut EventLog,
) -> bool {
    let k = mind
        .0
        .entry(recipe.id.clone())
        .or_insert_with(|| Knowledge::new(KnowledgeState::Hypothesised, tick));
    k.attempts += 1;
    let skill = skills.0.get_mut(recipe.skill);
    if !success {
        *skill = (*skill + 0.01 * (1.0 - *skill)).min(1.0);
        return false;
    }
    *skill = (*skill + 0.05 * (1.0 - *skill)).min(1.0);
    k.successes += 1;
    // Success reveals how it is really done.
    k.conditions = recipe.conditions.clone();
    let first = k.state < KnowledgeState::Discovered;
    let state = if k.successes >= 10 && *skill >= 0.7 {
        KnowledgeState::Mastered
    } else if k.successes >= 3 {
        KnowledgeState::Reproduced
    } else {
        KnowledgeState::Discovered
    };
    if state > k.state {
        k.state = state;
        k.since_tick = tick;
    }
    if first {
        let first_in_world = discoveries.0.insert(recipe.id.clone());
        log.record(
            tick,
            EventKind::Discovered {
                entity: who.0,
                name: who.1.to_string(),
                recipe: recipe.id.clone(),
                first_in_world,
            },
        );
    }
    first
}

/// Seeing someone succeed: the watcher may start to wonder, and picks up some of the method.
pub fn observe(mind: &mut Mind, recipe: &Recipe, tick: u64, rng: &mut ChaCha8Rng) {
    if mind.0.contains_key(&recipe.id) {
        return;
    }
    let mut k = Knowledge::new(KnowledgeState::Hypothesised, tick);
    k.conditions = recipe
        .conditions
        .iter()
        .copied()
        .filter(|_| rng.random_bool(0.5))
        .collect();
    mind.0.insert(recipe.id.clone(), k);
}

/// One teaching opportunity while two people spend time together. The teacher passes on what
/// they believe; a learner may miss part of it. Returns the recipe and whether it was faithful.
/// `boost` scales willingness (reputation, a teaching goal).
pub fn teach(
    teacher: &Mind,
    teacher_id: EntityId,
    teacher_empathy: f32,
    boost: f32,
    learner: &mut Mind,
    learner_curiosity: f32,
    tick: u64,
    rng: &mut ChaCha8Rng,
) -> Option<(String, bool)> {
    let (id, k) = teacher.0.iter().find(|(id, k)| {
        k.state >= KnowledgeState::Reproduced
            && learner
                .0
                .get(*id)
                .is_none_or(|l| l.state < KnowledgeState::Taught)
    })?;
    let p = 0.25 * (0.5 + teacher_empathy) * (0.5 + learner_curiosity) * boost;
    if !rng.random_bool(f64::from(p.min(0.9))) {
        return None;
    }
    let mut conditions = k.conditions.clone();
    let faithful = conditions.is_empty() || rng.random_bool(0.75);
    if !faithful {
        let drop = rng.random_range(0..conditions.len());
        conditions.remove(drop);
    }
    let entry = learner
        .0
        .entry(id.clone())
        .or_insert_with(|| Knowledge::new(KnowledgeState::Taught, tick));
    entry.state = entry.state.max(KnowledgeState::Taught);
    entry.conditions = conditions;
    entry.taught_by = Some(teacher_id);
    entry.since_tick = tick;
    Some((id.clone(), faithful))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn success_reveals_conditions_and_progresses_state() {
        let book = Book::load();
        let brick = book.get("brick").unwrap();
        let mut mind = Mind::default();
        let mut skills = Skills::default();
        let mut disc = Discoveries::default();
        let mut log = EventLog::default();
        assert!(!record_attempt(
            &mut mind,
            &mut skills,
            brick,
            false,
            1,
            (EntityId(1), "A"),
            &mut disc,
            &mut log
        ));
        assert!(
            mind.0["brick"].conditions.is_empty(),
            "failure teaches nothing about conditions"
        );
        assert!(record_attempt(
            &mut mind,
            &mut skills,
            brick,
            true,
            2,
            (EntityId(1), "A"),
            &mut disc,
            &mut log
        ));
        assert_eq!(mind.0["brick"].state, KnowledgeState::Discovered);
        assert_eq!(mind.0["brick"].conditions, brick.conditions);
        for t in 3..5 {
            record_attempt(
                &mut mind,
                &mut skills,
                brick,
                true,
                t,
                (EntityId(1), "A"),
                &mut disc,
                &mut log,
            );
        }
        assert_eq!(mind.0["brick"].state, KnowledgeState::Reproduced);
        assert!(skills.0.brickmaking > 0.1);
        assert_eq!(
            log.pending.len(),
            1,
            "only the first success is a discovery event"
        );
    }

    #[test]
    fn tools_wear_out_at_their_own_rate() {
        use crate::rules::{AXE_BREAK_CHANCE, TOOL_BREAK_CHANCE};
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        // Average uses before a tool breaks, over many tools.
        let mut life = |kind: ResourceKind, chance: f64| {
            let mut uses = 0u32;
            for _ in 0..400 {
                let mut inv = Inventory::default();
                inv.add(kind, 1, 10);
                loop {
                    uses += 1;
                    if wear(&mut inv, kind, chance, &mut rng) {
                        assert_eq!(inv.count(kind), 0);
                        break;
                    }
                }
            }
            uses as f64 / 400.0
        };
        let axe = life(ResourceKind::StoneAxe, AXE_BREAK_CHANCE);
        let tool = life(ResourceKind::StoneTool, TOOL_BREAK_CHANCE);
        assert!((50.0..85.0).contains(&axe), "axe lasts {axe} uses");
        assert!((25.0..42.0).contains(&tool), "stone tool lasts {tool} uses");
        // Nothing to wear without the tool.
        let mut empty = Inventory::default();
        assert!(!wear(&mut empty, ResourceKind::StoneAxe, 1.0, &mut rng));
    }

    #[test]
    fn teaching_needs_reproduced_knowledge() {
        let book = Book::load();
        let brick = book.get("brick").unwrap();
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut teacher = Mind::default();
        let mut learner = Mind::default();
        let mut k = Knowledge::new(KnowledgeState::Discovered, 0);
        k.conditions = brick.conditions.clone();
        teacher.0.insert("brick".into(), k);
        for _ in 0..50 {
            assert!(
                teach(
                    &teacher,
                    EntityId(9),
                    1.0,
                    1.0,
                    &mut learner,
                    1.0,
                    0,
                    &mut rng
                )
                .is_none()
            );
        }
        teacher.0.get_mut("brick").unwrap().state = KnowledgeState::Reproduced;
        let taught = (0..50).find_map(|_| {
            teach(
                &teacher,
                EntityId(9),
                1.0,
                1.0,
                &mut learner,
                1.0,
                0,
                &mut rng,
            )
        });
        assert!(taught.is_some());
        assert_eq!(learner.0["brick"].state, KnowledgeState::Taught);
    }
}
