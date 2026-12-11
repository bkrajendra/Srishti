//! Animal instincts: simple ordered rules rather than utility scoring.

use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{ActivityKind as K, Position, ResourceKind, Species};

use super::{Plan, is_free, sorted, wander_target};
use crate::components::*;
use crate::rules::*;

#[allow(clippy::type_complexity)]
pub fn decide(
    clock: Res<Clock>,
    terrain: Res<Terrain>,
    nav: Res<Nav>,
    index: Res<Index>,
    recipes: Res<Recipes>,
    mut rng: ResMut<SimRng>,
    mut q: Query<
        (
            Entity,
            &Id,
            &Pos,
            &Animal,
            &Needs,
            Option<&Mother>,
            Option<&Tame>,
            &mut Activity,
            &mut Loco,
        ),
        Without<Dead>,
    >,
) {
    let tick = clock.tick;
    let limit = u64::from(clock.minutes(super::human_ai::MAX_ACTIVITY_MINUTES));
    let day = clock.is_daylight();
    let walled = super::palisades(&index, &recipes.0);
    for e in sorted(q.iter().map(|r| (r.0, r.1))) {
        let Ok((_, me, pos, animal, needs, mother, tame, mut act, mut loco)) = q.get_mut(e) else {
            continue;
        };
        let (pos, n, s) = (pos.0, needs.0, animal.species);
        let rules = species(s);
        let tame = tame.map(|t| t.0).unwrap_or_default();
        // A kept animal's pen, if it still stands.
        let pen = tame
            .pen
            .and_then(|p| index.structures.iter().find(|x| x.id == p))
            .map(|x| (x.id, x.pos));
        let keeper = tame
            .keeper
            .filter(|_| pen.is_none() && tame.level >= FOLLOWS_KEEPER)
            .and_then(|k| index.human(k).copied())
            .and_then(|k| index.mobile_pos(k.id).map(|p| (k.id, p)));

        // Herbivores flee wolves and people, unless desperate for water or food.
        let desperate = n.thirst > 0.85 || n.hunger > 0.9;
        let threat = if s.is_herbivore() && !desperate {
            index
                .nearest_animal(pos, 6.0, |a| a.kind.is_predator())
                .map(|a| a.pos)
                .or_else(|| {
                    (n.thirst < 0.7 && n.hunger < 0.8 && tame.level < UNAFRAID)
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
                wander_target(&terrain.0, &nav.0, &mut rng.0, pos, 8.0)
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
            // A wolf that has just missed or been driven off rests before trying again,
            // however hungry (M5f; before, it pounced again at once).
            let resting = s.is_predator() && act.0.reason == WOLF_RESTS;
            if (n.thirst < 0.6 && n.hunger < 0.6) || (resting && n.thirst < 0.85) {
                continue;
            }
        } else if !is_free(&act) && tick < act.0.since_tick + limit {
            continue;
        }

        let young = clock.age_years(animal.birth_tick) < rules.maturity_years;
        let thirsty = n.thirst > 0.7 || (n.thirst > 0.4 && n.thirst >= n.hunger);
        let plan = if thirsty {
            match index.nearest_water(&nav.0, pos) {
                Some(w) => Plan::new(K::Drink, "thirsty")
                    .at(w.id, w.pos)
                    .work(clock.minutes(5)),
                None => roam(&terrain, &nav, &mut rng, pos, 14.0, "searching for water"),
            }
        } else if s == Species::Wolf && n.hunger > 0.7 {
            let prey = index
                .nearest_animal(pos, 20.0, |a| a.kind.is_herbivore())
                .map(|a| (a.id, a.pos))
                .or_else(|| {
                    (n.hunger > 0.95)
                        .then(|| {
                            index
                                .nearest_human(pos, 12.0, |h| {
                                    index.humans_within(h.pos, 4.0).count() == 1
                                        && !walled.iter().any(|(g, r)| g.distance(h.pos) <= *r)
                                })
                                .map(|h| (h.id, h.pos))
                        })
                        .flatten()
                });
            match prey {
                Some((pid, ppos)) => Plan::new(K::Hunt, "hungry").at(pid, ppos),
                None => roam(&terrain, &nav, &mut rng, pos, 14.0, "searching for prey"),
            }
        } else if s.is_herbivore() && n.hunger > 0.3 {
            // Grass first; when it is grazed bare or it is winter, browse twigs and bark.
            let grass = index.nearest_reachable(&nav.0, pos, 25.0, |r| {
                r.kind == ResourceKind::Fibre && r.quantity >= 1.0
            });
            let browse = || {
                index.nearest_reachable(&nav.0, pos, 25.0, |r| {
                    r.kind == ResourceKind::Wood && r.quantity >= 1.0
                })
            };
            match grass
                .map(|f| (f, "hungry"))
                .or_else(|| browse().map(|w| (w, "browsing")))
            {
                Some((f, why)) => Plan::new(K::Graze, why)
                    .at(f.id, f.pos)
                    .work(clock.minutes(10)),
                None => roam(&terrain, &nav, &mut rng, pos, 12.0, "looking for pasture"),
            }
        } else if sleepy_time && n.fatigue > 0.3 {
            Plan::new(K::Sleep, "resting")
        } else if let Some((_, pp)) = pen
            && pp.distance(pos) > PEN_RANGE
        {
            Plan::new(K::Wander, "going back to its pen").to(pp)
        } else if pen.is_some() {
            Plan::new(K::Idle, "in its pen").work(clock.minutes(rng.0.random_range(20..60)))
        } else if let Some((kid, kp)) = keeper
            && kp.distance(pos) > 4.0
        {
            Plan::new(K::Follow, "follows the person who feeds it").at(kid, kp)
        } else if young
            && let Some(m) = mother.and_then(|m| index.animal(m.0))
            && m.pos.distance(pos) > 4.0
        {
            Plan::new(K::Follow, "stays with its mother").at(m.id, m.pos)
        } else if s != Species::Rabbit
            && let Some(o) = index.nearest_animal(pos, 30.0, |a| a.kind == s && a.id != me.0)
            && o.pos.distance(pos) > 6.0
            && nav.0.reachable(pos, o.pos)
        {
            // Deer and boar keep to herds, wolves to packs.
            let why = if s.is_predator() {
                "keeps with its pack"
            } else {
                "keeps with its herd"
            };
            Plan::new(K::Wander, why).to(o.pos)
        } else if rng.0.random_bool(0.5) {
            Plan::new(K::Idle, "idle").work(clock.minutes(rng.0.random_range(10..40)))
        } else {
            roam(&terrain, &nav, &mut rng, pos, 8.0, "roaming")
        };
        plan.adopt(tick, &mut act, &mut loco);
    }
}

fn roam(
    terrain: &Terrain,
    nav: &Nav,
    rng: &mut SimRng,
    pos: Position,
    radius: f32,
    why: &str,
) -> Plan {
    match wander_target(&terrain.0, &nav.0, &mut rng.0, pos, radius) {
        Some(g) => Plan::new(K::Wander, why).to(g),
        None => Plan::new(K::Idle, why).work(10),
    }
}
