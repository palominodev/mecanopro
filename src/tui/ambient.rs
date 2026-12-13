//! Pure ambient decoration for the galaxy map ([`MapMode::Full`] only): a
//! sparse deterministic starfield plus four fixed landmarks (comet, black
//! hole, asteroid cluster, satellite). No `Frame`, no `App`: the renderer
//! in `ui.rs` asks these functions what to paint on each blank cell.
//!
//! [`MapMode::Full`]: crate::tui::planet_layout::MapMode::Full

use ratatui::layout::Rect;
use ratatui::style::Color;

/// One background star: its glyph and truecolor tint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Star {
    pub glyph: &'static str,
    pub color: Color,
}

const DIM_STAR: Star = Star {
    glyph: ".",
    color: Color::Rgb(70, 82, 104),
};
const MEDIUM_STAR: Star = Star {
    glyph: "+",
    color: Color::Rgb(120, 134, 160),
};
const BRIGHT_STAR: Star = Star {
    glyph: "✦",
    color: Color::Rgb(230, 236, 255),
};

/// Deterministic integer hash of a cell position (multiply/xor-shift mix).
fn cell_hash(x: u16, y: u16) -> u32 {
    let mut h = (u32::from(x) << 16 | u32::from(y)).wrapping_mul(0x9E37_79B1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85EB_CA77);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE3D);
    h ^ (h >> 16)
}

/// The star at cell `(x, y)`, if any. About 1 cell in 16 holds a star;
/// which cells do depends only on `(x, y)`. Bright `✦` stars twinkle with
/// `tick`, rendering as the dim `.` star when `(tick + hash) % 4 == 0`.
pub fn star_at(x: u16, y: u16, tick: u64) -> Option<Star> {
    let h = cell_hash(x, y);
    if !h.is_multiple_of(16) {
        return None;
    }
    // Class from bits independent of the density check above.
    match (h >> 8) % 8 {
        0 => {
            if (tick.wrapping_add(u64::from(h))) % 4 == 0 {
                Some(DIM_STAR)
            } else {
                Some(BRIGHT_STAR)
            }
        }
        1 | 2 => Some(MEDIUM_STAR),
        _ => Some(DIM_STAR),
    }
}

/// A 3-row landmark sprite. Every row has [`LANDMARK_WIDTH`] chars; spaces
/// are transparent. `colors` holds one foreground color per row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landmark {
    pub rows: [&'static str; 3],
    pub colors: [Color; 3],
}

/// Width in cells of every landmark sprite.
pub const LANDMARK_WIDTH: u16 = 9;
/// Height in cells of every landmark sprite.
pub const LANDMARK_HEIGHT: u16 = 3;

const COMET: Color = Color::Rgb(120, 220, 255);
const ACCRETION_OUTER: Color = Color::Rgb(255, 150, 50);
const ACCRETION_INNER: Color = Color::Rgb(255, 205, 90);
const ASTEROID: Color = Color::Rgb(150, 132, 112);
const SATELLITE: Color = Color::Rgb(170, 190, 210);

/// The four landmarks, in order: comet, black hole, asteroid cluster,
/// satellite.
pub const LANDMARKS: [Landmark; 4] = [
    Landmark {
        rows: ["         ", "·-─━━●   ", "         "],
        colors: [COMET; 3],
    },
    Landmark {
        rows: ["  ▄▄▄▄▄  ", "━━█████━━", "  ▀▀▀▀▀  "],
        colors: [ACCRETION_OUTER, ACCRETION_INNER, ACCRETION_OUTER],
    },
    Landmark {
        rows: [" ▗▖   ▪  ", "▝▘  ▟▙   ", "  ▪   ▝▘ "],
        colors: [ASTEROID; 3],
    },
    Landmark {
        rows: ["         ", " ▥═◈═▥   ", "         "],
        colors: [SATELLITE; 3],
    },
];

/// Event-horizon color of the black hole's core cells.
const EVENT_HORIZON: Color = Color::Rgb(8, 8, 12);

/// Foreground color of landmark `index` at `(row, col)`: the row's color,
/// except the black hole's event horizon (middle row, columns 3..=5),
/// which is near-black. Out-of-range indices fall back to `Color::Reset`.
pub fn landmark_cell_color(index: usize, row: usize, col: usize) -> Color {
    if index == 1 && row == 1 && (3..=5).contains(&col) {
        return EVENT_HORIZON;
    }
    LANDMARKS
        .get(index)
        .and_then(|l| l.colors.get(row))
        .copied()
        .unwrap_or(Color::Reset)
}

