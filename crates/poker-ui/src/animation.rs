use std::collections::HashMap;
use std::rc::Rc;

use dioxus::html::geometry::PixelsRect;
use dioxus::prelude::MountedData;

/// Logical anchor targets measured via `MountedEvent::get_client_rect()`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AnchorKey {
    AnimationLayer,
    Pot,
    Deck,
    Board,
    Slot(usize),
    Seat(String),
    ChipCount(String),
    SeatBet(String),
}

/// Center point converted into `.table-animation-layer` local CSS pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LocalPoint {
    pub x: f64,
    pub y: f64,
}

/// Cached local geometry for diagnostics and coordinate-driven RSX chip flights.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayoutSnapshot {
    pub layer_width: f64,
    pub layer_height: f64,
    pub points: HashMap<AnchorKey, LocalPoint>,
}

impl LayoutSnapshot {
    pub fn point(&self, key: &AnchorKey) -> Option<LocalPoint> {
        self.points.get(key).copied()
    }
}

/// Declarative RSX chip flight item rendered inside `.table-animation-layer`.
#[derive(Debug, Clone, PartialEq)]
pub struct FlyingChip {
    pub id: u64,
    pub from: LocalPoint,
    pub to: LocalPoint,
    pub duration_ms: u32,
    pub delay_ms: u32,
    pub chip_count: usize,
    pub strong: bool,
    pub end_rotation_deg: f64,
}

impl FlyingChip {
    /// Builds inline CSS custom properties driving pure-CSS `transform` + `opacity` `@keyframes`.
    pub fn inline_style(&self) -> String {
        let mid_x = self.from.x + (self.to.x - self.from.x) * 0.56;
        let mid_y = self.from.y + (self.to.y - self.from.y) * 0.42 - 22.0;
        let mid_rot = self.end_rotation_deg * 0.6;
        format!(
            "--from-x: {:.1}px; --from-y: {:.1}px; --mid-x: {:.1}px; --mid-y: {:.1}px; --to-x: {:.1}px; --to-y: {:.1}px; --duration: {}ms; --delay: {}ms; --mid-rot: {:.1}deg; --end-rot: {:.1}deg;",
            self.from.x,
            self.from.y,
            mid_x,
            mid_y,
            self.to.x,
            self.to.y,
            self.duration_ms,
            self.delay_ms,
            mid_rot,
            self.end_rotation_deg,
        )
    }
}

/// Converts a viewport client rect into a center point relative to `layer_rect`.
pub fn rect_center_relative_to(layer_rect: &PixelsRect, target_rect: &PixelsRect) -> LocalPoint {
    LocalPoint {
        x: (target_rect.origin.x + target_rect.size.width * 0.5) - layer_rect.origin.x,
        y: (target_rect.origin.y + target_rect.size.height * 0.5) - layer_rect.origin.y,
    }
}

/// Measures all registered `MountedData` handles without holding any Dioxus signal guards.
pub async fn measure_layout(anchors: Vec<(AnchorKey, Rc<MountedData>)>) -> Option<LayoutSnapshot> {
    let layer_handle = anchors
        .iter()
        .find(|(key, _)| *key == AnchorKey::AnimationLayer)
        .map(|(_, data)| Rc::clone(data))?;

    let layer_rect = layer_handle.get_client_rect().await.ok()?;
    let mut snapshot = LayoutSnapshot {
        layer_width: layer_rect.size.width,
        layer_height: layer_rect.size.height,
        points: HashMap::with_capacity(anchors.len()),
    };

    for (key, handle) in anchors {
        if key == AnchorKey::AnimationLayer {
            continue;
        }
        if let Ok(rect) = handle.get_client_rect().await {
            snapshot
                .points
                .insert(key, rect_center_relative_to(&layer_rect, &rect));
        }
    }

    Some(snapshot)
}

/// Mirrors `chipCount` in `src/utils/tableAnimations.ts`.
pub fn chip_stack_count(amount: u64, big_blind: u64, strong: bool) -> usize {
    if strong {
        return 5;
    }
    let blinds = amount as f64 / big_blind.max(1) as f64;
    if blinds >= 12.0 {
        5
    } else if blinds >= 5.0 {
        3
    } else if blinds >= 2.0 {
        2
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dioxus::html::geometry::euclid::{Point2D, Rect, Size2D};

    #[test]
    fn converts_viewport_rects_to_animation_layer_local_center() {
        let layer: PixelsRect = Rect::new(Point2D::new(120.0, 80.0), Size2D::new(900.0, 420.0));
        let target: PixelsRect = Rect::new(Point2D::new(520.0, 260.0), Size2D::new(100.0, 40.0));
        let local = rect_center_relative_to(&layer, &target);
        assert!((local.x - 450.0).abs() < 1e-6);
        assert!((local.y - 200.0).abs() < 1e-6);
    }

    #[test]
    fn flying_chip_style_populates_transform_variables() {
        let chip = FlyingChip {
            id: 1,
            from: LocalPoint { x: 100.0, y: 300.0 },
            to: LocalPoint { x: 400.0, y: 180.0 },
            duration_ms: 420,
            delay_ms: 0,
            chip_count: 3,
            strong: false,
            end_rotation_deg: 8.0,
        };
        let style = chip.inline_style();
        assert!(style.contains("--from-x: 100.0px;"));
        assert!(style.contains("--to-x: 400.0px;"));
        assert!(style.contains("--duration: 420ms;"));
    }
}
