//! Half-block shading: each terminal cell carries two vertical subpixels
//! (the upper and lower halves of a `▀` cell), so a disc gets twice the
//! vertical resolution of the one-glyph-per-cell ramp in `lighting`.
//!
//! Each subpixel is ray-cast on a `cols × (rows * 2)` grid through the
//! same [`sample_sphere`] the ramp path uses. That ray-cast normalizes
//! each axis over its own span, so the subpixel grid covers exactly the
//! same on-screen footprint as the `cols × rows` cell grid: a disc sized
//! with `disc_cols(rows)` stays round with no extra aspect correction
//! (each subpixel is about as tall as it is wide).
//!
//! Color is continuous: the terrain picks a base color between the
//! palette's secondary and primary tones, and the Lambert value blends
//! from that base's night tone up to the full base. Limb subpixels get a
//! rim-glow lift toward white. Pure data — no terminal dependency.

use crate::core::model::PlanetStatus;

use super::config::PlanetConfig;
use super::lighting::{is_rim, lambert, sun_for_status};
use super::palette::{Rgb, lerp, night};
use super::sphere::sample_sphere;
use super::surface::surface_step;

/// How far a rim-glow subpixel is pulled toward white.
const RIM_LIFT: f32 = 0.25;

const WHITE: Rgb = Rgb {
    r: 255,
    g: 255,
    b: 255,
};

/// Highest terrain step `surface_step` returns.
const SURFACE_TOP: f32 = 4.0;

/// One terminal cell of a half-block disc: the colors of its upper and
/// lower subpixels, `None` where the subpixel misses the disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HalfBlockCell {
    pub upper: Option<Rgb>,
    pub lower: Option<Rgb>,
}

impl HalfBlockCell {
    /// Fully off-disc cell.
    pub const BLANK: Self = Self {
        upper: None,
        lower: None,
    };
}

/// A shaded `width × height` grid of half-block cells, row-major.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubpixelDisc {
    pub width: u16,
    pub height: u16,
    cells: Vec<HalfBlockCell>,
}

impl SubpixelDisc {
    /// The cell at column `x`, row `y`; coordinates outside the grid read
    /// as a blank cell instead of panicking.
    pub fn cell(&self, x: u16, y: u16) -> &HalfBlockCell {
        if x >= self.width || y >= self.height {
            return &HalfBlockCell::BLANK;
        }
        let index = y as usize * self.width as usize + x as usize;
        self.cells.get(index).unwrap_or(&HalfBlockCell::BLANK)
    }
}

