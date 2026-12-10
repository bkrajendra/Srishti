//! Options for making things: gathering materials, crafting, experimenting and building.
//! Fed into the human utility AI alongside survival and social options. Scores are scaled by
//! `leisure`, so making things never outranks pressing hunger or thirst.

use srishti_domain::{
    ActivityKind as K, Condition, Inventory, KnowledgeState, Personality, Position, ResourceKind,
};

use super::Plan;
use super::craft::{is_raw, water_near};
use crate::components::{Clock, Index, Mind, Nav};
use crate::recipes::{Book, Recipe};

/// Carrying room kept for food when collecting materials, less any food already carried.
pub const FOOD_ROOM: u32 = 4;

pub fn material_room(inv: &Inventory, capacity: u32) -> u32 {
    let food = inv.count(ResourceKind::Berries) + inv.count(ResourceKind::Meat) * 2;
    capacity
        .saturating_sub(FOOD_ROOM.saturating_sub(food))
        .saturating_sub(inv.load())
}
const SITE_RANGE: f32 = 30.0;
const GATHER_RANGE: f32 = 60.0;

pub struct Ctx<'a> {
    pub me: srishti_domain::EntityId,
    pub clock: &'a Clock,
    pub index: &'a Index,
    pub nav: &'a Nav,
    pub book: &'a Book,
    pub pos: Position,
    pub inv: &'a Inventory,
    pub mind: &'a Mind,
    pub personality: Personality,
    pub capacity: u32,
    pub leisure: f32,
    /// Where the band gathers: new buildings go here.
    pub anchor: Position,
    /// People within 35 tiles, including this person.
    pub band: usize,
    pub goal: Option<srishti_domain::GoalKind>,
}

impl Ctx<'_> {
    fn room_for(&self, kind: ResourceKind) -> bool {
        Inventory::weight(kind) <= material_room(self.inv, self.capacity)
    }

    fn knows(&self, id: &str) -> Option<&srishti_domain::Knowledge> {
        self.mind.0.get(id)
    }

    /// Go and collect `kind`, on behalf of `purpose` (a recipe id).
    fn gather(&self, kind: ResourceKind, purpose: &str, why: &str) -> Option<Plan> {
        if !self.room_for(kind) {
            return None;
        }
        let r = self
            .index
            .nearest_reachable(&self.nav.0, self.pos, GATHER_RANGE, |r| {
                r.kind == kind && r.quantity >= 1.0
            })?;
        Some(
            Plan::new(K::Gather, format!("collecting {} {why}", name(kind)))
                .at(r.id, r.pos)
                .work(self.clock.minutes(30))
                .recipe(purpose),
        )
    }

    /// The next step towards making one batch of a craft recipe: gather or make a missing
    /// input, move to where the person believes it must be done, or start work.
    fn craft_step(&self, recipe: &Recipe, depth: u8) -> Option<Plan> {
        if recipe.structure.is_some() || depth > 2 {
            return None;
        }
        for (kind, n) in &recipe.inputs {
            if self.inv.count(*kind) >= *n {
                continue;
            }
            if is_raw(*kind) {
                return self.gather(
                    *kind,
                    &recipe.id,
                    &format!("for {}", recipe.name.to_lowercase()),
                );
            }
            let maker = self
                .book
                .0
                .iter()
                .find(|r| r.output.contains_key(kind) && self.knows(&r.id).is_some())?;
            return self.craft_step(maker, depth + 1);
        }
        let believed: &[Condition] = self.knows(&recipe.id).map_or(&[], |k| &k.conditions);
        if believed.contains(&Condition::Daylight) && !self.clock.is_daylight() {
            return None;
        }
        let what = recipe.name.to_lowercase();
        let mut plan = Plan::new(K::Craft, format!("making a {what}"))
            .work(self.clock.minutes(recipe.work_minutes))
            .recipe(&recipe.id);
        if believed.contains(&Condition::NearWater) && !water_near(self.index, self.pos) {
            let w = self.index.nearest_water(&self.nav.0, self.pos)?;
            plan = plan.to(w.pos);
            plan.reason = format!("taking clay to the water to make a {what}");
        }
        Some(plan)
    }
}

pub fn name(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Water => "water",
        ResourceKind::Berries => "berries",
        ResourceKind::Wood => "wood",
        ResourceKind::Stone => "stone",
        ResourceKind::Clay => "clay",
        ResourceKind::Fibre => "fibre",
        ResourceKind::Meat => "meat",
        ResourceKind::Brick => "bricks",
        ResourceKind::StoneTool => "a stone tool",
    }
}

