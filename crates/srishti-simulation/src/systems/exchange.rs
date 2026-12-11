//! Once a day (M5e): people forget how readily goods passed hands, trade rates close each
//! season, a place where much trade happens is recognised as a market, and a good taken
//! mostly to pass on is recognised as money. The swaps themselves happen in
//! `act::trade`.

use bevy_ecs::prelude::*;
use srishti_domain::{EventKind, Market, RatioPoint};

use crate::components::*;
use crate::rules::*;

pub fn daily(
    clock: Res<Clock>,
    mut trade: ResMut<Trade>,
    mut log: ResMut<EventLog>,
    mut people: Query<&mut Social, Without<Dead>>,
) {
    let day = u64::from(clock.ticks_per_day);
    if !clock.tick.is_multiple_of(day) || clock.tick == 0 {
        return;
    }
    let tick = clock.tick;
    for mut s in &mut people {
        if s.0.saleability.is_empty() {
            continue;
        }
        for v in s.0.saleability.values_mut() {
            *v *= SALEABILITY_KEEP;
        }
        s.0.saleability.retain(|_, v| *v >= 0.01);
    }
    let e = &mut trade.0;
    for v in e.indirect.values_mut() {
        *v *= INDIRECT_KEEP;
    }
    e.indirect.retain(|_, v| *v >= 0.01);

    // Money: one good taken mostly to pass on, well ahead of the rest.
    if e.money.is_none() {
        let total: f32 = e.indirect.values().sum();
        if let Some((&good, &n)) = e
            .indirect
            .iter()
            .max_by(|a, b| a.1.total_cmp(b.1).then(b.0.cmp(a.0)))
            && n >= MONEY_MIN
            && n >= total * MONEY_SHARE
        {
            e.money = Some(good);
            log.record(tick, EventKind::MoneyEmerged { good });
        }
    }

    // Season's close: one rate per good traded for food.
    if (tick / day).is_multiple_of(DAYS_PER_SEASON) {
        for (good, (food, units, n)) in std::mem::take(&mut e.season) {
            if units > 0 {
                e.ratios.push(RatioPoint {
                    tick,
                    good,
                    food_per_unit: food as f32 / units as f32,
                    exchanges: n,
                });
            }
        }
        let over = e.ratios.len().saturating_sub(RATIO_POINTS);
        e.ratios.drain(..over);
    }

    // Markets: where trade keeps happening in one spot.
    e.recent.retain(|(t, _)| *t + MARKET_DAYS * day >= tick);
    let over = e.recent.len().saturating_sub(MARKET_MEMORY);
    e.recent.drain(..over);
    let busiest = e
        .recent
        .iter()
        .map(|(_, p)| {
            let n = e
                .recent
                .iter()
                .filter(|(_, q)| q.distance(*p) <= MARKET_RADIUS)
                .count() as u32;
            (n, *p)
        })
        .filter(|(_, p)| {
            !e.markets
                .iter()
                .any(|m| m.pos.distance(*p) <= 2.0 * MARKET_RADIUS)
        })
        .max_by(|a, b| a.0.cmp(&b.0));
    if let Some((n, pos)) = busiest
        && n >= MARKET_EXCHANGES
    {
        let id = e.markets.len() as u32 + 1;
        e.markets.push(Market {
            id,
            pos,
            recognised_tick: tick,
            exchanges: n,
        });
        log.record(
            tick,
            EventKind::MarketRecognised {
                market: id,
                x: pos.x,
                y: pos.y,
                exchanges: n,
            },
        );
    }
}
