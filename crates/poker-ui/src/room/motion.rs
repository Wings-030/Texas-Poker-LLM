use super::*;
use crate::animation::{measure_layout, AnchorKey as Key, FlyingChip};
use std::collections::HashMap;
#[derive(Clone, Copy)]
pub(super) struct Motion {
    anchors: Signal<HashMap<Key, Rc<MountedData>>>,
    pub(super) visible: Signal<usize>,
    items: Signal<Vec<FlyingItem>>,
    pub(super) gesture: Signal<Option<(String, Cue)>>,
}
struct FlyingItem {
    style: String,
    image: Option<String>,
    flip: bool,
}
pub(super) fn use_motion() -> Motion {
    Motion {
        anchors: use_signal(HashMap::new),
        visible: use_signal(|| 5),
        items: use_signal(Vec::new),
        gesture: use_signal(|| None),
    }
}
impl Motion {
    pub(super) fn mount(mut self, key: Key, e: MountedEvent) {
        self.anchors.write().insert(key, e.data());
    }
    pub(super) fn clear(mut self) {
        self.visible.set(5);
        if self.gesture.peek().is_some() {
            self.gesture.set(None);
        }
        self.items.write().clear()
    }
}
type Flight = (Key, Key, Option<String>);
type Batch = (Cue, Vec<Flight>);
fn plan(events: Vec<Presentation>, players: Vec<String>) -> Vec<Batch> {
    let mut batches = vec![];
    for event in events {
        match event {
            Presentation::Deal => {
                for _ in 0..2 {
                    batches.push((
                        Cue::Deal,
                        players
                            .iter()
                            .map(|id| {
                                (
                                    Key::Deck,
                                    Key::Seat(id.clone()),
                                    Some(crate::cards::BACK.into()),
                                )
                            })
                            .collect(),
                    ))
                }
            }
            Presentation::Action(a) => {
                let id = a.player_id;
                if a.kind == ActionType::Fold {
                    batches.push((
                        Cue::Fold,
                        vec![(Key::Seat(id), Key::Deck, Some(crate::cards::BACK.into()))],
                    ))
                } else if a.amount > 0 {
                    batches.push((
                        Cue::Bet,
                        vec![(Key::Seat(id.clone()), Key::SeatBet(id), None)],
                    ))
                }
            }
            Presentation::Refund { player_id: id, .. } => batches.push((
                Cue::Bet,
                vec![(Key::SeatBet(id.clone()), Key::Seat(id), None)],
            )),
            Presentation::Collect(ids) => batches.push((
                Cue::Pot,
                ids.into_iter()
                    .map(|id| (Key::SeatBet(id), Key::Pot, None))
                    .collect(),
            )),
            Presentation::Board(cards) => {
                for c in cards {
                    batches.push((
                        Cue::Flip,
                        vec![(Key::Deck, Key::Board, Some(crate::cards::path(c)))],
                    ))
                }
            }
            Presentation::Award(awards) => {
                for award in awards {
                    batches.push((
                        Cue::Win,
                        award
                            .winner_ids
                            .into_iter()
                            .map(|id| (Key::Pot, Key::Seat(id), None))
                            .collect(),
                    ))
                }
            }
        }
    }
    batches
}
// Only an outgoing public action moves the player. A refund travels in reverse.
fn gesture(cue: Cue, flights: &[Flight]) -> Option<(String, Cue)> {
    match (cue, flights.first()?) {
        (Cue::Bet, (Key::Seat(id), Key::SeatBet(_), _))
        | (Cue::Fold, (Key::Seat(id), Key::Deck, _)) => Some((id.clone(), cue)),
        _ => None,
    }
}

