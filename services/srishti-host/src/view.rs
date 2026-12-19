//! What one observer connection is sent (M6b). The simulation thread publishes one shared
//! frame for everybody; each connection then keeps only the movers in its view that changed
//! since it last sent them, and the resource levels that changed. Every `KEY_EVERY` frames,
//! and after the view moves, a key frame resends everything in view so a client can never
//! drift for long.

use std::collections::HashMap;

use srishti_domain::{ActivityKind, EntityId, EntityRecord, ResourceKind};
use srishti_protocol::{MoverDto, ServerMessage};

/// Tiles around the view in which movers are still sent, so the edge does not pop.
pub const MARGIN: f32 = 24.0;
/// A key frame every this many frames (10 s at the default 4 frames a second).
pub const KEY_EVERY: u64 = 40;
/// Smallest move worth sending, in tiles.
const MOVE_EPS: f32 = 0.01;

type Sent = (
    f32,
    f32,
    Option<f32>,
    Option<f32>,
    Option<ActivityKind>,
    Option<ResourceKind>,
    Option<ResourceKind>,
);

#[derive(Debug, Default)]
pub struct ObserverView {
    rect: Option<(f32, f32, f32, f32)>,
    sent: HashMap<EntityId, Sent>,
    levels: HashMap<EntityId, f32>,
    frames: u64,
    key_due: bool,
}

impl ObserverView {
    pub fn new() -> Self {
        Self {
            key_due: true,
            ..Self::default()
        }
    }

    /// Restrict frames to this rectangle (tiles). Invalid rectangles mean the whole map.
    pub fn set_view(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        let ok = [x0, y0, x1, y1].iter().all(|v| v.is_finite()) && x1 >= x0 && y1 >= y0;
        self.rect = ok.then_some((x0 - MARGIN, y0 - MARGIN, x1 + MARGIN, y1 + MARGIN));
        self.key_due = true;
    }

    /// Start again after a snapshot: everything must be resent.
    pub fn reset(&mut self) {
        self.sent.clear();
        self.levels.clear();
        self.key_due = true;
    }

