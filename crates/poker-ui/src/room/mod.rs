use crate::{
    avatar::avatar,
    i18n::{game_text, tr},
};
use dioxus::dioxus_core::spawn_forever;
use dioxus::prelude::*;
use poker_core::*;
use poker_protocol::{card_text, characters};
use poker_session::*;
use serde_json::{json, Value};
use std::rc::Rc;
mod archive;
mod home;
mod motion;
mod settings;
mod table;
use archive::{Replay, Stats};
use home::Home;
use settings::SettingsModal;
use table::Table;

pub trait Platform: AiGateway + Clock + DeckSource + SaveStore + TableEffects {
    fn unlock_audio(&self);
    fn reduced_motion(&self) -> bool;
    fn language(&self, en: bool);
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Home,
    Game,
    Stats,
    Replay,
}
#[derive(Clone, Copy)]
struct Room {
    motion: motion::Motion,
    session: Signal<GameSession>,
    page: Signal<Page>,
    modal: Signal<bool>,
    platform: Signal<Rc<dyn Platform>>,
    queue: Signal<SaveQueue>,
    notice: Signal<String>,
    status: Signal<String>,
    talk: Signal<Option<(String, String)>>,
    loading: Signal<bool>,
    failed: Signal<bool>,
}
impl Room {
    fn io(self) -> Rc<dyn Platform> {
        self.platform.peek().clone()
    }
    fn prefs(self) -> Preferences {
        self.session.read().data().settings.clone()
    }
    fn en(self) -> bool {
        self.prefs().language == "en"
    }
    fn open(mut self, page: Page) {
        if *self.page.peek() == page {
            return;
        }
        if page == Page::Game {
            if !self.session.peek().can_resume() {
                return;
            }
            self.send(Command::Resume)
        } else if *self.page.peek() == Page::Game {
            self.send(Command::Suspend)
        }
        self.page.set(page)
    }
    fn update(self, f: impl FnOnce(&mut Preferences)) {
        let mut p = self.prefs();
        f(&mut p);
        self.send(Command::Settings(p))
    }
    fn export(mut self) {
        let result = self.session.peek().data().encode();
        if result.is_err() || self.io().export(result.unwrap()).is_err() {
            self.notice.set(tr(self.en(), "导出失败").into())
        }
    }
    fn flush(mut self) {
        spawn_forever(async move {
            loop {
                let Some((rev, snapshot)) = self.queue.write().begin() else {
                    break;
                };
                let result = self.io().write(snapshot).await;
                self.queue.write().finish(rev, result);
            }
        });
    }
    fn send(mut self, cmd: Command) {
        let io = self.io();
        let reset = matches!(
            cmd,
            Command::Start(..) | Command::Suspend | Command::Import(_) | Command::Next(..)
        );
        let bets = motion::bets(self);
        let result = self.session.write().dispatch(cmd, io.now(), || io.random());
        let Ok(out) = result else {
            self.notice.set(
                if self.en() {
                    "Invalid game settings or action"
                } else {
                    "牌局配置或行动无效"
                }
                .into(),
            );
            return;
        };
        if reset {
            self.talk.set(None);
            self.status.set(String::new());
            self.motion.clear()
        }
        if out.save {
            self.queue
                .write()
                .enqueue(self.session.peek().data().clone());
            self.flush()
        }
        if let Some(t) = out.talk {
            self.talk.set(Some(t))
        }
        for api in [out.cancel.map(Api::Cancel), out.stale.map(Api::Stale)]
            .into_iter()
            .flatten()
        {
            let task = io.request(api);
            spawn_forever(async move {
                let _ = task.await;
            });
        }
        let gen = self.session.peek().generation();
        if let Some(request) = out.request {
            let t = self.session.peek().ticket().unwrap();
            self.status.set("requesting".into());
            let cb = Rc::new(move |event: poker_protocol::AiStatusEvent| {
                if self.session.peek().generation() == gen {
                    let mut status = self.status;
                    status.set(event.status)
                }
            });
            spawn_forever(async move {
                let r = io.decision(request, cb).await;
                match r {
                    Ok(r) if r.identity == t.id => self.send(Command::Answer(t, Box::new(r))),
                    _ => self.send(Command::Offline(t)),
                }
            });
        } else if !out.presentation.is_empty() {
            motion::present(self, out.presentation, gen, bets)
        }
    }
    fn start(mut self, cfg: TableConfig) {
        let io = self.io();
        if let Ok(deck) = io.deck() {
            let gen = self.session.peek().generation();
            self.send(Command::Start(cfg, format!("game-{}", io.now()), deck));
            if self.session.peek().generation() != gen {
                self.page.set(Page::Game)
            }
        }
    }
    fn next(self, gen: u64) {
        if let Ok(deck) = self.io().deck() {
            self.send(Command::Next(gen, deck))
        }
    }
    fn load(mut self) {
        self.loading.set(true);
        spawn_forever(async move {
            match self
                .io()
                .load()
                .await
                .and_then(|d| GameSession::load(d).map_err(|_| "Invalid save".into()))
            {
                Ok(s) => {
                    self.session.set(s);
                    self.queue.write().loaded();
                    self.failed.set(false)
                }
                Err(_) => self.failed.set(true),
            }
            self.loading.set(false)
        });
    }
}
fn room() -> Room {
    use_context::<Room>()
}