/// Every making option worth considering now, with its score.
pub fn options(c: &Ctx, out: &mut Vec<(f32, Plan)>) {
    let p = c.personality;
    let l = c.leisure;

    // (a) Help with a building site nearby.
    let site = c.index.structure_near(c.pos, SITE_RANGE, |s| {
        s.wants_work() && c.nav.0.reachable(c.pos, s.pos)
    });
    if let Some(s) = site {
        let score = (0.4 + 0.2 * p.empathy) * l;
        let label = c
            .book
            .get(&s.kind)
            .map_or("building".to_string(), |r| r.name.to_lowercase());
        let carrying = s.missing.iter().find(|(k, _)| c.inv.count(*k) > 0);
        let plan = if let Some((k, _)) = carrying {
            Some(
                Plan::new(K::Build, format!("bringing {} to the {label}", name(*k)))
                    .at(s.id, s.pos)
                    .recipe(&s.kind),
            )
        } else if s.missing.is_empty() {
            Some(
                Plan::new(K::Build, format!("building the {label}"))
                    .at(s.id, s.pos)
                    .work(c.clock.minutes(60))
                    .recipe(&s.kind),
            )
        } else {
            s.missing.iter().find_map(|(k, _)| {
                if is_raw(*k) || *k == ResourceKind::Berries {
                    c.gather(*k, &s.kind, &format!("for the {label}"))
                } else {
                    c.book
                        .0
                        .iter()
                        .find(|r| {
                            r.output.contains_key(k)
                                && c.knows(&r.id)
                                    .is_some_and(|x| x.state >= KnowledgeState::Discovered)
                        })
                        .and_then(|r| c.craft_step(r, 0))
                }
            })
        };
        if let Some(plan) = plan {
            out.push((score, plan));
        }
    }

    // (b) Found a new building where the band lives, if shelter is short.
    if site.is_none() {
        let sheltered: u32 = c
            .index
            .structures
            .iter()
            .filter(|s| s.pos.distance(c.pos) <= 35.0)
            .filter_map(|s| {
                c.book
                    .get(&s.kind)
                    .and_then(|r| r.structure.as_ref())
                    .map(|x| x.capacity)
            })
            .sum();
        if (sheltered as usize) < c.band {
            // The best kind of building this person has in mind.
            let kind = c
                .book
                .0
                .iter()
                .rev()
                .find(|r| {
                    r.structure.as_ref().is_some_and(|x| x.capacity > 0) && c.knows(&r.id).is_some()
                })
                .filter(|r| {
                    // A hut replaces lean-tos but is only worth founding once bricks are proven.
                    r.requires
                        .iter()
                        .all(|q| c.knows(q).is_some_and(|k| k.proven()))
                });
            if let Some(r) = kind {
                // Spread buildings around the band's centre on a spiral.
                let n = c
                    .index
                    .structures
                    .iter()
                    .filter(|s| s.pos.distance(c.anchor) <= 20.0)
                    .count() as f32;
                let (a, rad) = (n * 2.4, 2.5 + n * 0.8);
                let spot = Position::new(c.anchor.x + a.cos() * rad, c.anchor.y + a.sin() * rad);
                let plan = Plan::new(K::Build, format!("starting a {}", r.name.to_lowercase()))
                    .to(spot)
                    .recipe(&r.id);
                out.push(((0.3 + 0.3 * p.curiosity) * l, plan));
            }
        }
    }

    // (b2) A common store where people already live under roofs and none is near.
    if site.is_none()
        && let Some(r) = c.book.get("store_pit")
        && c.knows(&r.id).is_some()
        && r.requires
            .iter()
            .all(|q| c.knows(q).is_some_and(|k| k.proven()))
    {
        let roofs = c
            .index
            .structures
            .iter()
            .filter(|s| s.shelters() && s.pos.distance(c.anchor) <= 20.0)
            .count();
        let has_store = c.index.structures.iter().any(|s| {
            s.store_capacity > 0
                && (s.pos.distance(c.anchor) <= 30.0
                    || s.pos.distance(c.pos) <= crate::rules::STORE_RANGE)
        });
        if roofs >= 2 && !has_store {
            let n = c
                .index
                .structures
                .iter()
                .filter(|s| s.pos.distance(c.anchor) <= 20.0)
                .count() as f32;
            let (a, rad) = (n * 2.4, 2.5 + n * 0.8);
            let spot = Position::new(c.anchor.x + a.cos() * rad, c.anchor.y + a.sin() * rad);
            let plan = Plan::new(K::Build, "starting a storage pit for everyone")
                .to(spot)
                .recipe(&r.id);
            out.push(((0.25 + 0.3 * p.patience) * l, plan));
        }
    }

    // (b3) Fields: pick the ripe ones, weed the rest, and plant one where people live.
    farm(c, site.is_some(), out);
    herd(c, site.is_some(), out);

    // (c) Keep a stone tool to hand once the craft is known.
    if c.inv.count(ResourceKind::StoneTool) == 0
        && let Some(r) = c.book.get("stone_tool")
        && c.knows(&r.id)
            .is_some_and(|k| k.state >= KnowledgeState::Discovered)
        && let Some(plan) = c.craft_step(r, 0)
    {
        out.push(((0.15 + 0.2 * p.curiosity) * l, plan));
    }

    // (c2) Someone set on mastering a craft keeps a spare tool to give away.
    if c.goal == Some(srishti_domain::GoalKind::MasterCraft)
        && c.inv.count(ResourceKind::StoneTool) < 2
        && let Some(r) = c.book.get("stone_tool")
        && c.knows(&r.id).is_some_and(|k| k.proven())
        && let Some(plan) = c.craft_step(r, 0)
    {
        out.push(((0.15 + 0.25 * p.patience) * l, plan));
    }

    // (d) Experiment with crafts that are only an idea or were taught but never done.
    for r in c.book.0.iter().filter(|r| r.structure.is_none()) {
        if c.knows(&r.id)
            .is_some_and(|k| k.state < KnowledgeState::Discovered)
            && let Some(plan) = c.craft_step(r, 0)
        {
            out.push(((0.2 + 0.35 * p.curiosity) * l, plan));
            break;
        }
    }

    // (e) Curiosity: pick up a material that might combine with what is already carried.
    {
        let idea = c.book.0.iter().find(|r| {
            c.knows(&r.id).is_none()
                && r.requires
                    .iter()
                    .all(|q| c.knows(q).is_some_and(|k| k.proven()))
        });
        if let Some(r) = idea
            && let Some(kind) = r
                .inputs
                .keys()
                .find(|k| is_raw(**k) && c.inv.count(**k) == 0)
            && let Some(plan) = c.gather(*kind, &r.id, "out of curiosity")
        {
            out.push(((0.05 + 0.25 * p.curiosity) * l, plan));
        }
    }
}

