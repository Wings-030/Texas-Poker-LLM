use std::cell::RefCell;
use std::f32::consts::TAU;
use std::future::Future;
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::pin::Pin;
use std::time::Duration;

use dioxus::desktop::wry::http::{header::CONTENT_TYPE, Response, StatusCode};
use dioxus::desktop::{use_asset_handler, Config, LogicalSize, WindowBuilder};
use dioxus::prelude::*;
use poker_ui::{PlatformHandle, PlatformServices, PokerPrototypeApp, SoundCue, SoundSink};
use rodio::{ChannelCount, DeviceSinkBuilder, MixerDeviceSink, Sample, SampleRate, Source};

const SAMPLE_RATE_HZ: u32 = 44_100;

/// Procedural short tone source matching legacy Web Audio frequencies and ~95ms exponential decay.
struct ToneSource {
    frequency_hz: f32,
    triangle: bool,
    sample_index: u32,
    total_samples: u32,
}

impl ToneSource {
    fn from_cue(cue: SoundCue) -> Self {
        let total_samples = ((SAMPLE_RATE_HZ as u64 * u64::from(cue.duration_ms())) / 1000) as u32;
        Self {
            frequency_hz: cue.frequency_hz(),
            triangle: cue.is_triangle(),
            sample_index: 0,
            total_samples: total_samples.max(1),
        }
    }
}

impl Iterator for ToneSource {
    type Item = Sample;

    fn next(&mut self) -> Option<Self::Item> {
        if self.sample_index >= self.total_samples {
            return None;
        }
        let t = self.sample_index as f32 / SAMPLE_RATE_HZ as f32;
        self.sample_index += 1;

        let phase = (t * self.frequency_hz).fract();
        let wave = if self.triangle {
            4.0 * (phase - 0.5).abs() - 1.0
        } else {
            (TAU * phase).sin()
        };

        // Soft 3ms attack avoids clicks; exponential decay mirrors Web Audio 0.085s ramp.
        let attack = (t / 0.003).min(1.0);
        let decay = (0.001_f32 / 0.06_f32).powf((t / 0.085).min(1.0));
        Some(wave * 0.08 * attack * decay)
    }
}

impl Source for ToneSource {
    fn current_span_len(&self) -> Option<usize> {
        Some((self.total_samples - self.sample_index) as usize)
    }

    fn channels(&self) -> ChannelCount {
        NonZero::new(1).expect("mono channel count is non-zero")
    }

    fn sample_rate(&self) -> SampleRate {
        NonZero::new(SAMPLE_RATE_HZ).expect("sample rate is non-zero")
    }

    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f32(
            self.total_samples as f32 / SAMPLE_RATE_HZ as f32,
        ))
    }
}

struct DesktopPlatform {
    audio_sink: RefCell<Option<MixerDeviceSink>>,
    audio_failed: RefCell<bool>,
}

impl DesktopPlatform {
    fn new() -> Self {
        Self {
            audio_sink: RefCell::new(None),
            audio_failed: RefCell::new(false),
        }
    }
}

impl SoundSink for DesktopPlatform {
    fn play(&self, cue: SoundCue) {
        if *self.audio_failed.borrow() {
            return;
        }
        let mut sink_slot = self.audio_sink.borrow_mut();
        if sink_slot.is_none() {
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    *sink_slot = Some(sink);
                }
                Err(_) => {
                    *self.audio_failed.borrow_mut() = true;
                    return;
                }
            }
        }
        if let Some(sink) = sink_slot.as_ref() {
            sink.mixer().add(ToneSource::from_cue(cue));
        }
    }
}

impl PlatformServices for DesktopPlatform {
    fn platform_name(&self) -> &'static str {
        "Windows Desktop (WebView2 + Rodio)"
    }

    fn sleep_ms(&self, ms: u32) -> Pin<Box<dyn Future<Output = ()>>> {
        Box::pin(tokio::time::sleep(Duration::from_millis(u64::from(ms))))
    }
}

fn resolve_cards_dir() -> PathBuf {
    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            let packaged = exe_dir.join("public").join("cards");
            if packaged.is_dir() {
                return packaged;
            }
        }
    }
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("public")
        .join("cards")
}

fn is_safe_asset_filename(name: &str) -> bool {
    !name.is_empty()
        && !name.contains("..")
        && !name.contains('/')
        && !name.contains('\\')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

fn content_type_for(file_name: &str) -> &'static str {
    if file_name.ends_with(".svg") {
        "image/svg+xml"
    } else if file_name.ends_with(".png") {
        "image/png"
    } else {
        "application/octet-stream"
    }
}

#[component]
fn DesktopApp() -> Element {
    let cards_dir = use_hook(resolve_cards_dir);
    use_asset_handler("cards", move |request, responder| {
        let path = request.uri().path();
        let file_name = path.strip_prefix("/cards/").unwrap_or("");
        if !is_safe_asset_filename(file_name) {
            let _ = Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Vec::new())
                .map(|resp| responder.respond(resp));
            return;
        }
        let full_path = cards_dir.join(file_name);
        match std::fs::read(&full_path) {
            Ok(bytes) => {
                if let Ok(resp) = Response::builder()
                    .status(StatusCode::OK)
                    .header(CONTENT_TYPE, content_type_for(file_name))
                    .body(bytes)
                {
                    responder.respond(resp);
                }
            }
            Err(_) => {
                if let Ok(resp) = Response::builder()
                    .status(StatusCode::NOT_FOUND)
                    .body(Vec::new())
                {
                    responder.respond(resp);
                }
            }
        }
    });

    let platform = use_hook(|| PlatformHandle::new(DesktopPlatform::new()));

    rsx! {
        PokerPrototypeApp { platform }
    }
}

fn main() {
    let window = WindowBuilder::new()
        .with_title("Texas Hold’em LLM · P0 Desktop Prototype")
        .with_inner_size(LogicalSize::new(1360.0, 880.0))
        .with_min_inner_size(LogicalSize::new(960.0, 680.0));

    let config = Config::new().with_window(window);

    dioxus::LaunchBuilder::desktop()
        .with_cfg(config)
        .launch(DesktopApp);
}