    fn in_view(&self, x: f32, y: f32) -> bool {
        self.rect
            .is_none_or(|(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)
    }

    /// This connection's share of a shared frame. Other messages pass through unchanged.
    pub fn filter(&mut self, msg: &ServerMessage) -> ServerMessage {
        let ServerMessage::Frame {
            tick,
            movers,
            resources,
            spawned,
            despawned,
            ..
        } = msg
        else {
            return msg.clone();
        };
        self.frames += 1;
        let full = self.key_due || self.frames.is_multiple_of(KEY_EVERY);
        self.key_due = false;
        for id in despawned {
            self.sent.remove(id);
            self.levels.remove(id);
        }
        let mut out = Vec::new();
        for m in movers {
            if !self.in_view(m.x, m.y) {
                self.sent.remove(&m.id);
                continue;
            }
            let now: Sent = (m.x, m.y, m.tx, m.ty, m.a, m.h, m.t);
            let changed = self.sent.get(&m.id).is_none_or(|s| {
                (s.0 - now.0).abs() > MOVE_EPS
                    || (s.1 - now.1).abs() > MOVE_EPS
                    || s.2 != now.2
                    || s.3 != now.3
                    || s.4 != now.4
                    || s.5 != now.5
                    || s.6 != now.6
            });
            if full || changed {
                self.sent.insert(m.id, now);
                out.push(m.clone());
            }
        }
        let resources = resources.as_ref().map(|list| {
            list.iter()
                .filter(|(id, q)| {
                    let new = self.levels.get(id) != Some(q);
                    if new {
                        self.levels.insert(*id, *q);
                    }
                    full || new
                })
                .copied()
                .collect::<Vec<_>>()
        });
        ServerMessage::Frame {
            tick: *tick,
            movers: out,
            resources: resources.filter(|r| !r.is_empty()),
            spawned: spawned.clone(),
            despawned: despawned.clone(),
            full,
        }
    }
}

/// An entity as observers need it: body, position, movement, and only the parts of a
/// person or animal the scene draws (activity, health, tiredness, build). Ties, memories,
/// lore, knowledge and the rest stay on the server; the inspector fetches them per person.
pub fn observer_record(mut r: EntityRecord) -> EntityRecord {
    if let Some(h) = r.human.as_mut() {
        h.relations = Default::default();
        h.memory = Vec::new();
        h.knowledge = Default::default();
        h.social = Default::default();
        h.inventory = Default::default();
        h.skills = Default::default();
    }
    r
}

/// Rounded mover for the wire.
pub fn mover_dto(m: &srishti_simulation::MoverView) -> MoverDto {
    let r = |v: f32| (v * 100.0).round() / 100.0;
    MoverDto {
        id: m.id,
        x: r(m.pos.x),
        y: r(m.pos.y),
        tx: m.target.map(|t| r(t.x)),
        ty: m.target.map(|t| r(t.y)),
        a: m.activity,
        h: m.held,
        t: m.tool,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mover(id: u64, x: f32) -> MoverDto {
        MoverDto {
            id: EntityId(id),
            x,
            y: 10.0,
            tx: None,
            ty: None,
            a: None,
            h: None,
            t: None,
        }
    }

    fn frame(movers: Vec<MoverDto>) -> ServerMessage {
        ServerMessage::Frame {
            tick: 1,
            movers,
            resources: Some(vec![(EntityId(9), 3.0)]),
            spawned: Vec::new(),
            despawned: Vec::new(),
            full: false,
        }
    }

    fn sent(msg: &ServerMessage) -> (Vec<u64>, usize, bool) {
        match msg {
            ServerMessage::Frame {
                movers,
                resources,
                full,
                ..
            } => (
                movers.iter().map(|m| m.id.0).collect(),
                resources.as_ref().map_or(0, Vec::len),
                *full,
            ),
            _ => panic!("not a frame"),
        }
    }

    #[test]
    fn only_changes_in_view_are_sent_between_key_frames() {
        let mut v = ObserverView::new();
        let f = frame(vec![mover(1, 10.0), mover(2, 500.0)]);
        assert_eq!(
            sent(&v.filter(&f)),
            (vec![1, 2], 1, true),
            "first frame is a key frame"
        );
        assert_eq!(sent(&v.filter(&f)), (vec![], 0, false), "nothing changed");
        let f = frame(vec![mover(1, 11.0), mover(2, 500.0)]);
        assert_eq!(sent(&v.filter(&f)), (vec![1], 0, false));

        // Looking at the west end leaves the far mover out, and the view change keys.
        v.set_view(0.0, 0.0, 50.0, 50.0);
        assert_eq!(sent(&v.filter(&f)), (vec![1], 1, true));
        // It comes back whole when it walks into view.
        let f = frame(vec![mover(1, 11.0), mover(2, 60.0)]);
        assert_eq!(sent(&v.filter(&f)), (vec![2], 0, false));
        // A periodic key frame resends everything in view.
        for _ in 0..KEY_EVERY {
            if sent(&v.filter(&f)).2 {
                return;
            }
        }
        panic!("no key frame within {KEY_EVERY} frames");
    }

    #[test]
    fn observer_records_leave_the_heavy_parts_on_the_server() {
        let mut sim = srishti_simulation::Simulation::create(
            "t",
            srishti_domain::WorldConfig {
                width: 48,
                height: 48,
                ..Default::default()
            },
        )
        .unwrap();
        let r = sim
            .entities()
            .into_iter()
            .find(|e| e.human.is_some())
            .unwrap();
        let health = r.human.as_ref().unwrap().vitals.health;
        assert!(!r.human.as_ref().unwrap().relations.ties.is_empty());
        let full = serde_json::to_string(&r).unwrap().len();
        let slim = observer_record(r);
        assert!(serde_json::to_string(&slim).unwrap().len() < full);
        let h = slim.human.unwrap();
        assert!(h.relations.ties.is_empty());
        assert_eq!(h.vitals.health, health);
    }
}