/// Options around planted fields (M5a).
fn farm(c: &Ctx, busy_site: bool, out: &mut Vec<(f32, Plan)>) {
    use crate::rules::{FIELD_TEND_EVERY_DAYS, FIELD_WATER_RANGE};
    let p = c.personality;
    let l = c.leisure;
    let tick = c.clock.tick;
    let day = u64::from(c.clock.ticks_per_day);
    let reach = |s: &&crate::components::SeenStructure| {
        s.pos.distance(c.pos) <= SITE_RANGE && c.nav.0.reachable(c.pos, s.pos)
    };
    let nearest = |pred: &dyn Fn(&srishti_domain::Crop) -> bool| {
        c.index
            .structures
            .iter()
            .filter(|s| s.crop.as_ref().is_some_and(pred))
            .filter(reach)
            .min_by(|a, b| {
                a.pos
                    .distance(c.pos)
                    .total_cmp(&b.pos.distance(c.pos))
                    .then(a.id.cmp(&b.id))
            })
    };

    // Anyone picks a ripe field when there is room to carry berries.
    if c.room_for(ResourceKind::Berries)
        && let Some(f) = nearest(&|k| k.ripe > 0)
    {
        let plan = Plan::new(K::Harvest, "picking a ripe field")
            .at(f.id, f.pos)
            .work(c.clock.minutes(45));
        out.push(((0.35 + 0.25 * p.patience) * l, plan));
    }

    let Some(k) = c.knows("field") else {
        return;
    };
    // Those who know about planting keep the weeds down.
    if let Some(f) = nearest(&|k| {
        k.ripe == 0 && tick.saturating_sub(k.tended_tick) >= FIELD_TEND_EVERY_DAYS * day
    }) {
        let plan = Plan::new(K::Tend, "weeding and watering the field")
            .at(f.id, f.pos)
            .work(c.clock.minutes(60));
        out.push(((0.22 + 0.3 * p.patience) * l, plan));
    }

    // Plant a field near where people live: one to begin with, more as the band grows. With
    // only the idea, this is the experiment.
    let Some(r) = c.book.get("field") else {
        return;
    };
    if busy_site
        || !r
            .requires
            .iter()
            .all(|q| c.knows(q).is_some_and(|k| k.proven()))
    {
        return;
    }
    let near_home = |s: &crate::components::SeenStructure| s.pos.distance(c.anchor) <= 25.0;
    let roofs = c
        .index
        .structures
        .iter()
        .filter(|s| s.shelters() && near_home(s))
        .count();
    // Fields anywhere this band would work them, finished or not.
    let fields = c
        .index
        .structures
        .iter()
        .filter(|s| s.kind == r.id && (near_home(s) || s.pos.distance(c.pos) <= SITE_RANGE + 5.0))
        .count();
    if roofs == 0 || fields > c.band / 8 {
        return;
    }
    // Beside water if there is some near home, otherwise on the edge of the homes.
    let spot = c
        .index
        .resources
        .iter()
        .filter(|w| w.kind == ResourceKind::Water && w.pos.distance(c.anchor) <= 20.0)
        .min_by(|a, b| {
            a.pos
                .distance(c.anchor)
                .total_cmp(&b.pos.distance(c.anchor))
                .then(a.id.cmp(&b.id))
        })
        .map(|w| {
            let (dx, dy) = (c.anchor.x - w.pos.x, c.anchor.y - w.pos.y);
            let d = (dx * dx + dy * dy).sqrt().max(1e-3);
            let step = (FIELD_WATER_RANGE * 0.5).min(d);
            Position::new(w.pos.x + dx / d * step, w.pos.y + dy / d * step)
        })
        .unwrap_or_else(|| {
            let n = (fields + 3) as f32;
            Position::new(
                c.anchor.x + (n * 2.4).cos() * 6.0,
                c.anchor.y + (n * 2.4).sin() * 6.0,
            )
        });
    let reason = if k.state < KnowledgeState::Discovered {
        "trying to grow berries from seed"
    } else {
        "planting a field"
    };
    let plan = Plan::new(K::Build, reason).to(spot).recipe(&r.id);
    out.push(((0.18 + 0.3 * p.curiosity) * l, plan));
}

