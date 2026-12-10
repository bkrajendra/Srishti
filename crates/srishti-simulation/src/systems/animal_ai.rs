//! Animal instincts: simple ordered rules rather than utility scoring.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{ActivityKind as K, Position, ResourceKind, Species};

use super::{Plan, is_free, sorted};
use crate::components::*;
use crate::rules::*;
use crate::worldgen::random_walkable_near;

#[allow(clippy::type_complexity)]
pub fn decide(
    clock: Res<Clock>,
    terrain: Res<Terrain>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut q: Query<
        (
            Entity,
            &Id,
            &Pos,
            &Animal,
            &Needs,
            Option<&Mother>,
            &mut Activity,
            &mut Loco,
        ),
        Without<Dead>,
    >,
) {
    let tick = clock.tick;
    let limit = u64::from(clock.minutes(super::human_ai::MAX_ACTIVITY_MINUTES));
    let day = clock.is_daylight();
    for e in sorted(q.iter().map(|r| (r.0, r.1))) {
        let Ok((_, _, pos, animal, needs, mother, mut act, mut loco)) = q.get_mut(e) else {
            continue;
        };
        let (pos, n, s) = (pos.0, needs.0, animal.species);
        let rules = species(s);

        // Herbivores flee wolves and people, unless desperate for water or food.
        let desperate = n.thirst > 0.85 || n.hunger > 0.9;
        let threat = if s.is_herbivore() && !desperate {
            index
                .nearest_animal(pos, 6.0, |a| a.kind.is_predator())
                .map(|a| a.pos)
                .or_else(|| {
                    (n.thirst < 0.7 && n.hunger < 0.8)
                        .then(|| index.nearest_human(pos, 2.5, |_| true).map(|h| h.pos))
                        .flatten()
                })
        } else {
            None
        };
        if let Some(t) = threat {
            if act.0.kind == K::Flee {
                continue;
            }
            let (dx, dy) = (pos.x - t.x, pos.y - t.y);
            let len = (dx * dx + dy * dy).sqrt().max(0.01);
            let away = Position::new(pos.x + dx / len * 10.0, pos.y + dy / len * 10.0);
            let goto = if terrain.0.walkable(away.x, away.y) {
                Some(away)
            } else {
                random_walkable_near(&terrain.0, &mut rng.0, pos, 8.0)
            };
            if let Some(g) = goto {
                Plan::new(K::Flee, "startled")
                    .to(g)
                    .apply(tick, &mut act, &mut loco);
                continue;
            }
        }

        let sleepy_time = if rules.sleeps_at_night { !day } else { day };
        if act.0.kind == K::Sleep {
            if !(n.thirst > 0.85 || n.hunger > 0.9 || (n.fatigue <= 0.02 && !sleepy_time)) {
                continue;
            }
        } else if act.0.kind == K::Idle && act.0.timer > 0 {
            if n.thirst < 0.6 && n.hunger < 0.6 {
                continue;
            }
        } else if !is_free(&act) && tick < act.0.since_tick + limit {
            continue;
        }

        let young = clock.age_years(animal.birth_tick) < rules.maturity_years;
        let thirsty = n.thirst > 0.7 || (n.thirst > 0.4 && n.thirst >= n.hunger);
        let plan = if thirsty {
            match index.nearest_water(&terrain.0, pos) {
                Some((w, true)) => Plan::new(K::Drink, "thirsty")
                    .at(w.id, w.pos)
                    .work(clock.minutes(5)),
                Some((w, false)) if rng.0.random_bool(0.5) => {
                    Plan::new(K::Wander, "heading for water").to(w.pos)
                }
                _ => roam(&terrain, &mut rng, pos, 14.0, "searching for water"),
            }
        } else if s == Species::Wolf && n.hunger > 0.6 {
            let prey = index
                .nearest_animal(pos, 20.0, |a| a.kind.is_herbivore())
                .map(|a| (a.id, a.pos))
                .or_else(|| {
                    (n.hunger > 0.95)
                        .then(|| {
                            index
                                .nearest_human(pos, 12.0, |h| {
                                    index.humans_within(h.pos, 4.0).count() == 1
                                })
                                .map(|h| (h.id, h.pos))
                        })
                        .flatten()
                });
            match prey {
                Some((pid, ppos)) => Plan::new(K::Hunt, "hungry").at(pid, ppos),
                None => roam(&terrain, &mut rng, pos, 14.0, "searching for prey"),
            }
        } else if s.is_herbivore() && n.hunger > 0.3 {
            match index.nearest_reachable(&terrain.0, pos, 25.0, |r| {
                r.kind == ResourceKind::Fibre && r.quantity >= 1.0
            }) {
                Some(f) => Plan::new(K::Graze, "hungry")
                    .at(f.id, f.pos)
                    .work(clock.minutes(10)),
                None => roam(&terrain, &mut rng, pos, 12.0, "looking for pasture"),
            }
        } else if sleepy_time && n.fatigue > 0.3 {
            Plan::new(K::Sleep, "resting")
        } else if young
            && let Some(m) = mother.and_then(|m| index.animal(m.0))
            && m.pos.distance(pos) > 4.0
        {
            Plan::new(K::Follow, "stays with its mother").at(m.id, m.pos)
        } else if rng.0.random_bool(0.5) {
            Plan::new(K::Idle, "idle").work(clock.minutes(rng.0.random_range(10..40)))
        } else {
            roam(&terrain, &mut rng, pos, 8.0, "roaming")
        };
        plan.adopt(tick, &mut act, &mut loco);
    }
}

fn roam(terrain: &Terrain, rng: &mut SimRng, pos: Position, radius: f32, why: &str) -> Plan {
    match random_walkable_near(&terrain.0, &mut rng.0, pos, radius) {
        Some(g) => Plan::new(K::Wander, why).to(g),
        None => Plan::new(K::Idle, why).work(10),
    }
}
