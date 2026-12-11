//! Fixed-step systems, in schedule order (see `crate::build_schedule` and
//! `docs/simulation-model.md`). Any system that consumes randomness iterates entities in
//! ascending [`crate::components::Id`] order so results never depend on ECS storage layout.

pub mod act;
pub mod animal_ai;
pub mod belief;
pub mod craft;
pub mod craft_ai;
pub mod crowd;
pub mod death;
pub mod ecology;
pub mod environment;
pub mod exchange;
pub mod faction;
pub mod farming;
pub mod governance;
pub mod human_ai;
pub mod index;
pub mod law;
pub mod life;
pub mod movement;
pub mod needs;
pub mod settlement;
pub mod social;
pub mod speech;

use bevy_ecs::prelude::*;
use srishti_domain::{ActivityKind, EntityId, Position};

use crate::components::{Activity, Id, Loco};

/// Entities of a query in ascending id order.
pub fn sorted<'a>(it: impl Iterator<Item = (Entity, &'a Id)>) -> Vec<Entity> {
    let mut v: Vec<(Id, Entity)> = it.map(|(e, id)| (*id, e)).collect();
    v.sort_unstable_by_key(|(id, _)| *id);
    v.into_iter().map(|(_, e)| e).collect()
}

/// A decision: what to do, with whom or what, where to go, and how long to work there.
pub struct Plan {
    pub kind: ActivityKind,
    pub target: Option<EntityId>,
    pub goto: Option<Position>,
    pub timer: u32,
    pub reason: String,
    pub recipe: Option<String>,
}

impl Plan {
    pub fn new(kind: ActivityKind, reason: impl Into<String>) -> Self {
        Self {
            kind,
            target: None,
            goto: None,
            timer: 0,
            reason: reason.into(),
            recipe: None,
        }
    }

    pub fn at(mut self, target: EntityId, pos: Position) -> Self {
        self.target = Some(target);
        self.goto = Some(pos);
        self
    }

    pub fn to(mut self, pos: Position) -> Self {
        self.goto = Some(pos);
        self
    }

    pub fn recipe(mut self, id: impl Into<String>) -> Self {
        self.recipe = Some(id.into());
        self
    }

    pub fn work(mut self, ticks: u32) -> Self {
        self.timer = ticks;
        self
    }

    /// Start the plan, unless it is what the agent is already doing (keeps work progress).
    pub fn adopt(self, tick: u64, act: &mut Activity, loco: &mut Loco) {
        if act.0.kind == self.kind
            && act.0.target == self.target
            && act.0.recipe == self.recipe
            && self.kind != ActivityKind::Idle
        {
            if loco.0.target.is_none() && self.target.is_none() {
                loco.0.target = self.goto;
            }
            return;
        }
        self.apply(tick, act, loco);
    }

    pub fn apply(self, tick: u64, act: &mut Activity, loco: &mut Loco) {
        act.0 = srishti_domain::Activity {
            kind: self.kind,
            target: self.target,
            since_tick: tick,
            timer: self.timer,
            reason: self.reason,
            recipe: self.recipe,
        };
        loco.0.target = self.goto;
        loco.0.path.clear();
    }
}

/// Finished palisades and how far each keeps wolves off (M5f).
pub fn palisades(
    index: &crate::components::Index,
    book: &crate::recipes::Book,
) -> Vec<(Position, f32)> {
    index
        .structures
        .iter()
        .filter(|s| s.complete)
        .filter_map(|s| {
            let guard = book.get(&s.kind)?.structure.as_ref()?.guard;
            (guard > 0.0).then_some((s.pos, guard))
        })
        .collect()
}

/// End the current activity so the agent decides again next tick.
pub fn finish(act: &mut Activity) {
    act.0.kind = ActivityKind::Idle;
    act.0.target = None;
    act.0.timer = 0;
}

/// Whether the agent should reconsider: no activity, or a resting pause that has run out.
pub fn is_free(act: &Activity) -> bool {
    act.0.kind == ActivityKind::Idle && act.0.timer == 0
}

/// Kinds whose target is a moving entity that must be chased.
pub fn chases(kind: ActivityKind) -> bool {
    matches!(
        kind,
        ActivityKind::Hunt
            | ActivityKind::Feed
            | ActivityKind::Socialise
            | ActivityKind::Court
            | ActivityKind::Care
            | ActivityKind::Follow
            | ActivityKind::Tame
            | ActivityKind::Defend
    )
}

/// A random walkable spot within `radius` that can be reached on foot.
pub fn wander_target(
    terrain: &srishti_domain::TerrainGrid,
    nav: &crate::nav::Regions,
    rng: &mut rand_chacha::ChaCha8Rng,
    from: Position,
    radius: f32,
) -> Option<Position> {
    (0..4).find_map(|_| {
        crate::worldgen::random_walkable_near(terrain, rng, from, radius)
            .filter(|p| nav.reachable(from, *p))
    })
}
