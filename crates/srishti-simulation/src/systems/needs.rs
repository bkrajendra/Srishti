use bevy_ecs::prelude::*;
use rand::RngExt;
use srishti_domain::{ActivityKind, DeathCause, LifeStage, ResourceKind};

use crate::components::*;
use crate::rules::*;

/// Phase 3: needs, health and emotions change with time and circumstances.
#[allow(clippy::type_complexity)]
pub fn update_humans(
    clock: Res<Clock>,
    index: Res<Index>,
    mut commands: Commands,
    mut q: Query<
        (
            Entity,
            &Id,
            &Pos,
            &Human,
            &Life,
            &Relations,
            &Personality,
            &Activity,
            &mut Needs,
            &mut Vitals,
            &mut Emotions,
            &mut Inventory,
        ),
        Without<Dead>,
    >,
) {
    let tick_rate = |per_day: f32| clock.per_tick(per_day);
    let daylight = clock.is_daylight();
    // Positions and needs of potential mothers, for nursing.
    let mut nursing_ok: Vec<(srishti_domain::EntityId, srishti_domain::Position, bool)> =
        Vec::new();
    for (_, id, pos, _, _, _, _, _, needs, ..) in q.iter() {
        nursing_ok.push((id.0, pos.0, needs.0.hunger < 0.85 && needs.0.thirst < 0.85));
    }
    for (
        entity,
        id,
        pos,
        human,
        life,
        relations,
        personality,
        activity,
        mut needs,
        mut vitals,
        mut emotions,
        mut inv,
    ) in &mut q
    {
        let age = clock.age_years(human.birth_tick);
        let stage = LifeStage::human(age);
        let n = &mut needs.0;
        let size = if stage == LifeStage::Infant {
            0.6
        } else if stage == LifeStage::Child {
            0.8
        } else {
            1.0
        };

        n.thirst += tick_rate(THIRST_PER_DAY * size);
        n.hunger += tick_rate(HUNGER_PER_DAY * size);
        n.social += tick_rate(SOCIAL_PER_DAY);
        if activity.0.kind == ActivityKind::Sleep {
            let roof = if index.sheltered(pos.0) {
                SHELTER_SLEEP_BONUS
            } else {
                1.0
            };
            n.fatigue -= tick_rate(SLEEP_RECOVERY_PER_DAY * roof);
        } else {
            n.fatigue += tick_rate(FATIGUE_PER_DAY * if daylight { 1.0 } else { 1.3 });
        }

        // Infants nurse while near their mother.
        if stage == LifeStage::Infant
            && let Some(mother) = relations.0.mother
            && let Some((_, mpos, ok)) = nursing_ok.iter().find(|(m, ..)| *m == mother)
            && *ok
            && mpos.distance(pos.0) <= NURSING_RANGE
        {
            n.hunger -= tick_rate(HUNGER_PER_DAY * 2.0);
            n.thirst -= tick_rate(THIRST_PER_DAY * 2.0);
        }

        // Threats: nearby wolves raise the safety need.
        let threat = index
            .animals
            .iter()
            .filter(|a| a.kind.is_predator())
            .map(|a| a.pos.distance(pos.0))
            .fold(f32::MAX, f32::min);
        n.safety = if threat < 6.0 {
            1.0 - threat / 6.0
        } else {
            0.0
        };

        for v in [
            &mut n.hunger,
            &mut n.thirst,
            &mut n.fatigue,
            &mut n.social,
            &mut n.safety,
        ] {
            *v = v.clamp(0.0, 1.0);
        }

        // Health.
        let v = &mut vitals.0;
        let mut harm = 0.0;
        let mut cause = DeathCause::Injury;
        if n.thirst >= 1.0 {
            harm += DEHYDRATION_DAMAGE_PER_DAY;
            cause = DeathCause::Dehydration;
        }
        if n.hunger >= 1.0 {
            harm += STARVATION_DAMAGE_PER_DAY;
            if n.thirst < 1.0 {
                cause = DeathCause::Starvation;
            }
        }
        if v.illness > 0.0 {
            if harm == 0.0 {
                cause = DeathCause::Illness;
            }
            harm += ILLNESS_DAMAGE_PER_DAY * v.illness;
        }
        if harm > 0.0 {
            v.health -= tick_rate(harm);
        } else if n.hunger < 0.6 && n.thirst < 0.6 {
            let elder = if stage == LifeStage::Elder { 0.5 } else { 1.0 };
            v.health = (v.health + tick_rate(HEALING_PER_DAY * elder)).min(1.0);
        }
        if v.health <= 0.0 {
            v.health = 0.0;
            commands.entity(entity).insert(Dead(cause));
            continue;
        }
        if clock.age_days(human.birth_tick) >= life.0.lifespan_days {
            commands.entity(entity).insert(Dead(DeathCause::OldAge));
            continue;
        }

        // Meat spoils: a share of carried meat is lost each day.
        if clock.daily_for(id.0) && inv.0.count(ResourceKind::Meat) > 0 {
            let spoil = inv.0.count(ResourceKind::Meat).div_ceil(3);
            inv.0.take(ResourceKind::Meat, spoil);
        }

        // Emotions drift back to personality baselines (about a day) and react to needs.
        let e = &mut emotions.0;
        let p = &personality.0;
        let k = tick_rate(1.5);
        e.fear += (n.safety.max(0.0) * (1.2 - p.courage) - e.fear) * k * 4.0;
        e.joy += (0.3 - e.joy) * k;
        e.sadness += (0.0 - e.sadness) * k * 0.5;
        e.anger += (0.0 - e.anger) * k;
        e.curiosity += (p.curiosity * 0.5 - e.curiosity) * k;
        e.affection += (0.3 - e.affection) * k * 0.5;
        e.trust += (0.3 - e.trust) * k * 0.3;
        if n.hunger > 0.7 || n.thirst > 0.7 {
            e.anger += tick_rate(0.3 * p.aggression);
            e.joy -= tick_rate(0.5);
        }
        if n.social > 0.7 {
            e.sadness += tick_rate(0.2 * p.sociability);
        }
        for v in [
            &mut e.fear,
            &mut e.joy,
            &mut e.sadness,
            &mut e.anger,
            &mut e.curiosity,
            &mut e.affection,
            &mut e.trust,
        ] {
            *v = v.clamp(0.0, 1.0);
        }
    }
}

