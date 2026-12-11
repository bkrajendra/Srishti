//! Barter (M5e): what a good is worth to one person right now, and the best swap two people
//! could both gain from. Values are in berries' worth of food. Nothing here creates or
//! destroys goods; `act::trade` moves exactly what was agreed.

use std::collections::{BTreeMap, BTreeSet};

use srishti_domain::{Inventory, ResourceKind};

use crate::rules::*;

/// What one person brings to a deal.
pub struct Side<'a> {
    pub inv: &'a Inventory,
    /// Materials a recipe they know uses.
    pub uses: &'a BTreeSet<ResourceKind>,
    pub saleability: &'a BTreeMap<ResourceKind, f32>,
    pub capacity: u32,
}

/// Worth of one more unit of `kind` to someone holding `held` of it already, for their own
/// use only.
pub fn use_value(side: &Side, kind: ResourceKind, held: u32) -> f32 {
    use ResourceKind as R;
    match kind {
        R::Water => 0.0,
        R::Berries | R::Meat => {
            let other: u32 = side
                .inv
                .items
                .iter()
                .filter(|(k, _)| k.is_food() && **k != kind)
                .map(|(_, n)| *n)
                .sum();
            let worth = food_value(kind) / food_value(R::Berries);
            if other + held < TRADE_FOOD_WANT {
                worth
            } else {
                worth * SURPLUS_FOOD_VALUE
            }
        }
        R::StoneTool | R::StoneAxe | R::DiggingStick | R::CopperAxe | R::Cart | R::TallyStick => {
            if held == 0 {
                TOOL_VALUE
            } else {
                SPARE_VALUE
            }
        }
        R::Pot => {
            if held == 0 {
                POT_VALUE
            } else {
                SPARE_VALUE
            }
        }
        R::Wood
        | R::Stone
        | R::Clay
        | R::Fibre
        | R::Brick
        | R::Cord
        | R::Ore
        | R::Copper
        | R::Wheel => {
            if side.uses.contains(&kind) && held < MATERIAL_WANT {
                MATERIAL_VALUE
            } else {
                IDLE_MATERIAL_VALUE
            }
        }
    }
}

/// Worth of one more unit, counting how readily it could be passed on.
pub fn value(side: &Side, kind: ResourceKind, held: u32) -> f32 {
    let sale = side.saleability.get(&kind).copied().unwrap_or(0.0) * SALE_VALUE;
    use_value(side, kind, held).max(sale)
}

/// Worth of receiving `n` more units.
pub fn gain(side: &Side, kind: ResourceKind, n: u32) -> f32 {
    let have = side.inv.count(kind);
    (0..n).map(|i| value(side, kind, have + i)).sum()
}

/// Worth of giving up `n` units (the last ones held go first).
pub fn loss(side: &Side, kind: ResourceKind, n: u32) -> f32 {
    let have = side.inv.count(kind);
    (0..n.min(have))
        .map(|i| value(side, kind, have - 1 - i))
        .sum()
}

/// A swap both sides agreed to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Deal {
    /// What the first side gives.
    pub gives: ResourceKind,
    pub gives_n: u32,
    /// What the first side gets.
    pub gets: ResourceKind,
    pub gets_n: u32,
    /// Whether each side took the good it got mostly to pass on, not to use.
    pub a_for_passing_on: bool,
    pub b_for_passing_on: bool,
}

fn fits(
    inv: &Inventory,
    capacity: u32,
    out: (ResourceKind, u32),
    inn: (ResourceKind, u32),
) -> bool {
    let mut after = inv.clone();
    after.take(out.0, out.1);
    after.add(inn.0, inn.1, capacity) == inn.1
}

