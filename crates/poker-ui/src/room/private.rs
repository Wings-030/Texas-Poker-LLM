use super::*;

pub(super) fn focus(target: Signal<Option<Rc<MountedData>>>) {
    if let Some(node) = target.peek().clone() {
        spawn(async move {
            let _ = node.set_focus(true).await;
        });
    }
}

#[component]
pub(super) fn Confirm(
    label: String,
    oncancel: EventHandler<()>,
    onaccept: EventHandler<()>,
) -> Element {
    let en = room().en();
    let mut cancel = use_signal(|| None);
    let mut accept = use_signal(|| None);
    // With exactly two choices, Tab and Shift+Tab both move to the other one.
    let cycle = move |event: KeyboardEvent, other| {
        if event.key() == Key::Tab {
            event.prevent_default();
            event.stop_propagation();
            focus(other);
        }
    };
    rsx! {
        div {
            class: "modal-backdrop",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    e.prevent_default();
                    e.stop_propagation();
                    oncancel.call(())
                }
            },
            section {
                class: "modal club-confirm",
                role: "alertdialog",
                aria_modal: "true",
                aria_label: "{label}",
                h2 { "{label}" }
                button {
                    onkeydown: move |e| cycle(e, accept),
                    onmounted: move |e| {
                        cancel.set(Some(e.data()));
                        focus(cancel);
                    },
                    onclick: move |_| oncancel.call(()),
                    if en {
                        "Cancel"
                    } else {
                        "取消"
                    }
                }
                button {
                    class: "primary",
                    onmounted: move |e| accept.set(Some(e.data())),
                    onkeydown: move |e| cycle(e, cancel),
                    onclick: move |_| onaccept.call(()),
                    if en {
                        "Confirm"
                    } else {
                        "确认"
                    }
                }
            }
        }
    }
}

#[component]
pub(super) fn Scene() -> Element {
    rsx! {
        div { class: "club-scene", aria_hidden: "true" }
    }
}