pub(super) fn present(mut app: Room, events: Vec<Presentation>, gen: u64) {
    let players = app
        .session
        .peek()
        .game()
        .unwrap()
        .players()
        .iter()
        .filter(|p| !p.hole_cards.is_empty())
        .map(|p| p.id.clone())
        .collect();
    let batches = plan(events, players);
    let io = app.io();
    if *app.session.peek().runtime() != Runtime::Animating || io.reduced_motion() {
        if app.prefs().sound {
            if let Some((cue, _)) = batches.last() {
                io.sound(*cue)
            }
        }
        app.send(Command::AnimationDone(gen));
        return;
    }
    let flips = batches.iter().filter(|(cue, _)| *cue == Cue::Flip).count();
    let mut shown = app
        .session
        .peek()
        .game()
        .unwrap()
        .community()
        .len()
        .saturating_sub(flips);
    app.motion.visible.set(shown);
    spawn_forever(async move {
        io.wait(32).await;
        let active = || {
            let s = app.session.peek();
            s.generation() == gen && *s.runtime() == Runtime::Animating
        };
        for (cue, flights) in batches {
            if !active() {
                return;
            }
            let p = app.prefs();
            if p.sound {
                io.sound(cue)
            }
            if !p.animation || p.speed == GameSpeed::Instant || io.reduced_motion() {
                break;
            }
            let scale = if p.speed == GameSpeed::Fast { 0.52 } else { 1. };
            let anchors = app
                .motion
                .anchors
                .peek()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            let Some(layout) = measure_layout(anchors).await else {
                break;
            };
            if !active() {
                return;
            }
            let duration_ms = (260. * scale) as u32;
            let mut end = 0;
            if PRIVATE {
                if let Some(pose) = gesture(cue, &flights) {
                    app.motion.gesture.set(Some(pose));
                }
            }
            let items = flights
                .into_iter()
                .enumerate()
                .filter_map(|(i, (a, b, image))| {
                    let from = layout.point(&a)?;
                    let mut to = layout.point(&b)?;
                    if cue == Cue::Flip {
                        to = layout.point(&Key::Slot(shown)).unwrap_or(to);
                    }
                    let delay_ms = (i as f64 * 42. * scale) as u32;
                    end = duration_ms + delay_ms;
                    let style = FlyingChip {
                        id: i as u64,
                        from,
                        to,
                        duration_ms,
                        delay_ms,
                        chip_count: 3,
                        strong: cue == Cue::Win,
                        end_rotation_deg: 6.,
                    }
                    .inline_style();
                    Some(FlyingItem {
                        style,
                        image,
                        flip: cue == Cue::Flip,
                    })
                })
                .collect();
            app.motion.items.set(items);
            io.wait(end + 17).await;
            if !active() {
                return;
            }
            if cue == Cue::Flip {
                shown += 1;
                app.motion.visible.set(shown);
            }
            app.motion.items.write().clear();
            if app.motion.gesture.peek().is_some() {
                app.motion.gesture.set(None);
            }
            io.wait(18).await;
        }
        if active() {
            app.motion.clear();
            app.send(Command::AnimationDone(gen))
        }
    });
}
#[component]
pub(super) fn Layer() -> Element {
    let app = room();
    let mut measured = use_signal(|| false);
    use_drop(move || {
        let mut anchors = app.motion.anchors;
        anchors.write().clear();
    });
    let items = app.motion.items.read();
    rsx! {
        style { {include_str!("motion.css")} }
        div {
            class: "table-animation-layer",
            aria_hidden: "true",
            onmounted: move |e| app.motion.mount(Key::AnimationLayer, e),
            onresize: move |_| {
                if measured() {
                    app.motion.clear();
                    let gen = app.session.peek().generation();
                    app.send(Command::AnimationDone(gen));
                }
                measured.set(true)
            },
            for item in items.iter() {
                div { class: "flight-origin", style: "{item.style}",
                    if let Some(src) = &item.image {
                        img {
                            class: if item.flip { "flight-card reveal" } else { "flight-card" },
                            src: "{src}",
                        }
                    } else {
                        div { class: "flying-chip-stack",
                            for n in 0..3 {
                                i { style: "--chip-index:{n}" }
                            }
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn split_pots_are_sequential() {
    let award = |pot_index, winner_ids: Vec<String>| Award {
        pot_index,
        amount: 10,
        winner_ids,
        shares: Default::default(),
    };
    let steps = plan(
        vec![
            Presentation::Collect(vec!["a".into()]),
            Presentation::Award(vec![
                award(0, vec!["a".into(), "b".into()]),
                award(1, vec!["c".into()]),
            ]),
        ],
        vec![],
    );
    assert_eq!(
        steps.iter().map(|(c, v)| (*c, v.len())).collect::<Vec<_>>(),
        [(Cue::Pot, 1), (Cue::Win, 2), (Cue::Win, 1)]
    );
}

#[test]
fn only_outgoing_actions_drive_gestures() {
    let seat = Key::Seat("guest".into());
    let chips = Key::SeatBet("guest".into());
    let forward = [(seat.clone(), chips.clone(), None)];
    let refund = [(chips, seat.clone(), None)];
    let fold = [(seat.clone(), Key::Deck, None)];
    assert!(matches!(gesture(Cue::Bet, &forward), Some((id, Cue::Bet)) if id == "guest"));
    assert!(matches!(gesture(Cue::Fold, &fold), Some((_, Cue::Fold))));
    assert!(gesture(Cue::Bet, &refund).is_none());
    assert!(gesture(Cue::Win, &[(Key::Pot, seat, None)]).is_none());
    assert!(gesture(Cue::Deal, &[]).is_none());
}