/// Options around keeping animals (M5a): hand-feed a young herbivore until it is tame, and
/// build a pen for the tame ones.
fn herd(c: &Ctx, busy_site: bool, out: &mut Vec<(f32, Plan)>) {
    let Some(r) = c.book.get("pen") else {
        return;
    };
    if c.knows(&r.id).is_none() {
        return;
    }
    let p = c.personality;
    let l = c.leisure;
    let me = c.me;
    // Hand-feed a young deer or boar that nobody keeps yet, with berries to spare.
    if c.inv.count(ResourceKind::Berries) >= 2 {
        let calf = c
            .index
            .animals
            .iter()
            .filter(|a| {
                matches!(
                    a.kind,
                    srishti_domain::Species::Deer | srishti_domain::Species::Boar
                )
            })
            .filter(|a| a.pos.distance(c.pos) <= 20.0 && c.nav.0.reachable(c.pos, a.pos))
            .filter(|a| {
                c.index.animal_info.get(&a.id).is_some_and(|i| {
                    let t = i.tame.unwrap_or_default();
                    t.level < 1.0
                        && t.pen.is_none()
                        && t.keeper.is_none_or(|k| k == me)
                        && c.clock.age_years(i.birth_tick)
                            < crate::rules::species(a.kind).maturity_years
                })
            })
            .min_by(|a, b| {
                a.pos
                    .distance(c.pos)
                    .total_cmp(&b.pos.distance(c.pos))
                    .then(a.id.cmp(&b.id))
            });
        if let Some(a) = calf {
            let plan = Plan::new(
                K::Tame,
                format!(
                    "feeding a young {} by hand",
                    format!("{:?}", a.kind).to_lowercase()
                ),
            )
            .at(a.id, a.pos)
            .work(c.clock.minutes(20));
            out.push(((0.15 + 0.3 * p.empathy) * l, plan));
        }
    }
    // Build a pen once there is an animal to keep and nowhere with room for it.
    if busy_site
        || !r
            .requires
            .iter()
            .all(|q| c.knows(q).is_some_and(|k| k.proven()))
    {
        return;
    }
    // Tame animals near home with nowhere to live.
    let waiting = c
        .index
        .animals
        .iter()
        .filter(|a| a.pos.distance(c.anchor) <= 30.0)
        .filter_map(|a| c.index.animal_info.get(&a.id))
        .filter(|i| i.tame.is_some_and(|t| t.pen.is_none() && t.level >= 1.0))
        .count();
    let pens: Vec<_> = c
        .index
        .structures
        .iter()
        .filter(|s| s.kind == r.id && s.pos.distance(c.anchor) <= 30.0)
        .collect();
    let room: u32 = pens
        .iter()
        .map(|s| s.pen_capacity.max(1).saturating_sub(s.penned))
        .sum();
    // One pen to begin with, and one more for every 10 people about.
    if waiting == 0 || room as usize >= waiting || pens.len() > c.band / 10 {
        return;
    }
    let n = c
        .index
        .structures
        .iter()
        .filter(|s| s.pos.distance(c.anchor) <= 20.0)
        .count() as f32;
    let (a, rad) = (n * 2.4 + 1.2, 7.0 + n * 0.3);
    let spot = Position::new(c.anchor.x + a.cos() * rad, c.anchor.y + a.sin() * rad);
    let plan = Plan::new(K::Build, "starting a pen for the tame animals")
        .to(spot)
        .recipe(&r.id);
    out.push(((0.2 + 0.3 * p.patience) * l, plan));
}
