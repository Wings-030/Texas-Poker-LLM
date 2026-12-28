use super::*;

fn commit(app: Room, gen: u64, m: Move) {
    if app.session.peek().generation() == gen
        && app.modal.peek().is_none()
        && app.replacement.peek().is_none()
    {
        app.send(Command::Human(m));
    }
}

fn wager(l: &LegalActions, n: Chips) -> Option<Move> {
    if l.can_all_in && n == l.max_raise_to {
        return Some(Move::AllIn);
    }
    if n < l.min_raise_to? || n > l.max_raise_to {
        return None;
    }
    if l.can_bet {
        Some(Move::BetTo(n))
    } else if l.can_raise {
        Some(Move::RaiseTo(n))
    } else {
        None
    }
}

#[component]
pub(super) fn Actions(gen: u64) -> Element {
    let app = room();
    let en = app.en();
    let t = move |s: &'static str| tr(en, s);
    let state = app.session.read();
    let Some(g) = state.game() else {
        return rsx! {};
    };
    let Ok(l) = g.legal() else { return rsx! {} };
    let hero = &g.players()[0];
    let stack = hero.chips;
    let paid = hero.street_bet;
    let pot = g.pot();
    let max = l.max_raise_to;
    let min = l.min_raise_to.unwrap_or(max).min(max);
    let mut entry = use_signal(move || min.to_string());
    let mut trigger = use_signal(|| None);
    let mut confirm = use_signal(|| false);
    let parsed = entry().parse::<u64>().ok();
    let target = parsed.unwrap_or(0);
    let full = l.can_bet || l.can_raise;
    let action = if full {
        parsed.and_then(|n| wager(&l, n))
    } else {
        l.can_all_in.then_some(Move::AllIn)
    };
    let label = match action {
        Some(Move::AllIn) => format!("{} {}", t("全下"), amount(stack)),
        _ => format!(
            "{} {}",
            match (en, l.can_bet) {
                (true, true) => "Bet",
                (true, false) => "Raise to",
                (false, true) => "下注",
                (false, false) => "加注至",
            },
            if action.is_none() {
                "—".into()
            } else {
                amount(target)
            }
        ),
    };
    rsx! {
        section { class: "club-actions",
            if full {
                div { class: "club-editor",
                    for (k, name) in [
                        (0, if en { "Min" } else { "最小" }),
                        (2, "½"),
                        (3, "¾"),
                        (4, t("底池")),
                        (5, t("全下")),
                    ]
                    {
                        button {
                            onclick: move |_| {
                                let n = if k == 5 {
                                    max
                                } else {
                                    (paid + l.to_call + ((pot + l.to_call) * k + 2) / 4).clamp(min, max)
                                };
                                entry.set(n.to_string());
                            },
                            "{name}"
                        }
                    }
                    input {
                        r#type: "range",
                        aria_label: t("下注滑块"),
                        min: "{min}",
                        max: "{max}",
                        value: "{target.clamp(min,max)}",
                        oninput: move |e| entry.set(e.value()),
                    }
                    input {
                        r#type: "text",
                        inputmode: "numeric",
                        aria_label: t("下注金额"),
                        aria_invalid: "{action.is_none()}",
                        value: "{entry}",
                        oninput: move |e| entry.set(e.value()),
                    }
                }
                if action.is_none() {
                    small { role: "alert", "{t(\"下注金额\")} · {min} – {max}" }
                }
            }
            div { class: "club-buttons",
                button {
                    disabled: !l.can_fold,
                    onclick: move |_| commit(app, gen, Move::Fold),
                    "{t(\"弃牌\")}"
                }
                if l.can_check {
                    button { onclick: move |_| commit(app, gen, Move::Check), "{t(\"过牌\")}" }
                } else if l.can_call {
                    button { onclick: move |_| commit(app, gen, Move::Call),
                        "{t(\"跟注\")} {amount(l.to_call)}"
                    }
                }
                if full || l.can_all_in {
                    button {
                        class: "primary",
                        onmounted: move |e| trigger.set(Some(e.data())),
                        disabled: action.is_none(),
                        onclick: move |_| match action {
                            Some(Move::AllIn) => confirm.set(true),
                            Some(m) => commit(app, gen, m),
                            None => {}
                        },
                        "{label}"
                    }
                }
            }
            if confirm() {
                private::Confirm {
                    label: format!("{} {}?", t("全下"), amount(stack)),
                    oncancel: move |_| {
                        confirm.set(false);
                        private::focus(trigger);
                    },
                    onaccept: move |_| {
                        confirm.set(false);
                        commit(app, gen, Move::AllIn)
                    },
                }
            }
        }
    }
}

#[test]
fn only_full_raises_or_explicit_all_in() {
    let mut l = LegalActions {
        can_all_in: true,
        can_bet: false,
        can_call: true,
        can_raise: true,
        can_fold: true,
        can_check: false,
        min_raise_to: Some(600),
        max_raise_to: 4900,
        to_call: 300,
    };
    assert!(matches!(wager(&l, 600), Some(Move::RaiseTo(600))));
    assert!(wager(&l, 599).is_none());
    assert!(wager(&l, 4901).is_none());
    assert!(matches!(wager(&l, 4900), Some(Move::AllIn)));
    l.can_raise = false;
    l.can_all_in = false;
    assert!(wager(&l, 4900).is_none());
    l.max_raise_to = 300;
    l.can_all_in = true;
    assert!(matches!(wager(&l, 300), Some(Move::AllIn)));
}