/// Phase 3 for animals: simpler needs and health.
pub fn update_animals(
    clock: Res<Clock>,
    mut commands: Commands,
    mut q: Query<(Entity, &Animal, &Life, &Activity, &mut Needs, &mut Vitals), Without<Dead>>,
) {
    for (entity, animal, life, activity, mut needs, mut vitals) in &mut q {
        let n = &mut needs.0;
        n.thirst = (n.thirst + clock.per_tick(1.0)).min(1.0);
        n.hunger = (n.hunger
            + clock.per_tick(crate::rules::species(animal.species).hunger_per_day))
        .min(1.0);
        if activity.0.kind == srishti_domain::ActivityKind::Sleep {
            n.fatigue = (n.fatigue - clock.per_tick(3.0)).max(0.0);
        } else {
            n.fatigue = (n.fatigue + clock.per_tick(1.2)).min(1.0);
        }
        let v = &mut vitals.0;
        let mut cause = None;
        if n.thirst >= 1.0 {
            v.health -= clock.per_tick(0.6);
            cause = Some(DeathCause::Dehydration);
        }
        if n.hunger >= 1.0 {
            v.health -= clock.per_tick(0.3);
            cause = cause.or(Some(DeathCause::Starvation));
        }
        if cause.is_none() && n.hunger < 0.6 && n.thirst < 0.6 {
            v.health = (v.health + clock.per_tick(0.1)).min(1.0);
        }
        if v.health <= 0.0 {
            commands
                .entity(entity)
                .insert(Dead(cause.unwrap_or(DeathCause::Injury)));
        } else if clock.age_days(animal.birth_tick) >= life.0.lifespan_days {
            commands.entity(entity).insert(Dead(DeathCause::OldAge));
        }
    }
}

/// Daily illness onset and recovery for humans.
pub fn illness(
    clock: Res<Clock>,
    index: Res<Index>,
    mut rng: ResMut<SimRng>,
    mut q: Query<(Entity, &Id, &Pos, &Human, &Genome, &Needs, &mut Vitals), Without<Dead>>,
) {
    let order = super::sorted(q.iter().map(|(e, id, ..)| (e, id)));
    for e in order {
        let Ok((_, id, pos, human, genome, needs, mut vitals)) = q.get_mut(e) else {
            continue;
        };
        if !clock.daily_for(id.0) {
            continue;
        }
        let v = &mut vitals.0;
        if v.illness > 0.0 {
            v.illness = (v.illness - (0.08 + 0.12 * genome.0.endurance)).max(0.0);
            continue;
        }
        let stage = LifeStage::human(clock.age_years(human.birth_tick));
        let mut p = ILLNESS_DAILY_CHANCE * (1.5 - f64::from(genome.0.endurance));
        if needs.0.hunger > 0.7 || needs.0.thirst > 0.7 {
            p *= 2.0;
        }
        if matches!(stage, LifeStage::Infant | LifeStage::Elder) {
            p *= 2.0;
        }
        // Living beside a finished building means drier, warmer nights; winter in the
        // open is the worst.
        if index
            .structure_near(pos.0, 15.0, |s| s.shelters())
            .is_some()
        {
            p *= SHELTER_ILLNESS_FACTOR;
        } else if clock.season() == srishti_domain::Season::Winter {
            p *= WINTER_EXPOSURE;
        }
        if rng.0.random_bool(p.min(1.0)) {
            v.illness = rng.0.random_range(0.2..0.9);
        }
    }
}
