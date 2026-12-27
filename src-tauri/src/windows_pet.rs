//! 2D desktop-pet geometry for Windows, shared by snaps, resize animations,
//! cross-monitor dragging, hit-testing and cosmetic pulses.
//! Pure calculations are compiled on every host for regression tests.
use serde::{Deserialize, Serialize};
use tauri::{LogicalPosition, LogicalSize, Monitor, PhysicalPosition, PhysicalSize};

pub(crate) const PET_SIZE_SMALL: f64 = 76.0;
pub(crate) const PET_SIZE_MEDIUM: f64 = 96.0;
pub(crate) const PET_SIZE_LARGE: f64 = 120.0;
pub(crate) const DEFAULT_PET_MARGIN: f64 = 24.0;
pub(crate) const SNAP_THRESHOLD: f64 = 16.0;
pub(crate) const SNAP_MARGIN: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PetSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl PetSize {
    pub(crate) const fn logical_size(self) -> f64 {
        match self {
            PetSize::Small => PET_SIZE_SMALL,
            PetSize::Medium => PET_SIZE_MEDIUM,
            PetSize::Large => PET_SIZE_LARGE,
        }
    }

    pub(crate) fn from_str_lossy(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "small" => PetSize::Small,
            "large" => PetSize::Large,
            _ => PetSize::Medium,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PetPosition {
    pub x: f64,
    pub y: f64,
}

pub(crate) fn normalize_ratio(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}

pub(crate) fn normalize_pet_position(pos: PetPosition) -> PetPosition {
    PetPosition {
        x: normalize_ratio(pos.x, 1.0),
        y: normalize_ratio(pos.y, 1.0),
    }
}

pub(crate) fn sanitize_pet_size(value: f64) -> f64 {
    if !value.is_finite() {
        return PET_SIZE_MEDIUM;
    }
    value.clamp(PET_SIZE_SMALL, PET_SIZE_LARGE)
}

/// Default resting position: bottom-right corner inset by `DEFAULT_PET_MARGIN`
/// from the work-area right and bottom (above taskbar) edges.
pub(crate) fn default_position_for_area(
    work_width: f64,
    work_height: f64,
    pet_size: f64,
) -> PetPosition {
    let travel_x = (work_width - pet_size).max(0.0);
    let travel_y = (work_height - pet_size).max(0.0);
    let x = if travel_x > 0.0 {
        ((travel_x - DEFAULT_PET_MARGIN).max(0.0) / travel_x).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let y = if travel_y > 0.0 {
        ((travel_y - DEFAULT_PET_MARGIN).max(0.0) / travel_y).clamp(0.0, 1.0)
    } else {
        1.0
    };
    PetPosition { x, y }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WorkAreaRect {
    pub left: f64,
    pub top: f64,
    pub width: f64,
    pub height: f64,
    pub scale_factor: f64,
}

impl WorkAreaRect {
    pub fn from_monitor(monitor: &Monitor) -> Self {
        let scale = monitor.scale_factor();
        let area = monitor.work_area();
        Self {
            left: area.position.x as f64 / scale,
            top: area.position.y as f64 / scale,
            width: area.size.width as f64 / scale,
            height: area.size.height as f64 / scale,
            scale_factor: scale,
        }
    }

    pub fn physical_bounds(self) -> (f64, f64, f64, f64) {
        let left = self.left * self.scale_factor;
        let top = self.top * self.scale_factor;
        let right = (self.left + self.width) * self.scale_factor;
        let bottom = (self.top + self.height) * self.scale_factor;
        (left, top, right, bottom)
    }

    pub fn contains_physical_point(self, px: f64, py: f64) -> bool {
        let (left, top, right, bottom) = self.physical_bounds();
        px >= left && px < right && py >= top && py < bottom
    }

    pub fn distance_sq_to_physical_point(self, px: f64, py: f64) -> f64 {
        let (left, top, right, bottom) = self.physical_bounds();
        let dx = if px < left {
            left - px
        } else if px > right {
            px - right
        } else {
            0.0
        };
        let dy = if py < top {
            top - py
        } else if py > bottom {
            py - bottom
        } else {
            0.0
        };
        dx * dx + dy * dy
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PetAnchor {
    pub work: WorkAreaRect,
    pub pos: PetPosition,
    pub pet_size: f64,
    pub snap_to_edge: bool,
}

impl PetAnchor {
    pub fn for_monitor(
        monitor: &Monitor,
        saved_pos: Option<PetPosition>,
        pet_size: PetSize,
        snap_to_edge: bool,
    ) -> Self {
        let work = WorkAreaRect::from_monitor(monitor);
        let side = pet_size.logical_size();
        let pos = saved_pos
            .map(normalize_pet_position)
            .unwrap_or_else(|| default_position_for_area(work.width, work.height, side));
        Self {
            work,
            pos,
            pet_size: side,
            snap_to_edge,
        }
    }

    pub fn clamp_size(self, size: LogicalSize<f64>) -> LogicalSize<f64> {
        LogicalSize::new(
            size.width.min(self.work.width).max(1.0),
            size.height.min(self.work.height).max(1.0),
        )
    }

    pub fn pet_position(self, size: LogicalSize<f64>) -> LogicalPosition<f64> {
        let size = self.clamp_size(size);
        let travel_x = (self.work.width - size.width).max(0.0);
        let travel_y = (self.work.height - size.height).max(0.0);
        let x = self.work.left + self.pos.x * travel_x;
        let y = self.work.top + self.pos.y * travel_y;
        LogicalPosition::new(
            x.clamp(self.work.left, self.work.left + travel_x),
            y.clamp(self.work.top, self.work.top + travel_y),
        )
    }

    /// Quadrant-aware expansion anchored to the resting pet corner:
    /// - right half expands leftwards (right edges aligned)
    /// - left half expands rightwards (left edges aligned)
    /// - bottom half expands upwards (bottom edges aligned)
    /// - top half expands downwards (top edges aligned)
    /// Result is clamped to the work area without mutating `self.pos`.
    pub fn expanded_position(self, panel_size: LogicalSize<f64>) -> LogicalPosition<f64> {
        let pet_logical = self.clamp_size(LogicalSize::new(self.pet_size, self.pet_size));
        let pet_pos = self.pet_position(pet_logical);
        let panel = self.clamp_size(panel_size);
        let cx = (pet_pos.x + pet_logical.width * 0.5) - self.work.left;
        let cy = (pet_pos.y + pet_logical.height * 0.5) - self.work.top;

        let raw_x = if cx >= self.work.width * 0.5 {
            pet_pos.x + pet_logical.width - panel.width
        } else {
            pet_pos.x
        };
        let raw_y = if cy >= self.work.height * 0.5 {
            pet_pos.y + pet_logical.height - panel.height
        } else {
            pet_pos.y
        };
        let max_x = self.work.left + (self.work.width - panel.width).max(0.0);
        let max_y = self.work.top + (self.work.height - panel.height).max(0.0);
        LogicalPosition::new(
            raw_x.clamp(self.work.left, max_x),
            raw_y.clamp(self.work.top, max_y),
        )
    }

    pub fn position_for_mode(
        self,
        mode: crate::IslandWindowMode,
        size: LogicalSize<f64>,
    ) -> LogicalPosition<f64> {
        match mode {
            crate::IslandWindowMode::Micro => self.pet_position(size),
            _ => self.expanded_position(size),
        }
    }

    /// Normalized `(x, y)` coordinates (`0.0..=1.0`) of the resting pet center
    /// inside the expanded panel frame, used as the GPU CSS `transform-origin`
    /// so the panel blooms out of and collapses back into the pet corner.
    pub fn pet_origin_in_panel(self, panel_size: LogicalSize<f64>) -> (f64, f64) {
        let pet_logical = self.clamp_size(LogicalSize::new(self.pet_size, self.pet_size));
        let pet_pos = self.pet_position(pet_logical);
        let panel = self.clamp_size(panel_size);
        let panel_pos = self.expanded_position(panel);
        let pet_cx = pet_pos.x + pet_logical.width * 0.5;
        let pet_cy = pet_pos.y + pet_logical.height * 0.5;
        let ox = ((pet_cx - panel_pos.x) / panel.width.max(1.0)).clamp(0.0, 1.0);
        let oy = ((pet_cy - panel_pos.y) / panel.height.max(1.0)).clamp(0.0, 1.0);
        (ox, oy)
    }

    /// Converts a physical window top-left coordinate from dragging into a
    /// normalized resting `PetPosition` and clamped logical top-left coordinate.
    /// When `expanded` is true, derives the resting pet position from the
    /// quadrant-matched corner so collapsing lands back at the panel corner.
    pub fn position_from_physical_window_top_left(
        self,
        phys_x: f64,
        phys_y: f64,
        window_size: LogicalSize<f64>,
        expanded: bool,
        snap: bool,
    ) -> (PetPosition, LogicalPosition<f64>) {
        let scale = self.work.scale_factor;
        let size = self.clamp_size(window_size);
        let travel_x = (self.work.width - size.width).max(0.0);
        let travel_y = (self.work.height - size.height).max(0.0);
        let mut wx = (phys_x / scale).clamp(self.work.left, self.work.left + travel_x);
        let mut wy = (phys_y / scale).clamp(self.work.top, self.work.top + travel_y);

        if !expanded {
            if snap && self.snap_to_edge {
                let margin_x = SNAP_MARGIN.min(travel_x * 0.5);
                let margin_y = SNAP_MARGIN.min(travel_y * 0.5);
                let dist_left = wx - self.work.left;
                let dist_right = (self.work.left + travel_x) - wx;
                if dist_left < SNAP_THRESHOLD {
                    wx = self.work.left + margin_x;
                } else if dist_right < SNAP_THRESHOLD {
                    wx = self.work.left + travel_x - margin_x;
                }
                let dist_top = wy - self.work.top;
                let dist_bottom = (self.work.top + travel_y) - wy;
                if dist_top < SNAP_THRESHOLD {
                    wy = self.work.top + margin_y;
                } else if dist_bottom < SNAP_THRESHOLD {
                    wy = self.work.top + travel_y - margin_y;
                }
            }
            let pos = PetPosition {
                x: if travel_x > 0.0 {
                    ((wx - self.work.left) / travel_x).clamp(0.0, 1.0)
                } else {
                    1.0
                },
                y: if travel_y > 0.0 {
                    ((wy - self.work.top) / travel_y).clamp(0.0, 1.0)
                } else {
                    1.0
                },
            };
            return (pos, LogicalPosition::new(wx, wy));
        }

        let pet_logical = self.clamp_size(LogicalSize::new(self.pet_size, self.pet_size));
        let pet_travel_x = (self.work.width - pet_logical.width).max(0.0);
        let pet_travel_y = (self.work.height - pet_logical.height).max(0.0);
        let panel_cx = (wx + size.width * 0.5) - self.work.left;
        let panel_cy = (wy + size.height * 0.5) - self.work.top;
        let pet_x = if panel_cx >= self.work.width * 0.5 {
            wx + size.width - pet_logical.width
        } else {
            wx
        };
        let pet_y = if panel_cy >= self.work.height * 0.5 {
            wy + size.height - pet_logical.height
        } else {
            wy
        };
        let clamped_pet_x = pet_x.clamp(self.work.left, self.work.left + pet_travel_x);
        let clamped_pet_y = pet_y.clamp(self.work.top, self.work.top + pet_travel_y);
        let pos = PetPosition {
            x: if pet_travel_x > 0.0 {
                ((clamped_pet_x - self.work.left) / pet_travel_x).clamp(0.0, 1.0)
            } else {
                1.0
            },
            y: if pet_travel_y > 0.0 {
                ((clamped_pet_y - self.work.top) / pet_travel_y).clamp(0.0, 1.0)
            } else {
                1.0
            },
        };
        (pos, LogicalPosition::new(wx, wy))
    }

    pub fn physical_frame(
        self,
        logical_pos: LogicalPosition<f64>,
        logical_size: LogicalSize<f64>,
    ) -> (PhysicalPosition<i32>, PhysicalSize<u32>) {
        let scale = self.work.scale_factor;
        let size = self.clamp_size(logical_size).to_physical::<u32>(scale);
        let left = (self.work.left * scale).round() as i32;
        let top = (self.work.top * scale).round() as i32;
        let right = ((self.work.left + self.work.width) * scale).round() as i32;
        let bottom = ((self.work.top + self.work.height) * scale).round() as i32;
        let max_x = (right - size.width as i32).max(left);
        let max_y = (bottom - size.height as i32).max(top);
        let x = (logical_pos.x * scale).round() as i32;
        let y = (logical_pos.y * scale).round() as i32;
        (
            PhysicalPosition::new(x.clamp(left, max_x), y.clamp(top, max_y)),
            size,
        )
    }

    pub fn pulse_position(
        self,
        start_pos: LogicalPosition<f64>,
        start_size: LogicalSize<f64>,
        target_size: LogicalSize<f64>,
    ) -> LogicalPosition<f64> {
        let target = self.clamp_size(target_size);
        let x = start_pos.x - (target.width - start_size.width) * 0.5;
        let y = start_pos.y - (target.height - start_size.height) * 0.5;
        let max_x = self.work.left + (self.work.width - target.width).max(0.0);
        let max_y = self.work.top + (self.work.height - target.height).max(0.0);
        LogicalPosition::new(
            x.clamp(self.work.left, max_x),
            y.clamp(self.work.top, max_y),
        )
    }
}

/// Pure hit-test in normalized window coordinates (`0.0..=1.0`).
/// Transparent corners stay click-through while the mascot body and visible
/// floating badges remain interactive.
pub(crate) fn is_pet_hit(
    norm_x: f64,
    norm_y: f64,
    has_pending: bool,
    has_reminders: bool,
) -> bool {
    if !(0.0..=1.0).contains(&norm_x) || !(0.0..=1.0).contains(&norm_y) {
        return false;
    }
    if (0.14..=0.86).contains(&norm_x) && (0.14..=0.94).contains(&norm_y) {
        return true;
    }
    if has_pending && norm_x >= 0.56 && norm_y <= 0.44 {
        return true;
    }
    if has_reminders && norm_x <= 0.46 && norm_y <= 0.44 {
        return true;
    }
    false
}

/// Pick the best work area containing a physical cursor point, or the closest
/// one when the cursor is on a taskbar/gap between displays.
pub(crate) fn select_best_work_area_index(areas: &[WorkAreaRect], px: f64, py: f64) -> Option<usize> {
    if areas.is_empty() {
        return None;
    }
    if let Some(index) = areas
        .iter()
        .position(|area| area.contains_physical_point(px, py))
    {
        return Some(index);
    }
    areas
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| {
            a.distance_sq_to_physical_point(px, py)
                .total_cmp(&b.distance_sq_to_physical_point(px, py))
        })
        .map(|(idx, _)| idx)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(left: f64, top: f64, width: f64, height: f64, scale_factor: f64) -> WorkAreaRect {
        WorkAreaRect {
            left,
            top,
            width,
            height,
            scale_factor,
        }
    }

    fn anchor(pos: PetPosition) -> PetAnchor {
        PetAnchor {
            work: work(-1920.0, 40.0, 1920.0, 1040.0, 1.5),
            pos,
            pet_size: PET_SIZE_MEDIUM,
            snap_to_edge: true,
        }
    }

    #[test]
    fn default_position_sits_bottom_right_with_margin() {
        let pos = default_position_for_area(1920.0, 1040.0, PET_SIZE_MEDIUM);
        let a = PetAnchor {
            work: work(0.0, 0.0, 1920.0, 1040.0, 1.0),
            pos,
            pet_size: PET_SIZE_MEDIUM,
            snap_to_edge: true,
        };
        let rect = a.pet_position(LogicalSize::new(PET_SIZE_MEDIUM, PET_SIZE_MEDIUM));
        assert!((rect.x - (1920.0 - PET_SIZE_MEDIUM - DEFAULT_PET_MARGIN)).abs() < 1e-6);
        assert!((rect.y - (1040.0 - PET_SIZE_MEDIUM - DEFAULT_PET_MARGIN)).abs() < 1e-6);
    }

    #[test]
    fn four_quadrant_expansion_stays_inside_work_area_and_preserves_saved_pos() {
        let panel = LogicalSize::new(560.0, 320.0);
        // Bottom-right -> expands up and left
        let br = anchor(PetPosition { x: 1.0, y: 1.0 });
        let br_pet = br.pet_position(LogicalSize::new(96.0, 96.0));
        let br_exp = br.expanded_position(panel);
        assert_eq!(br_exp.x + panel.width, br_pet.x + 96.0);
        assert_eq!(br_exp.y + panel.height, br_pet.y + 96.0);
        assert_eq!(br.pos, PetPosition { x: 1.0, y: 1.0 });

        // Top-left -> expands down and right
        let tl = anchor(PetPosition { x: 0.0, y: 0.0 });
        let tl_pet = tl.pet_position(LogicalSize::new(96.0, 96.0));
        let tl_exp = tl.expanded_position(panel);
        assert_eq!(tl_exp.x, tl_pet.x);
        assert_eq!(tl_exp.y, tl_pet.y);

        // Top-right -> expands down and left
        let tr = anchor(PetPosition { x: 1.0, y: 0.0 });
        let tr_exp = tr.expanded_position(panel);
        assert_eq!(tr_exp.x + panel.width, 0.0);
        assert_eq!(tr_exp.y, 40.0);

        // Bottom-left -> expands up and right
        let bl = anchor(PetPosition { x: 0.0, y: 1.0 });
        let bl_exp = bl.expanded_position(panel);
        assert_eq!(bl_exp.x, -1920.0);
        assert_eq!(bl_exp.y + panel.height, 1080.0);
    }

    #[test]
    fn small_work_area_clamps_both_dimensions() {
        let a = PetAnchor {
            work: work(0.0, 0.0, 480.0, 600.0, 1.0),
            pos: PetPosition { x: 0.5, y: 0.5 },
            pet_size: PET_SIZE_MEDIUM,
            snap_to_edge: true,
        };
        let size = a.clamp_size(LogicalSize::new(680.0, 680.0));
        assert_eq!(size, LogicalSize::new(480.0, 600.0));
        assert_eq!(a.expanded_position(size), LogicalPosition::new(0.0, 0.0));
    }

    #[test]
    fn snap_to_edge_snaps_within_threshold_and_respects_toggle() {
        let a = anchor(PetPosition { x: 0.5, y: 0.5 });
        let size = LogicalSize::new(96.0, 96.0);
        // 8pt from left and 10pt from top (both < 16pt) at 1.5x scale
        let phys_x = (-1920.0 + 8.0) * 1.5;
        let phys_y = (40.0 + 10.0) * 1.5;
        let (_, snapped) = a.position_from_physical_window_top_left(phys_x, phys_y, size, false, true);
        assert!((snapped.x - (-1920.0 + SNAP_MARGIN)).abs() < 1e-6);
        assert!((snapped.y - (40.0 + SNAP_MARGIN)).abs() < 1e-6);

        let no_snap = PetAnchor {
            snap_to_edge: false,
            ..a
        };
        let (_, free) =
            no_snap.position_from_physical_window_top_left(phys_x, phys_y, size, false, true);
        assert!((free.x - (-1920.0 + 8.0)).abs() < 1e-6);
        assert!((free.y - (40.0 + 10.0)).abs() < 1e-6);
    }

    #[test]
    fn expanded_drag_derives_matching_pet_corner() {
        let a = anchor(PetPosition { x: 0.0, y: 0.0 });
        let panel = LogicalSize::new(560.0, 320.0);
        // Drag panel to bottom-right of work area
        let phys_x = (0.0 - 560.0) * 1.5;
        let phys_y = (1080.0 - 320.0) * 1.5;
        let (pos, panel_pos) =
            a.position_from_physical_window_top_left(phys_x, phys_y, panel, true, true);
        assert!((panel_pos.x + 560.0).abs() < 1e-6);
        assert!((panel_pos.y + 320.0 - 1080.0).abs() < 1e-6);
        assert!((pos.x - 1.0).abs() < 1e-6);
        assert!((pos.y - 1.0).abs() < 1e-6);
    }

    #[test]
    fn fractional_scale_frames_stay_within_work_area() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let a = PetAnchor {
                work: work(-1920.0, 40.0, 1920.0, 1040.0, scale),
                pos: PetPosition { x: 1.0, y: 1.0 },
                pet_size: PET_SIZE_MEDIUM,
                snap_to_edge: true,
            };
            for size in [
                LogicalSize::new(76.0, 76.0),
                LogicalSize::new(96.0, 96.0),
                LogicalSize::new(120.0, 120.0),
                LogicalSize::new(560.0, 320.5),
                LogicalSize::new(680.0, 680.0),
            ] {
                let (pos, phys_size) =
                    a.physical_frame(LogicalPosition::new(100.0, 2000.0), size);
                let left = (-1920.0 * scale).round() as i32;
                let top = (40.0 * scale).round() as i32;
                let right = 0;
                let bottom = (1080.0 * scale).round() as i32;
                assert!(pos.x >= left);
                assert!(pos.y >= top);
                assert!(pos.x + phys_size.width as i32 <= right);
                assert!(pos.y + phys_size.height as i32 <= bottom);
            }
        }
    }

    #[test]
    fn cross_monitor_selection_picks_containing_or_nearest_display() {
        let displays = [
            work(0.0, 0.0, 1920.0, 1040.0, 1.0),
            work(1920.0, 0.0, 1280.0, 720.0, 1.5),
        ];
        assert_eq!(select_best_work_area_index(&displays, 500.0, 500.0), Some(0));
        // Secondary display spans physical x in [2880, 4800)
        assert_eq!(select_best_work_area_index(&displays, 3000.0, 300.0), Some(1));
        // Cursor on taskbar below primary falls back to nearest (primary)
        assert_eq!(select_best_work_area_index(&displays, 500.0, 1060.0), Some(0));
    }

    #[test]
    fn hit_test_keeps_transparent_corners_click_through() {
        // Corners outside mascot and without badges
        assert!(!is_pet_hit(0.04, 0.04, false, false));
        assert!(!is_pet_hit(0.95, 0.04, false, false));
        assert!(!is_pet_hit(0.04, 0.96, false, false));
        assert!(!is_pet_hit(0.95, 0.96, false, false));
        // Center mascot body is interactive
        assert!(is_pet_hit(0.5, 0.5, false, false));
        // Badges activate their respective corners
        assert!(is_pet_hit(0.9, 0.1, true, false));
        assert!(!is_pet_hit(0.9, 0.1, false, true));
        assert!(is_pet_hit(0.1, 0.1, false, true));
        assert!(!is_pet_hit(0.1, 0.1, true, false));
        // Out of bounds
        assert!(!is_pet_hit(-0.1, 0.5, true, true));
        assert!(!is_pet_hit(1.1, 0.5, true, true));
    }

    #[test]
    fn normalize_rejects_nan_and_inf() {
        assert_eq!(normalize_ratio(f64::NAN, 0.75), 0.75);
        assert_eq!(normalize_ratio(f64::INFINITY, 0.5), 0.5);
        assert_eq!(normalize_ratio(-2.0, 0.5), 0.0);
        assert_eq!(normalize_ratio(3.0, 0.5), 1.0);
        assert_eq!(sanitize_pet_size(f64::NAN), PET_SIZE_MEDIUM);
        assert_eq!(sanitize_pet_size(10.0), PET_SIZE_SMALL);
        assert_eq!(sanitize_pet_size(300.0), PET_SIZE_LARGE);
        assert_eq!(PetSize::from_str_lossy("small"), PetSize::Small);
        assert_eq!(PetSize::from_str_lossy("LARGE"), PetSize::Large);
        assert_eq!(PetSize::from_str_lossy("unknown"), PetSize::Medium);
    }

    #[test]
    fn pulse_position_centers_around_pet_and_clamps() {
        let a = PetAnchor {
            work: work(0.0, 0.0, 500.0, 500.0, 1.0),
            pos: PetPosition { x: 0.5, y: 0.5 },
            pet_size: 96.0,
            snap_to_edge: true,
        };
        let p = a.pulse_position(
            LogicalPosition::new(200.0, 200.0),
            LogicalSize::new(96.0, 96.0),
            LogicalSize::new(116.0, 108.0),
        );
        assert_eq!(p, LogicalPosition::new(190.0, 194.0));
        let clamped = a.pulse_position(
            LogicalPosition::new(404.0, 404.0),
            LogicalSize::new(96.0, 96.0),
            LogicalSize::new(116.0, 108.0),
        );
        assert_eq!(clamped, LogicalPosition::new(384.0, 392.0));
    }

    #[test]
    fn pet_origin_in_panel_tracks_all_four_quadrants() {
        let panel = LogicalSize::new(560.0, 320.0);
        let (tl_x, tl_y) = anchor(PetPosition { x: 0.0, y: 0.0 }).pet_origin_in_panel(panel);
        assert!((tl_x - 48.0 / 560.0).abs() < 1e-6);
        assert!((tl_y - 48.0 / 320.0).abs() < 1e-6);

        let (br_x, br_y) = anchor(PetPosition { x: 1.0, y: 1.0 }).pet_origin_in_panel(panel);
        assert!((br_x - (560.0 - 48.0) / 560.0).abs() < 1e-6);
        assert!((br_y - (320.0 - 48.0) / 320.0).abs() < 1e-6);

        let (tr_x, tr_y) = anchor(PetPosition { x: 1.0, y: 0.0 }).pet_origin_in_panel(panel);
        assert!((tr_x - (560.0 - 48.0) / 560.0).abs() < 1e-6);
        assert!((tr_y - 48.0 / 320.0).abs() < 1e-6);

        let (bl_x, bl_y) = anchor(PetPosition { x: 0.0, y: 1.0 }).pet_origin_in_panel(panel);
        assert!((bl_x - 48.0 / 560.0).abs() < 1e-6);
        assert!((bl_y - (320.0 - 48.0) / 320.0).abs() < 1e-6);

        // Clamped small work area keeps origin inside 0..=1.
        let tiny = PetAnchor {
            work: work(0.0, 0.0, 200.0, 200.0, 1.0),
            pos: PetPosition { x: 0.5, y: 0.5 },
            pet_size: 96.0,
            snap_to_edge: true,
        };
        let (tx, ty) = tiny.pet_origin_in_panel(panel);
        assert!((0.0..=1.0).contains(&tx));
        assert!((0.0..=1.0).contains(&ty));
    }
}
