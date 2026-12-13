//! Pure sprite data for the side-view ship on the planet map: an 11x3
//! grid of half-block cells (6 subpixel rows) painted per subpixel, plus
//! the travel plume. No terminal dependency and no heap allocation; the
//! renderer turns these cells into `▀` glyphs.

use crate::tui::animation::Facing;
use crate::tui::planets::halfblock::HalfBlockCell;
use crate::tui::planets::palette::{Rgb, lerp};

/// Sprite width in terminal columns.
pub const SHIP_WIDTH: u16 = 11;
/// Sprite height in terminal rows (two subpixel rows each).
pub const SHIP_HEIGHT: u16 = 3;
/// Longest travel plume, in cells.
pub const PLUME_MAX: usize = 4;

const HULL: Rgb = Rgb {
    r: 200,
    g: 206,
    b: 216,
};
const HULL_SHADOW: Rgb = Rgb {
    r: 110,
    g: 118,
    b: 134,
};
pub(crate) const COCKPIT: Rgb = Rgb {
    r: 90,
    g: 200,
    b: 255,
};
const ACCENT: Rgb = Rgb {
    r: 255,
    g: 215,
    b: 0,
};
const ENGINE: Rgb = Rgb {
    r: 60,
    g: 64,
    b: 76,
};
/// Flame tone per thruster frame.
const FLAME: [Rgb; 2] = [
    Rgb {
        r: 255,
        g: 140,
        b: 40,
    },
    Rgb {
        r: 255,
        g: 220,
        b: 90,
    },
];
pub(crate) const PLUME_NEAR: Rgb = Rgb {
    r: 255,
    g: 160,
    b: 50,
};
const PLUME_FAR: Rgb = Rgb {
    r: 120,
    g: 50,
    b: 30,
};

/// Facing-right pixel map, one string per subpixel row (`.` = transparent).
const PIXEL_MAP: [&[u8; 11]; 6] = [
    b"..HH.......",
    b"..HHHHCC...",
    b"FEHHHHCCHH.",
    b"FEAAAAAAHHH",
    b"..hhhhhhh..",
    b"...hhh.....",
];

fn tone(code: u8, flame: Rgb) -> Option<Rgb> {
    match code {
        b'H' => Some(HULL),
        b'h' => Some(HULL_SHADOW),
        b'C' => Some(COCKPIT),
        b'A' => Some(ACCENT),
        b'E' => Some(ENGINE),
        b'F' => Some(flame),
        _ => None,
    }
}

/// Builds the ship for `facing` at thruster `frame`. `frame` is taken
/// modulo 2 and only selects the flame tone. Cell row `i` holds subpixel
/// rows `2i` (upper) and `2i + 1` (lower); [`Facing::Left`] is the
/// horizontal mirror. `None` subpixels are transparent.
pub fn ship_cells(facing: Facing, frame: usize) -> [[HalfBlockCell; 11]; 3] {
    let flame = FLAME[frame % 2];
    let mut cells = [[HalfBlockCell::BLANK; 11]; 3];
    for (i, row) in cells.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let src = match facing {
                Facing::Right => c,
                Facing::Left => 10 - c,
            };
            *cell = HalfBlockCell {
                upper: tone(PIXEL_MAP[2 * i][src], flame),
                lower: tone(PIXEL_MAP[2 * i + 1][src], flame),
            };
        }
    }
    cells
}