/// Shades a planet disc on a `cols × rows` cell grid at two subpixels per
/// cell. Same inputs as [`super::lighting::shade_disc`] minus the output
/// buffer, so the renderer can swap call sites one for one.
pub fn shade_disc_halfblock(
    cfg: &PlanetConfig,
    status: PlanetStatus,
    phase: f32,
    cols: u16,
    rows: u16,
) -> SubpixelDisc {
    let sun = sun_for_status(status);
    let sub_rows = rows.saturating_mul(2);
    let subpixel = |col: u16, sub_row: u16| -> Option<Rgb> {
        let sample = sample_sphere(col, sub_row, cols, sub_rows, cfg.tilt_deg, phase)?;
        let terrain = surface_step(cfg, sample.lon, sample.lat) as f32 / SURFACE_TOP;
        let base = lerp(cfg.palette.secondary, cfg.palette.primary, terrain);
        let light = lambert(sample.normal, sun).clamp(0.0, 1.0);
        let lit = lerp(night(base), base, light);
        Some(if is_rim(sample.r2) {
            lerp(lit, WHITE, RIM_LIFT)
        } else {
            lit
        })
    };
    let mut cells = Vec::with_capacity(cols as usize * rows as usize);
    for row in 0..rows {
        for col in 0..cols {
            cells.push(HalfBlockCell {
                upper: subpixel(col, row * 2),
                lower: subpixel(col, row * 2 + 1),
            });
        }
    }
    SubpixelDisc {
        width: cols,
        height: rows,
        cells,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{SubpixelDisc, shade_disc_halfblock};
    use crate::core::model::PlanetStatus;
    use crate::tui::planets::config::PLANET_CONFIGS;
    use crate::tui::planets::palette::{Rgb, lerp, night};

    const A: Rgb = Rgb {
        r: 10,
        g: 200,
        b: 0,
    };
    const B: Rgb = Rgb {
        r: 20,
        g: 101,
        b: 255,
    };

    fn sum(color: Rgb) -> u32 {
        color.r as u32 + color.g as u32 + color.b as u32
    }

    fn small_disc() -> SubpixelDisc {
        shade_disc_halfblock(&PLANET_CONFIGS[0], PlanetStatus::InProgress, 0.25, 12, 6)
    }

    #[test]
    fn test_lerp_hits_both_ends_rounds_the_midpoint_and_clamps() {
        assert_eq!(lerp(A, B, 0.0), A, "t = 0 gives a");
        assert_eq!(lerp(A, B, 1.0), B, "t = 1 gives b");
        // Midpoints: 15.0, 150.5 -> 151 (round to nearest), 127.5 -> 128.
        assert_eq!(
            lerp(A, B, 0.5),
            Rgb {
                r: 15,
                g: 151,
                b: 128
            },
            "t = 0.5 rounds each channel to nearest"
        );
        assert_eq!(lerp(A, B, -0.7), A, "t below 0 clamps to a");
        assert_eq!(lerp(A, B, 3.0), B, "t above 1 clamps to b");
    }

    #[test]
    fn test_night_darkens_every_channel_and_keeps_channel_order() {
        let bases = [
            Rgb {
                r: 200,
                g: 100,
                b: 0,
            },
            Rgb { r: 1, g: 255, b: 7 },
            Rgb {
                r: 255,
                g: 255,
                b: 255,
            },
        ];
        for base in bases {
            let dark = night(base);
            for (lit, unlit) in [(base.r, dark.r), (base.g, dark.g), (base.b, dark.b)] {
                if lit > 0 {
                    assert!(unlit < lit, "{base:?}: night channel must be darker");
                }
            }
            if base.r > base.g {
                assert!(dark.r >= dark.g, "{base:?}: r > g must survive");
            }
            if base.g > base.b {
                assert!(dark.g >= dark.b, "{base:?}: g > b must survive");
            }
            if base.b > base.r {
                assert!(dark.b >= dark.r, "{base:?}: b > r must survive");
            }
        }
        assert_ne!(
            night(Rgb {
                r: 200,
                g: 100,
                b: 40
            }),
            Rgb { r: 0, g: 0, b: 0 },
            "night side stays tinted, not black"
        );
    }

    #[test]
    fn test_halfblock_corner_cells_are_fully_transparent() {
        let disc = small_disc();
        assert_eq!((disc.width, disc.height), (12, 6));
        for (x, y) in [(0, 0), (11, 0), (0, 5), (11, 5)] {
            let cell = disc.cell(x, y);
            assert_eq!(cell.upper, None, "corner ({x},{y}) upper must be off-disc");
            assert_eq!(cell.lower, None, "corner ({x},{y}) lower must be off-disc");
        }
    }

    #[test]
    fn test_halfblock_center_cell_has_both_subpixels() {
        let disc = small_disc();
        let cell = disc.cell(6, 3);
        assert!(cell.upper.is_some(), "center upper subpixel is on the disc");
        assert!(cell.lower.is_some(), "center lower subpixel is on the disc");
    }

    #[test]
    fn test_halfblock_lit_side_outshines_the_mirrored_dark_side() {
        // InProgress puts the sun at azimuth 90° (screen right).
        let disc = small_disc();
        let lit = disc.cell(9, 2).lower.expect("lit-side subpixel on disc");
        let dark = disc.cell(2, 2).lower.expect("dark-side subpixel on disc");
        assert!(
            sum(lit) > sum(dark),
            "lit {lit:?} must be brighter than mirrored dark {dark:?}"
        );
    }

    #[test]
    fn test_halfblock_colors_form_a_continuous_gradient() {
        let disc = shade_disc_halfblock(&PLANET_CONFIGS[0], PlanetStatus::InProgress, 0.25, 40, 20);
        let mut distinct = HashSet::new();
        for y in 0..disc.height {
            for x in 0..disc.width {
                let cell = disc.cell(x, y);
                for color in [cell.upper, cell.lower].into_iter().flatten() {
                    distinct.insert((color.r, color.g, color.b));
                }
            }
        }
        assert!(
            distinct.len() > 5,
            "only {} distinct colors — shading is quantized",
            distinct.len()
        );
    }

    #[test]
    fn test_halfblock_rotation_changes_the_disc() {
        let cfg = &PLANET_CONFIGS[0];
        let first = shade_disc_halfblock(cfg, PlanetStatus::Conquered, 0.0, 40, 20);
        let again = shade_disc_halfblock(cfg, PlanetStatus::Conquered, 0.0, 40, 20);
        let turned = shade_disc_halfblock(cfg, PlanetStatus::Conquered, 0.3, 40, 20);
        assert_eq!(first, again, "same inputs give the same disc");
        assert_ne!(first, turned, "rotation must move the shading");
    }

    #[test]
    fn test_halfblock_out_of_grid_cell_reads_blank() {
        let disc = small_disc();
        assert_eq!(disc.cell(12, 0).upper, None);
        assert_eq!(disc.cell(0, 6).lower, None);
    }
}
