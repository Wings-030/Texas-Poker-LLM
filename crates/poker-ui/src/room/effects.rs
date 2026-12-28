use super::*;

/// Own a single live timer for this page, including when settings change
/// without advancing the game generation.
pub(super) fn use_scheduler(app: Room) {
    let mut pending = use_signal(|| None::<dioxus::dioxus_core::Task>);
    let wake = use_memo(move || {
        if (app.modal)().is_some() || app.replacement.read().is_some() || (app.page)() != Page::Game
        {
            None
        } else {
            app.session.read().next_wake()
        }
    });
    use_effect(move || {
        let next = wake();
        if let Some(task) = pending.write().take() {
            task.cancel();
        }
        let Some(next) = next else { return };
        let io = app.io();
        pending.set(Some(spawn(async move {
            io.wait(next.delay_ms).await;
            if *app.page.peek() != Page::Game
                || app.modal.peek().is_some()
                || app.replacement.peek().is_some()
                || app.session.peek().next_wake() != Some(next)
            {
                return;
            }
            match next.kind {
                WakeKind::NextHand => app.next(next.generation),
                WakeKind::AskAi => {
                    app.send(Command::Ask(format!("{}-{}", io.now(), next.generation)))
                }
            }
        })));
    });
}

impl Room {
    pub(super) fn flush(mut self) {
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

    pub(super) fn run_effects(mut self, out: Effects) {
        let io = self.io();
        if out.save {
            self.queue.write().enqueue(self.session.peek().data());
            self.flush()
        }
        if !out.presentation.is_empty() || out.talk.is_some() {
            self.talk.set(out.talk)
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
                if self.session.peek().generation() == gen && self.session.peek().ticket().is_some()
                {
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
            motion::present(self, out.presentation, gen)
        }
    }
}