/// The [`LANDMARK_WIDTH`]x[`LANDMARK_HEIGHT`] rect horizontally centered on
/// `card`, one blank row below it. `None` when `card` is a zero rect or the
/// rect does not fit entirely inside `area`.
pub fn landmark_rect(area: Rect, card: Rect) -> Option<Rect> {
    if card.width == 0 || card.height == 0 {
        return None;
    }
    let x = card
        .x
        .saturating_add(card.width.saturating_sub(LANDMARK_WIDTH) / 2);
    let y = card.y.saturating_add(card.height).saturating_add(1);
    let rect = Rect::new(x, y, LANDMARK_WIDTH, LANDMARK_HEIGHT);
    let fits = rect.x >= area.x
        && rect.y >= area.y
        && u32::from(rect.x) + u32::from(rect.width) <= u32::from(area.x) + u32::from(area.width)
        && u32::from(rect.y) + u32::from(rect.height) <= u32::from(area.y) + u32::from(area.height);
    fits.then_some(rect)
}

/// Index into [`LANDMARKS`] drawn below `planet`: top-row (even) planets
/// 0, 2, 4, 6 get landmarks 0..=3; odd planets get none.
pub fn landmark_for_planet(planet: usize) -> Option<usize> {
    (planet.is_multiple_of(2) && planet <= 6).then_some(planet / 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRID_W: u16 = 74;
    const GRID_H: u16 = 31;

    #[test]
    fn star_field_is_sparse_and_deterministic() {
        let mut stars = 0usize;
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let a = star_at(x, y, 0);
                assert_eq!(
                    a.map(|s| s.glyph),
                    star_at(x, y, 0).map(|s| s.glyph),
                    "star at ({x}, {y}) must be deterministic"
                );
                if a.is_some() {
                    stars += 1;
                }
            }
        }
        let cells = usize::from(GRID_W) * usize::from(GRID_H);
        assert!(
            stars * 100 >= cells * 2 && stars * 100 <= cells * 12,
            "star density must be 2%..12% of {cells} cells, got {stars}"
        );
    }

    #[test]
    fn twinkle_never_moves_a_star() {
        let mut changed = false;
        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let base = star_at(x, y, 0);
                for tick in 0..8 {
                    let now = star_at(x, y, tick);
                    assert_eq!(
                        now.is_some(),
                        base.is_some(),
                        "tick {tick} must not move the star at ({x}, {y})"
                    );
                    if now.map(|s| s.glyph) != base.map(|s| s.glyph) {
                        changed = true;
                    }
                }
            }
        }
        assert!(
            changed,
            "at least one bright star must twinkle over 8 ticks"
        );
    }

    #[test]
    fn landmark_rows_share_one_width() {
        for (i, landmark) in LANDMARKS.iter().enumerate() {
            for row in landmark.rows {
                assert_eq!(
                    row.chars().count(),
                    usize::from(LANDMARK_WIDTH),
                    "landmark {i} row {row:?}"
                );
            }
        }
    }

    #[test]
    fn landmark_rect_needs_room_below_the_card() {
        let card = Rect::new(0, 3, 14, 10);
        assert_eq!(
            landmark_rect(Rect::new(0, 0, 74, 31), card),
            Some(Rect::new(2, 14, 9, 3))
        );
        assert_eq!(landmark_rect(Rect::new(0, 0, 74, 15), card), None);
        assert_eq!(
            landmark_rect(Rect::new(0, 0, 74, 31), Rect::new(0, 3, 0, 0)),
            None
        );
    }

    #[test]
    fn landmarks_belong_to_top_row_planets() {
        let got: Vec<Option<usize>> = (0..=6).map(landmark_for_planet).collect();
        assert_eq!(
            got,
            vec![Some(0), None, Some(1), None, Some(2), None, Some(3)]
        );
    }

    #[test]
    fn black_hole_event_horizon_is_dark() {
        for col in 3..=5 {
            assert_eq!(landmark_cell_color(1, 1, col), Color::Rgb(8, 8, 12));
        }
        assert_eq!(landmark_cell_color(1, 1, 2), ACCRETION_INNER);
        assert_eq!(landmark_cell_color(1, 0, 4), ACCRETION_OUTER);
        assert_eq!(landmark_cell_color(0, 1, 4), COMET);
    }
}
