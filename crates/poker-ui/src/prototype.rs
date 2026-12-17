use std::collections::HashMap;
use std::rc::Rc;

use dioxus::core::Task;
use dioxus::prelude::*;

use crate::animation::{
    chip_stack_count, measure_layout, AnchorKey, FlyingChip, LayoutSnapshot, LocalPoint,
};
use crate::platform::{PlatformHandle, PlatformServices, SoundCue};
use crate::snapshot::{
    avatar_spec, seat_edge, seat_layout_percent, DemoStage, PrototypeCard, SeatSnapshot,
    SeatStatus, TablePreset, TableSnapshot, CARD_BACK_FILE, DEMO_RAISE_INCREMENT, HERO_ID,
};

const BASE_STYLES: &str = include_str!("../../../src/styles.css");

const PROTOTYPE_STYLES: &str = r#"
/* P0 pure-CSS declarative chip flight (transform & opacity only) */
@keyframes p0-chip-flight {
  0% {
    transform: translate3d(var(--from-x), var(--from-y), 0) translate(-50%, -50%) scale(0.74) rotate(0deg);
    opacity: 0.16;
  }
  62% {
    transform: translate3d(var(--mid-x), var(--mid-y), 0) translate(-50%, -50%) scale(1.06) rotate(var(--mid-rot, 6deg));
    opacity: 1;
  }
  88% {
    transform: translate3d(var(--to-x), var(--to-y), 0) translate(-50%, -50%) scale(0.95) rotate(var(--end-rot, 8deg));
    opacity: 1;
  }
  100% {
    transform: translate3d(var(--to-x), var(--to-y), 0) translate(-50%, -50%) scale(1) rotate(var(--end-rot, 8deg));
    opacity: 1;
  }
}

.p0-chip-flight {
  left: 0;
  top: 0;
  transform: translate3d(var(--from-x), var(--from-y), 0) translate(-50%, -50%);
  animation-name: p0-chip-flight;
  animation-duration: var(--duration, 420ms);
  animation-delay: var(--delay, 0ms);
  animation-timing-function: cubic-bezier(0.22, 0.8, 0.3, 1);
  animation-fill-mode: forwards;
}

.p0-badge {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  padding: 5px 10px;
  border: 1px solid var(--line-strong);
  border-radius: var(--radius-pill);
  background: rgba(18, 35, 30, 0.9);
  color: var(--gold-bright);
  font-size: 11px;
  letter-spacing: 0.04em;
}

.p0-preset-switch {
  display: inline-flex;
  gap: 6px;
}

