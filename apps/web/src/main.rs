mod audio;
mod gateway;
mod storage;
use dioxus::prelude::*;
use poker_protocol::*;
use poker_session::{self as session, *};
use poker_ui::Platform;
use std::rc::Rc;
struct Web;
impl DeckSource for Web {
    fn random(&self) -> f64 {
        js_sys::Math::random()
    }
}
impl Clock for Web {
    fn now(&self) -> u64 {
        js_sys::Date::now() as u64
    }
    fn wait(&self, ms: u32) -> session::Task<()> {
        Box::pin(gloo_timers::future::TimeoutFuture::new(ms))
    }
}
impl Platform for Web {
    fn unlock_audio(&self) {
        audio::unlock()
    }
    fn reduced_motion(&self) -> bool {
        web_sys::window()
            .and_then(|w| {
                w.match_media("(prefers-reduced-motion: reduce)")
                    .ok()
                    .flatten()
            })
            .is_some_and(|m| m.matches())
    }
    fn language(&self, en: bool) {
        if let Some(doc) = web_sys::window().and_then(|w| w.document()) {
            doc.set_title(if en {
                "Texas Hold’em LLM"
            } else {
                "德州扑克 · Texas Hold’em LLM"
            });
            if let Some(root) = doc.document_element() {
                let _ = root.set_attribute("lang", if en { "en" } else { "zh-CN" });
            }
        }
    }
}
#[component]
fn WebApp() -> Element {
    use_context_provider(|| Rc::new(Web) as Rc<dyn Platform>);
    rsx! {poker_ui::PokerApp{}}
}
fn main() {
    dioxus::launch(WebApp);
}
