use super::*;

#[component]
pub(super) fn Confirm(
    label: String,
    oncancel: EventHandler<()>,
    onaccept: EventHandler<()>,
) -> Element {
    let en = room().en();
    rsx! {
        div { class:"modal-backdrop", onkeydown:move |e| if e.key()==Key::Escape {oncancel.call(())},
            section { class:"modal club-confirm", role:"alertdialog", aria_modal:"true", aria_label:"{label}",
                h2 {"{label}"}
                button { onmounted:move |e|async move{let _=e.set_focus(true).await;}, onclick:move |_|oncancel.call(()),
                    if en {"Cancel"} else {"取消"}
                }
                button { class:"primary",onclick:move |_|onaccept.call(()),
                    if en {"Confirm"} else {"确认"}
                }
            }
        }
    }
}

#[component]
pub(super) fn Scene() -> Element {
    rsx! {
        div {class:"club-scene", aria_hidden:"true",
            div {class:"club-window",
                for i in 0..16 {
                    i { style:"height:{20+(i*53+7)%49}%;left:{i*7}%;width:{6+i%4}%;" }
                }
            }
            div {class:"club-light"}
        }
        div {class:"welcome",aria_hidden:"true",
            Actor { code:"LP" }
            div { class:"welcome-table", i{} i{} }
            div { class:"welcome-chair" }
        }
    }
}

#[component]
pub(super) fn Actor(code: String) -> Element {
    rsx! {
        div { class:"club-actor", "data-role":"{code}", aria_hidden:"true",
            div { class:"jacket", i{} b{} }
            div { class:"sleeve left" }
            div { class:"sleeve right" }
            div { class:"portrait",
                if code=="LP" {
                    div {class:"lamp-neck", i{}}
                    div {class:"shade"}
                } else {
                    {avatar(&code,"club-symbol")}
                }
            }
        }
    }
}
