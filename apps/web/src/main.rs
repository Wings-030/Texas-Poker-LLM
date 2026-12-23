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
impl TableEffects for Web {
    fn sound(&self, _: Cue) {}
    fn play(&self, _: Vec<Presentation>, g: u64) -> session::Task<u64> {
        Box::pin(async move { g })
    }
    fn cancel(&self) {}
}
impl AiGateway for Web {
    fn request(&self, _: Api) -> session::Task<ApiResult<serde_json::Value>> {
        Box::pin(async { Err(Default::default()) })
    }
    fn decision(
        &self,
        _: PokerAiRequest,
        _: Rc<dyn Fn(AiStatusEvent)>,
    ) -> session::Task<ApiResult<DecisionResponse>> {
        Box::pin(async { Err(Default::default()) })
    }
}
impl SaveStore for Web {
    fn load(&self) -> session::Task<StorageResult<SaveDataV1>> {
        Box::pin(async { Ok(Default::default()) })
    }
    fn write(&self, _: SaveDataV1) -> session::Task<StorageResult<()>> {
        Box::pin(async { Ok(()) })
    }
    fn export(&self, _: String) -> StorageResult<()> {
        Err("storage offline".into())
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
