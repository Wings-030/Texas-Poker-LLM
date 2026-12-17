use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;

use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;
use poker_ui::{PlatformHandle, PlatformServices, PokerPrototypeApp, SoundCue, SoundSink};
use web_sys::{AudioContext, OscillatorType};

struct WebPlatform {
    audio_ctx: RefCell<Option<AudioContext>>,
}

impl WebPlatform {
    fn new() -> Self {
        Self {
            audio_ctx: RefCell::new(None),
        }
    }

    fn ensure_audio_context(&self) -> Option<AudioContext> {
        let mut slot = self.audio_ctx.borrow_mut();
        if slot.is_none() {
            *slot = AudioContext::new().ok();
        }
        slot.clone()
    }
}

impl SoundSink for WebPlatform {
    fn play(&self, cue: SoundCue) {
        let Some(ctx) = self.ensure_audio_context() else {
            return;
        };
        let _ = ctx.resume();

        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(gain) = ctx.create_gain() else {
            return;
        };

        osc.set_type(if cue.is_triangle() {
            OscillatorType::Triangle
        } else {
            OscillatorType::Sine
        });
        osc.frequency().set_value(cue.frequency_hz());

        let now = ctx.current_time();
        let _ = gain.gain().set_value_at_time(0.045, now);
        let _ = gain
            .gain()
            .exponential_ramp_to_value_at_time(0.001, now + 0.085);

        if osc.connect_with_audio_node(&gain).is_err() {
            return;
        }
        if gain.connect_with_audio_node(&ctx.destination()).is_err() {
            return;
        }

        let _ = osc.start();
        let _ = osc.stop_with_when(now + f64::from(cue.duration_ms()) / 1000.0);
    }
}

impl PlatformServices for WebPlatform {
    fn platform_name(&self) -> &'static str {
        "Web (Dioxus WASM)"
    }

    fn sleep_ms(&self, ms: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        Box::pin(TimeoutFuture::new(ms))
    }
}

#[component]
fn WebApp() -> Element {
    let platform = use_hook(|| PlatformHandle::new(WebPlatform::new()));

    rsx! {
        PokerPrototypeApp { platform }
    }
}

fn main() {
    dioxus::launch(WebApp);
}