/// The swap with the most to gain for the two together, among those where each gains at
/// least `min_gain`; on a tie, the first found (fewest units).
pub fn best_deal(a: &Side, b: &Side, min_gain: f32) -> Option<Deal> {
    let goods = |s: &Side| -> Vec<ResourceKind> {
        s.inv
            .items
            .iter()
            .filter(|(k, n)| **n > 0 && **k != ResourceKind::Water)
            .map(|(k, _)| *k)
            .collect()
    };
    let mut best: Option<(f32, Deal)> = None;
    for x in goods(a) {
        for y in goods(b) {
            if x == y {
                continue;
            }
            for qa in 1..=MAX_TRADE_UNITS.min(a.inv.count(x)) {
                for qb in 1..=MAX_TRADE_UNITS.min(b.inv.count(y)) {
                    let ga = gain(a, y, qb) - loss(a, x, qa);
                    let gb = gain(b, x, qa) - loss(b, y, qb);
                    let total = ga + gb;
                    if ga.min(gb) < min_gain || best.as_ref().is_some_and(|(w, _)| total <= *w) {
                        continue;
                    }
                    if !fits(a.inv, a.capacity, (x, qa), (y, qb))
                        || !fits(b.inv, b.capacity, (y, qb), (x, qa))
                    {
                        continue;
                    }
                    let passing = |s: &Side, k: ResourceKind, n: u32| {
                        let have = s.inv.count(k);
                        (0..n).map(|i| use_value(s, k, have + i)).sum::<f32>() < gain(s, k, n) * 0.5
                    };
                    best = Some((
                        total,
                        Deal {
                            gives: x,
                            gives_n: qa,
                            gets: y,
                            gets_n: qb,
                            a_for_passing_on: passing(a, y, qb),
                            b_for_passing_on: passing(b, x, qa),
                        },
                    ));
                }
            }
        }
    }
    best.map(|(_, d)| d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(items: &[(ResourceKind, u32)]) -> Inventory {
        Inventory {
            items: items.iter().copied().collect(),
        }
    }

    #[test]
    fn a_toolmaker_trades_a_spare_tool_for_food() {
        let none = BTreeSet::new();
        let sale = BTreeMap::new();
        let maker = inv(&[(ResourceKind::StoneTool, 3)]);
        let forager = inv(&[(ResourceKind::Berries, 8)]);
        let a = Side {
            inv: &maker,
            uses: &none,
            saleability: &sale,
            capacity: 12,
        };
        let b = Side {
            inv: &forager,
            uses: &none,
            saleability: &sale,
            capacity: 12,
        };
        let d = best_deal(&a, &b, MIN_TRADE_GAIN).expect("a deal");
        assert_eq!(
            (d.gives, d.gets),
            (ResourceKind::StoneTool, ResourceKind::Berries)
        );
        assert_eq!(d.gives_n, 1);
        assert!(d.gets_n >= 2, "{d:?}");
        assert!(!d.a_for_passing_on && !d.b_for_passing_on);
    }

    #[test]
    fn nobody_trades_what_both_need() {
        let none = BTreeSet::new();
        let sale = BTreeMap::new();
        let x = inv(&[(ResourceKind::Berries, 2), (ResourceKind::StoneTool, 1)]);
        let y = inv(&[(ResourceKind::Berries, 2), (ResourceKind::StoneTool, 1)]);
        let a = Side {
            inv: &x,
            uses: &none,
            saleability: &sale,
            capacity: 12,
        };
        let b = Side {
            inv: &y,
            uses: &none,
            saleability: &sale,
            capacity: 12,
        };
        assert_eq!(best_deal(&a, &b, MIN_TRADE_GAIN), None);
    }

    #[test]
    fn a_saleable_good_is_taken_to_pass_on() {
        let none = BTreeSet::new();
        let plain = BTreeMap::new();
        let keen: BTreeMap<_, _> = [(ResourceKind::Fibre, 1.0)].into_iter().collect();
        let seller = inv(&[(ResourceKind::Fibre, 3), (ResourceKind::Berries, 1)]);
        let buyer = inv(&[(ResourceKind::Berries, 9)]);
        let a = Side {
            inv: &seller,
            uses: &none,
            saleability: &plain,
            capacity: 12,
        };
        let b = Side {
            inv: &buyer,
            uses: &none,
            saleability: &keen,
            capacity: 12,
        };
        let d = best_deal(&a, &b, MIN_TRADE_GAIN).expect("a deal");
        assert_eq!(d.gives, ResourceKind::Fibre);
        assert!(d.b_for_passing_on, "{d:?}");
    }
}
