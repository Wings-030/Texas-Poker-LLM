use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

/// Prototype sound cues mirroring legacy `src/utils/sound.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoundCue {
    /// 360 Hz sine wave (~95ms exponential decay) — player bet/raise.
    ChipBet,
    /// 420 Hz sine wave (~95ms exponential decay) — bets swept to pot.
    ChipsToPot,
    /// 520 Hz triangle wave (~95ms exponential decay) — pot award / audio test.
    WinPot,
}

impl SoundCue {
    pub const fn frequency_hz(self) -> f32 {
        match self {
            Self::ChipBet => 360.0,
            Self::ChipsToPot => 420.0,
            Self::WinPot => 520.0,
        }
    }

    pub const fn is_triangle(self) -> bool {
        matches!(self, Self::WinPot)
    }

    pub const fn duration_ms(self) -> u32 {
        95
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::ChipBet => "加注筹码音 (360Hz)",
            Self::ChipsToPot => "收池筹码音 (420Hz)",
            Self::WinPot => "获胜提示音 (520Hz 三角波)",
        }
    }
}

/// Platform audio abstraction implemented separately by `poker-web` (`web-sys`)
/// and `poker-desktop` (`rodio`).
pub trait SoundSink {
    fn play(&self, cue: SoundCue);
}

/// Platform capabilities injected by `apps/web` and `apps/desktop` into `poker-ui`.
///
/// Keeping timers, audio, and asset URLs behind this trait ensures `poker-ui` stays
/// 100% platform-agnostic with no `web-sys`, `tokio`, or `rodio` dependencies.
pub trait PlatformServices: SoundSink {
    fn platform_name(&self) -> &'static str;

    fn sleep_ms(&self, ms: u32) -> Pin<Box<dyn Future<Output = ()>>>;

    fn card_asset_url(&self, file_name: &str) -> String {
        format!("/cards/{file_name}")
    }
}

/// Pointer-comparable handle passed as a Dioxus component prop.
#[derive(Clone)]
pub struct PlatformHandle(pub Rc<dyn PlatformServices>);

impl PlatformHandle {
    pub fn new<P: PlatformServices + 'static>(platform: P) -> Self {
        Self(Rc::new(platform))
    }
}

impl PartialEq for PlatformHandle {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

#[cfg(test)]
mod tests {
    use super::SoundCue;

    #[test]
    fn sound_cue_frequencies_match_legacy_contract() {
        assert_eq!(SoundCue::ChipBet.frequency_hz(), 360.0);
        assert!(!SoundCue::ChipBet.is_triangle());
        assert_eq!(SoundCue::ChipsToPot.frequency_hz(), 420.0);
        assert!(!SoundCue::ChipsToPot.is_triangle());
        assert_eq!(SoundCue::WinPot.frequency_hz(), 520.0);
        assert!(SoundCue::WinPot.is_triangle());
        assert_eq!(SoundCue::WinPot.duration_ms(), 95);
    }
}