/// Travel plume trailing behind the ship. It belongs to cell row 1 of the
/// sprite (subpixel rows r2-r3), directly behind the flame; this function
/// returns only the cells, index 0 being the one nearest the ship. Even
/// frames paint all [`PLUME_MAX`] cells, odd frames paint one fewer and
/// leave the last fully transparent. Colors fade linearly from
/// `(255,160,50)` to `(120,50,30)` at the last painted cell.
pub fn plume_cells(frame: usize) -> [HalfBlockCell; PLUME_MAX] {
    let painted = if frame.is_multiple_of(2) {
        PLUME_MAX
    } else {
        PLUME_MAX - 1
    };
    let mut cells = [HalfBlockCell::BLANK; PLUME_MAX];
    for (i, cell) in cells.iter_mut().take(painted).enumerate() {
        let color = lerp(PLUME_NEAR, PLUME_FAR, i as f32 / (painted - 1) as f32);
        *cell = HalfBlockCell {
            upper: Some(color),
            lower: Some(color),
        };
    }
    cells
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn rgb(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    fn cell(upper: Option<Rgb>, lower: Option<Rgb>) -> HalfBlockCell {
        HalfBlockCell { upper, lower }
    }

    const HULL: Rgb = rgb(200, 206, 216);
    const SHADOW: Rgb = rgb(110, 118, 134);
    const COCKPIT: Rgb = rgb(90, 200, 255);
    const ACCENT: Rgb = rgb(255, 215, 0);
    const ENGINE: Rgb = rgb(60, 64, 76);

    #[test]
    fn right_facing_frame0_matches_pixel_map() {
        let s = ship_cells(Facing::Right, 0);
        let flame = rgb(255, 140, 40);
        assert_eq!(s[0][0], cell(None, None));
        assert_eq!(s[0][2], cell(Some(HULL), Some(HULL)));
        assert_eq!(s[1][0], cell(Some(flame), Some(flame)));
        assert_eq!(s[1][1], cell(Some(ENGINE), Some(ENGINE)));
        assert_eq!(s[1][6], cell(Some(COCKPIT), Some(ACCENT)));
        assert_eq!(s[1][10], cell(None, Some(HULL)));
        assert_eq!(s[2][2], cell(Some(SHADOW), None));
        assert_eq!(s[2][3], cell(Some(SHADOW), Some(SHADOW)));
    }

    #[test]
    fn left_facing_is_horizontal_mirror() {
        for frame in 0..2 {
            let right = ship_cells(Facing::Right, frame);
            let left = ship_cells(Facing::Left, frame);
            for r in 0..3 {
                for c in 0..11 {
                    assert_eq!(left[r][c], right[r][10 - c], "frame {frame} [{r}][{c}]");
                }
            }
        }
    }

    #[test]
    fn flame_is_the_only_difference_between_frames() {
        let f0 = ship_cells(Facing::Right, 0);
        let f1 = ship_cells(Facing::Right, 1);
        for r in 0..3 {
            for c in 0..11 {
                if (r, c) == (1, 0) {
                    assert_ne!(f0[r][c], f1[r][c], "flame cell must flicker");
                } else {
                    assert_eq!(f0[r][c], f1[r][c], "[{r}][{c}] must not flicker");
                }
            }
        }
        let flame1 = rgb(255, 220, 90);
        assert_eq!(f1[1][0], cell(Some(flame1), Some(flame1)));
        for facing in [Facing::Right, Facing::Left] {
            assert_eq!(ship_cells(facing, 2), ship_cells(facing, 0));
        }
    }

    #[test]
    fn plume_shrinks_on_odd_frames_and_fades() {
        let near = rgb(255, 160, 50);
        let far = rgb(120, 50, 30);
        for (frame, painted) in [(0, 4), (1, 3)] {
            let plume = plume_cells(frame);
            let count = plume.iter().filter(|c| c.upper.is_some()).count();
            assert_eq!(count, painted, "frame {frame} painted cells");
            for c in &plume[..painted] {
                assert!(c.upper.is_some());
                assert_eq!(c.upper, c.lower, "frame {frame}: upper == lower");
            }
            for c in &plume[painted..] {
                assert_eq!(*c, cell(None, None), "frame {frame}: tail is blank");
            }
            assert_eq!(plume[0].upper, Some(near), "frame {frame} near color");
            assert_eq!(
                plume[painted - 1].upper,
                Some(far),
                "frame {frame} far color"
            );
        }
    }
}
