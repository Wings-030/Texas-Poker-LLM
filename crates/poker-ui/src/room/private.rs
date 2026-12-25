use super::*;

#[component]
pub(super) fn Confirm(
    label: String,
    oncancel: EventHandler<()>,
    onaccept: EventHandler<()>,
) -> Element {
    let en = room().en();
    rsx! {
        div {
            class: "modal-backdrop",
            onkeydown: move |e| {
                if e.key() == Key::Escape {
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
                    onmounted: move |e| async move {
                        let _ = e.set_focus(true).await;
                    },
                    onclick: move |_| oncancel.call(()),
                    if en {
                        "Cancel"
                    } else {
                        "取消"
                    }
                }
                button { class: "primary", onclick: move |_| onaccept.call(()),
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