#[component]
pub fn PokerApp() -> Element {
    let platform = use_context::<Rc<dyn Platform>>();
    let mut app = Room {
        motion: motion::use_motion(),
        session: use_signal(|| GameSession::load(Default::default()).unwrap()),
        page: use_signal(|| Page::Home),
        modal: use_signal(|| false),
        platform: use_signal(|| platform),
        queue: use_signal(SaveQueue::default),
        notice: use_signal(String::new),
        status: use_signal(String::new),
        talk: use_signal(|| None),
        loading: use_signal(|| true),
        failed: use_signal(|| false),
    };
    use_context_provider(|| app);
    use_hook(move || app.load());
    let p = app.prefs();
    let en = p.language == "en";
    let t = move |s: &'static str| tr(en, s);
    app.io().language(en);
    let page = *app.page.read();
    let ready = app.session.read().can_resume();
    let css = include_str!("../styles.css");
    let anim = if p.animation { "animations" } else { "" };
    rsx! {
        style { "{css}" }
        if (app.loading)() {
            main { class: "fatal-error", "{t(\"正在读取存档…\")}" }
        } else if (app.failed)() {
            main { class: "fatal-error",
                h1 { "{t(\"无法读取存档\")}" }
                button { onclick: move |_| app.load(), "{t(\"重试\")}" }
            }
        } else {
            div { class: "app card-style-{p.card_style} {anim}",
                onclick: move |_| app.io().unlock_audio(),
                header { class: "site-header",
                    button {
                        class: "brand",
                        onclick: move |_| app.open(Page::Home),
                        span { "♠" }
                        strong { "Texas Hold’em LLM" }
                    }
                    nav {
                        for (id, label) in [
                            (Page::Home, "主页"),
                            (Page::Game, "牌桌"),
                            (Page::Stats, "统计"),
                            (Page::Replay, "历史复盘"),
                        ]
                        {
                            button {
                                class: if id == page { "active" } else { "" },
                                disabled: id == Page::Game && !ready,
                                onclick: move |_| app.open(id),
                                "{t(label)}"
                            }
                        }
                    }
                    div { class: "header-actions",
                        div { class: "language-switch",
                            for (lng, label) in [("zh", "中"), ("en", "EN")] {
                                button {
                                    class: if lng == p.language { "active" } else { "" },
                                    onclick: move |_| app.update(|p| p.language = lng.into()),
                                    "{label}"
                                }
                            }
                        }
                        button {
                            class: "header-settings",
                            onclick: move |_| app.modal.set(true),
                            aria_label: t("偏好设置"),
                            "⚙ "
                            span { "{t(\"偏好设置\")}" }
                        }
                    }
                }
                if app.queue.read().failure.is_some() {
                    aside { class: "storage-error", role: "alert",
                        p {
                            "{t(\"自动保存失败。请重试，或导出当前进度后再关闭页面。\")}"
                        }
                        button {
                            onclick: move |_| {
                                app.queue.write().retry();
                                app.flush()
                            },
                            "{t(\"重试\")}"
                        }
                        button { onclick: move |_| app.export(), "{t(\"导出存档\")}" }
                    }
                }
                ErrorBoundary {
                    handle_error: move |_| rsx! {
                        main { class: "fatal-error", "{t(\"牌桌暂时无法显示\")}" }
                    },
                    match page {
                        Page::Home => rsx! {
                            Home {}
                        },
                        Page::Game => rsx! {
                            Table {}
                        },
                        Page::Stats => rsx! {
                            Stats {}
                        },
                        Page::Replay => rsx! {
                            Replay {}
                        },
                    }
                }
                if (app.modal)() {
                    SettingsModal {}
                }
                if !app.notice.read().is_empty() {
                    button {
                        class: "toast",
                        onclick: move |_| app.notice.set(String::new()),
                        "{app.notice}"
                    }
                }
            }
        }
    }
}
