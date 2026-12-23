use super::*;
use std::cell::OnceCell;
use web_sys::{AudioContext, OscillatorType};
thread_local! {static AUDIO:OnceCell<AudioContext>=const{OnceCell::new()};}
pub fn unlock() {
    AUDIO.with(|cell| {
        if cell.get().is_none() {
            if let Ok(ctx) = AudioContext::new() {
                let _ = cell.set(ctx);
            }
        }
        if let Some(ctx) = cell.get() {
            let _ = ctx.resume();
        }
    });
}
fn tone(ctx: &AudioContext, cue: Cue) -> std::result::Result<(), wasm_bindgen::JsValue> {
    let osc = ctx.create_oscillator()?;
    let gain = ctx.create_gain()?;
    let hz = match cue {
        Cue::Deal => 260.,
        Cue::Bet => 360.,
        Cue::Pot => 420.,
        Cue::Flip => 300.,
        Cue::Fold => 190.,
        Cue::Win => 520.,
    };
    if cue == Cue::Win {
        osc.set_type(OscillatorType::Triangle)
    }
    osc.frequency().set_value(hz);
    let now = ctx.current_time();
    gain.gain()
        .set_value_at_time(0.085, now)?
        .exponential_ramp_to_value_at_time(0.0001, now + 0.095)?;
    osc.connect_with_audio_node(&gain)?;
    gain.connect_with_audio_node(&ctx.destination())?;
    osc.start()?;
    osc.stop_with_when(now + 0.095)
}
impl TableEffects for Web {
    fn sound(&self, cue: Cue) {
        AUDIO.with(|cell| {
            if let Some(ctx) = cell.get() {
                let _ = tone(ctx, cue);
            }
        })
    }
    fn play(&self, _: Vec<Presentation>, generation: u64) -> session::Task<u64> {
        Box::pin(async move { generation })
    }
    fn cancel(&self) {}
}