.p0-preset-switch button.active {
  color: #102019;
  background: linear-gradient(125deg, #c9b27b, #e4d2a6);
  border-color: var(--gold-bright);
  font-weight: 700;
}

.p0-control-panel {
  padding: 14px 16px;
  display: flex;
  flex-direction: column;
  gap: 12px;
  position: relative;
  z-index: 10;
  background: linear-gradient(145deg, rgba(14, 29, 24, 0.98), rgba(7, 17, 14, 0.98));
  border: 1px solid rgba(217, 182, 109, 0.28);
  border-radius: 14px;
  box-shadow: 0 18px 45px rgba(0, 0, 0, 0.46), inset 0 1px 0 rgba(255, 255, 255, 0.04);
}

.p0-control-buttons {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
}

.p0-control-buttons button {
  min-height: 40px;
  padding: 8px 14px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: #162521;
  color: var(--text-soft);
  font-size: 12px;
  font-weight: 600;
}

.p0-control-buttons button.primary {
  padding: 8px 16px;
  color: #102019;
}

.p0-sound-toggle {
  margin-left: auto;
  display: inline-flex;
  align-items: center;
  gap: 8px;
  color: var(--text-soft);
  font-size: 12px;
  cursor: pointer;
}

.p0-sound-toggle input {
  width: 16px;
  height: 16px;
  accent-color: var(--gold);
}

.p0-ime-row {
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto;
  gap: 10px;
  align-items: center;
  padding-top: 10px;
  border-top: 1px solid var(--line);
}

.p0-ime-field {
  display: flex;
  flex-direction: column;
  gap: 5px;
  color: var(--muted);
  font-size: 11px;
}

.p0-ime-field input {
  width: 100%;
  min-height: 38px;
  padding: 8px 12px;
  color: var(--text);
  background: #06100d;
  border: 1px solid var(--line-strong);
  border-radius: 8px;
  font-size: 13px;
}

.p0-ime-echo {
  padding: 8px 12px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: #0a1713;
  color: var(--gold-bright);
  font-size: 11px;
  max-width: 280px;
  overflow-wrap: anywhere;
}

.p0-metrics-list {
  display: grid;
  grid-template-columns: 1fr;
  gap: 8px;
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
  font-size: 11px;
}

.p0-metric-row {
  display: flex;
  justify-content: space-between;
  gap: 10px;
  color: var(--muted);
}

.p0-metric-row strong {
  color: var(--text);
  font-variant-numeric: tabular-nums;
}
"#;

#[derive(Clone)]
struct PlatformContext {
    services: Rc<dyn PlatformServices>,
}

/// Root component for the Phase 0 dual-target poker table prototype.
///
/// Both `apps/web` and `apps/desktop` mount this exact component with their
/// platform-specific [`PlatformServices`] implementation.
#[component]
pub fn PokerPrototypeApp(platform: PlatformHandle) -> Element {
    let platform = platform.0;
    use_context_provider(|| PlatformContext {
        services: Rc::clone(&platform),
    });

    let mut preset = use_signal(|| TablePreset::NineMax);
    let mut snapshot = use_signal(|| TableSnapshot::initial(TablePreset::NineMax));
    let mut flying_chips = use_signal(Vec::<FlyingChip>::new);
    let mut sound_enabled = use_signal(|| true);
    let mut ime_text = use_signal(String::new);
    let mut mounted_anchors = use_signal(HashMap::<AnchorKey, Rc<MountedData>>::new);
    let mut layout_cache = use_signal(LayoutSnapshot::default);
    let mut anim_generation = use_signal(|| 0_u64);
    let mut next_flight_id = use_signal(|| 1_u64);
    let mut active_task = use_signal(|| Option::<Task>::None);
    let mut demo_log = use_signal(|| {
        vec![format!(
            "已启动 {} P0 双端原型（纯 Rust RSX + CSS 动画）",
            platform.platform_name()
        )]
    });

    let mut append_log = move |entry: String| {
        let mut entries = demo_log.write();
        entries.insert(0, entry);
        if entries.len() > 14 {
            entries.truncate(14);
        }
    };

    let mut abort_active_animation = move || {
        let next_gen = *anim_generation.read() + 1;
        anim_generation.set(next_gen);
        if let Some(task) = active_task.write().take() {
            task.cancel();
        }
        flying_chips.write().clear();
    };

    let trigger_measure = move || {
        let anchors: Vec<(AnchorKey, Rc<MountedData>)> = mounted_anchors
            .read()
            .iter()
            .map(|(k, v)| (k.clone(), Rc::clone(v)))
            .collect();
        spawn(async move {
            if let Some(measured) = measure_layout(anchors).await {
                layout_cache.set(measured);
            }
        });
    };

    let mut switch_preset = move |target: TablePreset| {
        abort_active_animation();
        mounted_anchors.write().clear();
        layout_cache.set(LayoutSnapshot::default());
        preset.set(target);
        snapshot.set(TableSnapshot::initial(target));
        append_log(format!("切换至 {} 固定快照", target.label()));
    };

    let platform_for_demo = Rc::clone(&platform);
    let start_raise_and_collect_demo = move |_| {
        if snapshot.read().stage.is_animating() {
            return;
        }
        abort_active_animation();

        let current_preset = *preset.read();
        let initial_snap = TableSnapshot::initial(current_preset);
        snapshot.set(initial_snap.clone());

        let my_gen = *anim_generation.read();
        let anchors: Vec<(AnchorKey, Rc<MountedData>)> = mounted_anchors
            .read()
            .iter()
            .map(|(k, v)| (k.clone(), Rc::clone(v)))
            .collect();
        let services = Rc::clone(&platform_for_demo);

        let task = spawn(async move {
            let Some(measured) = measure_layout(anchors).await else {
                append_log("未获取到牌桌挂载节点，直接切换终态".to_string());
                snapshot.set(TableSnapshot::settled(current_preset, false));
                return;
            };
            if *anim_generation.read() != my_gen {
                return;
            }
            layout_cache.set(measured.clone());

            let pot_point = measured
                .point(&AnchorKey::Pot)
                .unwrap_or(LocalPoint { x: 360.0, y: 210.0 });
            let hero_chips_point = measured
                .point(&AnchorKey::ChipCount(HERO_ID.to_string()))
                .or_else(|| measured.point(&AnchorKey::Seat(HERO_ID.to_string())))
                .unwrap_or(LocalPoint { x: 260.0, y: 360.0 });
            let hero_bet_point = measured
                .point(&AnchorKey::SeatBet(HERO_ID.to_string()))
                .unwrap_or(LocalPoint { x: 260.0, y: 290.0 });
            let hero_seat_point = measured
                .point(&AnchorKey::Seat(HERO_ID.to_string()))
                .unwrap_or(hero_chips_point);

            // Step 1: Hero raises +200 (chips fly from chip count to seat bet).
            let mut working = initial_snap;
            working.apply_hero_raise();
            snapshot.set(working.clone());

            let raise_flight_id = {
                let mut counter = next_flight_id.write();
                let id = *counter;
                *counter += 1;
                id
            };
            flying_chips.set(vec![FlyingChip {
                id: raise_flight_id,
                from: hero_chips_point,
                to: hero_bet_point,
                duration_ms: 460,
                delay_ms: 0,
                chip_count: chip_stack_count(DEMO_RAISE_INCREMENT, working.big_blind, false),
                strong: false,
                end_rotation_deg: 6.0,
            }]);
            if *sound_enabled.read() {
                services.play(SoundCue::ChipBet);
            }
            append_log("步骤 1：USER 加注 +200（筹码飞向押注位）".to_string());

            services.sleep_ms(520).await;
            if *anim_generation.read() != my_gen {
                return;
            }
            flying_chips.write().clear();

            // Step 2: Sweep all active street bets into central pot.
            let betting_seats: Vec<(String, u64)> = working
                .seats
                .iter()
                .filter(|seat| seat.street_bet > 0)
                .map(|seat| (seat.id.clone(), seat.street_bet))
                .collect();

            let mut collect_flights = Vec::with_capacity(betting_seats.len());
            for (idx, (seat_id, amount)) in betting_seats.iter().enumerate() {
                let from = measured
                    .point(&AnchorKey::SeatBet(seat_id.clone()))
                    .or_else(|| measured.point(&AnchorKey::Seat(seat_id.clone())))
                    .unwrap_or(hero_bet_point);
                let flight_id = {
                    let mut counter = next_flight_id.write();
                    let id = *counter;
                    *counter += 1;
                    id
                };
                collect_flights.push(FlyingChip {
                    id: flight_id,
                    from,
                    to: pot_point,
                    duration_ms: 480,
                    delay_ms: (idx as u32) * 55,
                    chip_count: chip_stack_count(*amount, working.big_blind, false),
                    strong: false,
                    end_rotation_deg: if idx % 2 == 0 { -8.0 } else { 8.0 },
                });
            }

            working.apply_collect_bets();
            snapshot.set(working.clone());
            flying_chips.set(collect_flights);
            if *sound_enabled.read() {
                services.play(SoundCue::ChipsToPot);
            }
            append_log(format!(
                "步骤 2：{} 个押注席筹码飞向主底池",
                betting_seats.len()
            ));

            let collect_wait_ms = 560 + (betting_seats.len().saturating_sub(1) as u32) * 55;
            services.sleep_ms(collect_wait_ms).await;
            if *anim_generation.read() != my_gen {
                return;
            }
            flying_chips.write().clear();

            // Step 3: Award central pot to winner (Hero).
            working.stage = DemoStage::AwardingWinner;
            working.status_banner = "步骤 3/3：主底池筹码派发至获胜座位 USER…".to_string();
            snapshot.set(working.clone());

            let award_flight_id = {
                let mut counter = next_flight_id.write();
                let id = *counter;
                *counter += 1;
                id
            };
            flying_chips.set(vec![FlyingChip {
                id: award_flight_id,
                from: pot_point,
                to: hero_seat_point,
                duration_ms: 560,
                delay_ms: 0,
                chip_count: 5,
                strong: true,
                end_rotation_deg: 10.0,
            }]);
            if *sound_enabled.read() {
                services.play(SoundCue::WinPot);
            }
            append_log(format!(
                "步骤 3：主底池 {} 筹码飞向获胜者 USER",
                working.pot_total
            ));

            services.sleep_ms(620).await;
            if *anim_generation.read() != my_gen {
                return;
            }

            flying_chips.write().clear();
            working.apply_award_winner(false);
            snapshot.set(working);
            active_task.set(None);
            append_log("动画自然结束，飞行节点已清空".to_string());
        });

        active_task.set(Some(task));
    };

    let cancel_animation_now = move |_| {
        let had_flights = !flying_chips.read().is_empty() || snapshot.read().stage.is_animating();
        abort_active_animation();
        let current_preset = *preset.read();
        snapshot.set(TableSnapshot::settled(current_preset, true));
        append_log(if had_flights {
            "手动取消：立刻清空飞行节点并恢复终态".to_string()
        } else {
            "已确认清空飞行节点并处于终态".to_string()
        });
    };

    let reset_snapshot = move |_| {
        abort_active_animation();
        let current_preset = *preset.read();
        snapshot.set(TableSnapshot::initial(current_preset));
        append_log("已重置为初始固定牌局快照".to_string());
    };

    let platform_for_sound = Rc::clone(&platform);
    let play_test_tone = use_callback(move |()| {
        if *sound_enabled.read() {
            platform_for_sound.play(SoundCue::WinPot);
            append_log(format!("触发纯 Rust 提示音：{}", SoundCue::WinPot.label()));
        } else {
            append_log("当前处于静音状态，未播放提示音".to_string());
        }
    });

    let current_snap = snapshot.read().clone();
    let current_preset = *preset.read();
    let current_flights = flying_chips.read().clone();
    let current_layout = layout_cache.read().clone();
    let current_ime = ime_text.read().clone();
    let current_log = demo_log.read().clone();
    let is_animating = current_snap.stage.is_animating();

    let pot_coord_text = format_point(current_layout.point(&AnchorKey::Pot));
    let hero_chips_coord_text =
        format_point(current_layout.point(&AnchorKey::ChipCount(HERO_ID.to_string())));
    let hero_bet_coord_text =
        format_point(current_layout.point(&AnchorKey::SeatBet(HERO_ID.to_string())));

    rsx! {
        style { "{BASE_STYLES}\n{PROTOTYPE_STYLES}" }
        div { class: "app animations",
            header { class: "site-header",
                div { class: "brand",
                    span { "♠" }
                    strong { "Texas Hold’em LLM · P0 双端原型" }
                }
                div { class: "header-actions",
                    span { class: "p0-badge", "运行端：{platform.platform_name()}" }
                    div { class: "p0-preset-switch",
                        button {
                            r#type: "button",
                            class: if current_preset == TablePreset::HeadsUp { "active" } else { "" },
                            onclick: move |_| switch_preset(TablePreset::HeadsUp),
                            "2 人桌"
                        }
                        button {
                            r#type: "button",
                            class: if current_preset == TablePreset::NineMax { "active" } else { "" },
                            onclick: move |_| switch_preset(TablePreset::NineMax),
                            "9 人桌"
                        }
                    }
                }
            }

            main { class: "game-page",
                div { class: "game-toolbar",
                    div { class: "toolbar-actions",
                        button {
                            r#type: "button",
                            onclick: move |_| {
                                trigger_measure();
                                append_log("已重新调用 MountedEvent::get_client_rect() 刷新坐标".to_string());
                            },
                            "重新测量坐标"
                        }
                        button {
                            r#type: "button",
                            onclick: reset_snapshot,
                            "重置快照"
                        }
                    }
                    div { class: "hand-status",
                        span { "Phase 0 固定快照" }
                        strong { "{current_preset.label()}" }
                        span { "盲注 10 / 20 · 总筹码守恒 {current_snap.total_chips()}" }
                    }
                    button {
                        r#type: "button",
                        class: "toolbar-settings",
                        onclick: move |_| play_test_tone.call(()),
                        "播放提示音 (520Hz)"
                    }
                }

                div { class: "game-layout",
                    div { class: "table-column",
                        PrototypeTable {
                            key: "{current_preset.seat_count()}",
                            snapshot: current_snap.clone(),
                            flying_chips: current_flights.clone(),
                            on_anchor_mounted: move |(anchor, data): (AnchorKey, Rc<MountedData>)| {
                                mounted_anchors.write().insert(anchor.clone(), data);
                                if anchor == AnchorKey::AnimationLayer
                                    || anchor == AnchorKey::Pot
                                    || anchor == AnchorKey::SeatBet(HERO_ID.to_string())
                                {
                                    trigger_measure();
                                }
                            },
                        }

                        section { class: "p0-control-panel", aria_label: "P0 原型操作区",
                            div { class: "p0-control-buttons",
                                button {
                                    r#type: "button",
                                    class: "primary",
                                    disabled: is_animating,
                                    onclick: start_raise_and_collect_demo,
                                    "演示加注收池"
                                }
                                button {
                                    r#type: "button",
                                    class: "danger",
                                    onclick: cancel_animation_now,
                                    "立即取消动画"
                                }
                                button {
                                    r#type: "button",
                                    onclick: reset_snapshot,
                                    "重置牌局快照"
                                }
                                button {
                                    r#type: "button",
                                    onclick: move |_| play_test_tone.call(()),
                                    "测试提示音"
                                }
                                label { class: "p0-sound-toggle",
                                    input {
                                        r#type: "checkbox",
                                        checked: *sound_enabled.read(),
                                        onchange: move |evt| sound_enabled.set(evt.checked()),
                                    }
                                    span { "开启纯 Rust 音效" }
                                }
                            }

                            div { class: "p0-ime-row",
                                label { class: "p0-ime-field",
                                    span { "中文输入法验证框（测试 Web 与 WebView2 正常拼写输入）" }
                                    input {
                                        r#type: "text",
                                        value: "{current_ime}",
                                        placeholder: "请在此输入中文测试，例如：加注全下测试…",
                                        oninput: move |evt| ime_text.set(evt.value()),
                                    }
                                }
                                div { class: "p0-ime-echo",
                                    if current_ime.is_empty() {
                                        "实时回显：（空 · 0 字）"
                                    } else {
                                        "实时回显：{current_ime}（{current_ime.chars().count()} 字）"
                                    }
                                }
                            }
                        }
                    }

                    aside { class: "info-sidebar",
                        section { class: "live-info",
                            div { class: "panel-title",
                                span { "P0 坐标与动画观测" }
                                small { "纯 Rust 测量" }
                            }
                            div { class: "status-message", "{current_snap.status_banner}" }
                            div { class: "p0-metrics-list",
                                div { class: "p0-metric-row",
                                    span { "动画层尺寸" }
                                    strong { "{current_layout.layer_width:.0} × {current_layout.layer_height:.0} px" }
                                }
                                div { class: "p0-metric-row",
                                    span { "主底池中心" }
                                    strong { "{pot_coord_text}" }
                                }
                                div { class: "p0-metric-row",
                                    span { "USER 筹码起点" }
                                    strong { "{hero_chips_coord_text}" }
                                }
                                div { class: "p0-metric-row",
                                    span { "USER 押注落点" }
                                    strong { "{hero_bet_coord_text}" }
                                }
                                div { class: "p0-metric-row",
                                    span { "当前飞行节点数" }
                                    strong { "{current_flights.len()}" }
                                }
                                div { class: "p0-metric-row",
                                    span { "总筹码守恒" }
                                    strong { "{current_snap.total_chips()}" }
                                }
                            }
                            div { class: "action-log",
                                for (idx, item) in current_log.iter().enumerate() {
                                    div { key: "{idx}",
                                        span { "#{current_log.len() - idx}" }
                                        span { "{item}" }
                                        small { "" }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            footer {
                "Texas Hold’em LLM · Phase 0 Dual-Target Prototype (100% Pure Rust + Dioxus · AGPL-3.0-only)"
            }
        }
    }
}

#[component]
fn PrototypeTable(
    snapshot: TableSnapshot,
    flying_chips: Vec<FlyingChip>,
    on_anchor_mounted: EventHandler<(AnchorKey, Rc<MountedData>)>,
) -> Element {
    let seat_count = snapshot.seats.len();
    let active_name = snapshot
        .active_player_id
        .as_deref()
        .and_then(|id| snapshot.seats.iter().find(|s| s.id == id))
        .map(|s| s.name)
        .unwrap_or("—");

    rsx! {
        div { class: "poker-table quick-table table-{seat_count}",
            div { class: "felt-texture" }

            div { class: "card-deck", aria_hidden: "true",
                CardArtworkView { card: None, class_name: "deck-card deck-card-bottom" }
                CardArtworkView { card: None, class_name: "deck-card deck-card-middle" }
                CardArtworkView { card: None, class_name: "deck-card deck-card-top" }
            }
            div { class: "discard-pile", aria_hidden: "true" }
            div { class: "table-monogram", aria_hidden: "true",
                span { "♠" }
                small { "THE PRIVATE TABLE" }
            }

            div { class: "table-round-status", aria_label: "当前牌局状态",
                span {
                    small { "阶段" }
                    strong { "{snapshot.stage.phase_label()}" }
                }
                span {
                    small { "当前下注" }
                    strong { "{snapshot.current_bet}" }
                }
                span {
                    small { "行动玩家" }
                    strong { "{active_name}" }
                }
            }

            div { class: "community-area",
                div { class: "community-cards",
                    for index in 0..5 {
                        CardView {
                            key: "community-{index}",
                            card: snapshot.community_cards.get(index).copied(),
                            hidden: false,
                            small: false,
                            placeholder: snapshot.community_cards.get(index).is_none(),
                        }
                    }
                }
                div {
                    class: "pot-display",
                    onmounted: move |evt| {
                        on_anchor_mounted.call((AnchorKey::Pot, evt.data()));
                    },
                    div { class: "pot-chips", aria_hidden: "true",
                        i {}
                        i {}
                        i {}
                    }
                    span { "主底池" }
                    strong { "{snapshot.pot_total}" }
                }
            }

            for (index, seat) in snapshot.seats.iter().enumerate() {
                {
                    let (x, y) = seat_layout_percent(seat_count, index);
                    let edge = seat_edge(x, y);
                    let is_active = snapshot.active_player_id.as_deref() == Some(seat.id.as_str());
                    rsx! {
                        PrototypeSeat {
                            key: "{seat.id}",
                            seat: seat.clone(),
                            x_percent: x,
                            y_percent: y,
                            edge: edge,
                            active: is_active,
                            on_anchor_mounted: on_anchor_mounted,
                        }
                    }
                }
            }

            div {
                class: "table-animation-layer",
                aria_hidden: "true",
                onmounted: move |evt| {
                    on_anchor_mounted.call((AnchorKey::AnimationLayer, evt.data()));
                },
                for flight in flying_chips {
                    div {
                        key: "{flight.id}",
                        class: if flight.strong {
                            "flying-chip-stack all-in-flight p0-chip-flight"
                        } else {
                            "flying-chip-stack p0-chip-flight"
                        },
                        style: "{flight.inline_style()}",
                        for chip_index in 0..flight.chip_count {
                            i { key: "{chip_index}", style: "--chip-index: {chip_index};" }
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn PrototypeSeat(
    seat: SeatSnapshot,
    x_percent: u8,
    y_percent: u8,
    edge: &'static str,
    active: bool,
    on_anchor_mounted: EventHandler<(AnchorKey, Rc<MountedData>)>,
) -> Element {
    let show_hole_cards = seat.status != SeatStatus::Folded;
    let visible = seat.is_human;
    let seat_id_for_root = seat.id.clone();
    let seat_id_for_chips = seat.id.clone();
    let seat_id_for_bet = seat.id.clone();

    let seat_class = format!(
        "player-seat seat-{} {} {} {} {}",
        seat.seat_index,
        if seat.is_human { "hero-seat" } else { "" },
        if active { "active" } else { "" },
        if seat.is_winner { "winner" } else { "" },
        seat.status.css_class(),
    );

    rsx! {
        div {
            class: "{seat_class}",
            style: "--seat-x: {x_percent}%; --seat-y: {y_percent}%;",
            "data-edge": "{edge}",
            "data-player-id": "{seat.id}",
            onmounted: move |evt| {
                on_anchor_mounted.call((AnchorKey::Seat(seat_id_for_root.clone()), evt.data()));
            },
            AvatarView { code: seat.avatar_code }
            div { class: "seat-info",
                div { class: "seat-name",
                    strong { "{seat.name}" }
                    span { class: "seat-markers",
                        if seat.is_dealer {
                            span { class: "dealer-chip", "D" }
                        }
                        if let Some(blind) = seat.blind {
                            span {
                                class: if blind == "SB" { "blind-chip blind-sb" } else { "blind-chip blind-bb" },
                                "{blind}"
                            }
                        }
                    }
                }
                span {
                    class: "chip-count",
                    onmounted: move |evt| {
                        on_anchor_mounted.call((AnchorKey::ChipCount(seat_id_for_chips.clone()), evt.data()));
                    },
                    "{seat.chips} 筹码"
                }
                span { class: "player-action", "{seat.last_action}" }
            }
            if active {
                span { class: "turn-indicator",
                    i { aria_hidden: "true" }
                    "轮到行动"
                }
            }
            span {
                class: if seat.street_bet == 0 { "seat-bet empty" } else { "seat-bet" },
                onmounted: move |evt| {
                    on_anchor_mounted.call((AnchorKey::SeatBet(seat_id_for_bet.clone()), evt.data()));
                },
                if seat.street_bet > 0 {
                    "下注 {seat.street_bet}"
                }
            }
            if show_hole_cards {
                div { class: "hole-cards",
                    for (idx, card) in seat.hole_cards.iter().enumerate() {
                        CardView {
                            key: "{idx}",
                            card: Some(*card),
                            hidden: !visible,
                            small: !seat.is_human,
                            placeholder: false,
                        }
                    }
                }
            }
        }
    }
}

#[component]
fn AvatarView(code: &'static str) -> Element {
    let (color, path_data) = avatar_spec(code);
    rsx! {
        span { class: "player-avatar avatar-{color} avatar", aria_hidden: "true",
            svg {
                view_box: "0 0 32 32",
                fill: "none",
                stroke: "currentColor",
                stroke_width: "1.7",
                stroke_linecap: "round",
                stroke_linejoin: "round",
                path { d: "{path_data}" }
            }
        }
    }
}

#[component]
fn CardView(card: Option<PrototypeCard>, hidden: bool, small: bool, placeholder: bool) -> Element {
    let size_class = if small { "small" } else { "" };
    if placeholder && card.is_none() {
        return rsx! {
            div { class: "playing-card card-slot {size_class}", aria_hidden: "true" }
        };
    }
    if hidden || card.is_none() {
        return rsx! {
            div { class: "playing-card card-back {size_class}", aria_label: "背面朝上的牌",
                CardArtworkView { card: None, class_name: "" }
            }
        };
    }
    let visible_card = card.expect("card checked above");
    rsx! {
        div {
            class: "playing-card card-front {size_class}",
            "data-rank": "{visible_card.rank}",
            aria_label: "{visible_card.rank} {visible_card.suit.label()}",
            CardArtworkView { card: Some(visible_card), class_name: "" }
        }
    }
}

#[component]
fn CardArtworkView(card: Option<PrototypeCard>, class_name: &'static str) -> Element {
    let platform = use_context::<PlatformContext>();
    let mut failed = use_signal(|| false);

    let file_name = card
        .map(PrototypeCard::asset_file_name)
        .unwrap_or_else(|| CARD_BACK_FILE.to_string());
    let src = platform.services.card_asset_url(&file_name);

    if *failed.read() {
        let fallback_class = if class_name.is_empty() {
            "card-artwork-fallback".to_string()
        } else {
            format!("{class_name} card-artwork-fallback")
        };
        return rsx! {
            span { class: "{fallback_class}", aria_hidden: "true",
                strong { "{card.map(|c| c.rank).unwrap_or(\"CARD\")}" }
                small { "{card.map(|c| c.suit.label()).unwrap_or(\"BACK\")}" }
            }
        };
    }

    rsx! {
        img {
            class: "{class_name}",
            src: "{src}",
            alt: "",
            draggable: "false",
            onerror: move |_| failed.set(true),
        }
    }
}

fn format_point(point: Option<LocalPoint>) -> String {
    match point {
        Some(p) => format!("({:.1}, {:.1}) px", p.x, p.y),
        None => "等待测量…".to_string(),
    }
}
