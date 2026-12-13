# Ship redesign: half-block true-color side-view ship

Replace the 7x3 single-color glyph ship on the planet map with a side-view ship
painted like the planets (half-block cells, true color). Branch: `feat/ship-redesign`.

## Specs
- S1: Finish — user chose "Mismo acabado que los planetas (recomendado)": the
  ship is painted with half-block cells and per-subpixel RGB ("Casco gris
  metálico con sombra, cabina celeste, llama naranja→amarillo que parpadea"),
  not as single-color text glyphs.
- S2: Silhouette — user chose "Vista lateral, mira hacia donde viaja": a side
  profile whose nose points right when the destination planet is to the right
  and left when it is to the left; when not travelling it keeps the last
  facing (initial facing: right).
- S3: Exhaust — "La llama queda detrás y reemplaza la estela actual": the
  flame is drawn behind the ship (opposite the nose); the `WARP_TRAIL` glyph
  underlay is removed. While travelling a longer plume trails behind the ship.
- S4: Size — user chose "Más ancha, misma altura (recomendado)": the sprite is
  11 columns x 3 rows (6 subpixel rows). `SHIP_GUTTER_HEIGHT` stays 3 and
  `MIN_FULL_HEIGHT` stays 13; planet cards do not move.
- S5: Unchanged behavior: ship position per phase (idle/travelling in the lane,
  descending/ascending interpolation, docked over the card top row), the
  two-step enter, navigation keys, compact mode showing no ship, the 120 ms
  flicker in normal mode, and reduced motion pinning the ship to frame 0.
- S6: Cells of the sprite that are transparent leave whatever is behind them
  (starfield, planet disc) untouched.

## Design (parent decisions, settled)
Pixel map, facing right, 11 columns x 6 subpixel rows (`.` = transparent):

```
r0  ..HH.......
r1  ..HHHHCC...
r2  FEHHHHCCHH.
r3  FEAAAAAAHHH
r4  ..hhhhhhh..
r5  ...hhh.....
```

Tones: `H` hull light (200,206,216); `h` hull shadow (110,118,134); `C` cockpit
(90,200,255); `A` accent stripe (255,215,0); `E` engine nozzle (60,64,76);
`F` flame: frame 0 (255,140,40), frame 1 (255,220,90).
Facing left = the same map mirrored horizontally.
Travel plume: extra cells directly behind the ship on subpixel rows r2-r3,
frame 0 = 4 columns, frame 1 = 3 columns, colors fading from (255,160,50)
next to the ship to (120,50,30) at the far end.

## Tasks
- [x] T1 (S1-S4, S6 data side, commit beb721f): pure sprite module `src/tui/ship_sprite.rs`
  (pixel map, tones, mirroring, plume, half-block cell output) and `Facing` in
  `ShipAnimation`. Tests first. Route: delegated writer.
- [x] T2 (S1-S6, commit c1e2d8d): `render_ship_sprite` paints the new cells; remove
  `SHIP_FRAMES`, `SHIP_FRAME_WIDTH`, `WARP_TRAIL`; adapt the ship tests in
  `ui.rs`/`ascii.rs` keeping every behavior assertion. Route: delegated writer.
- [x] T3 (S1-S5, text-verified; the user's visual verdict is pending): one scripted pty visual capture of the map (idle, travelling
  right, travelling left, docked) for the user to judge. Route: parent.

## Log
- L1 (user, verbatim): "Vamos a trabajarn en el rediseño de la nave, se ve horrible"
- L2 (user decisions, verbatim option labels): acabado = "Mismo acabado que los
  planetas (recomendado)"; silueta = "Vista lateral, mira hacia donde viaja"
  ("La llama queda detrás y reemplaza la estela actual."); tamaño = "Más
  ancha, misma altura (recomendado)".
- L4 (T1 done, beb721f): delegated writer. `src/tui/ship_sprite.rs`
  (`ship_cells`, `plume_cells`, 4 tests) and `Facing` in `ShipAnimation`
  (2 tests). RED 5 failed -> GREEN 7 passed; `cargo test` 327 lib passed,
  clippy `-D warnings` and `fmt --check` green. `HalfBlockCell` already had
  the needed derives.
- L5 (T2 done, c1e2d8d): delegated writer. `render_ship_sprite` paints
  `ship_cells`/`plume_cells` through `paint_half_block` (now `pub(crate)`);
  `SHIP_FRAMES`, `SHIP_FRAME_WIDTH`, `WARP_TRAIL` deleted. Ship tests locate
  the ship by the cockpit tone and the plume by its near tone; new
  `idle_ship_paints_no_plume` and a leftward travel case. The travel test now
  pins `ShipAnimation::new(0)` because `App::new()` loads the saved progress.
  RED 8 failed -> GREEN; `cargo test` 328 lib + 2 integration passed, clippy
  `-D warnings` and `fmt --check` green, grep for the removed names empty.
  Slice boundary: beb721f (data, 340 lines) and c1e2d8d (renderer + tests)
  are separate commits; together they pass the ~400-line slice.
- L6 (T3 done): parent. pty+pyte capture of the release binary at 120x40 with
  `XDG_DATA_HOME` on a copy of the progress file; script and PNGs live outside
  the repository in `/tmp/mecanopro-ship/` (`capture.py`, `before/`, `after/`).
  Text evidence from the screen cells: idle ship in the gutter rows above the
  selected card, nose right; while travelling right the plume cell is left of
  the ship (x 46, ship from x 47); while travelling left the sprite is
  mirrored and the plume is right of it (x 61, ship x 50-60); idle keeps the
  left facing; docked ship sits two rows lower, over the card's top row; no
  plume when idle or docked. A hop lasts 140 ms, so the plume is only on
  screen for that long. The parent could not view the PNGs in that session:
  the aesthetic verdict is the user's.
- L3 (exploration): current ship is `AsciiArt::SHIP_FRAMES` (7x3, `Theme::ACCENT`
  text spans) drawn by `render_ship_sprite` (`src/tui/ui.rs:501`); planets use
  `HalfBlockCell { upper, lower: Option<Rgb> }` (`src/tui/planets/halfblock.rs:40`)
  painted by the private `paint_half_block` (`src/tui/components/planet_sphere.rs:78`).
  Tests pinning the old glyphs (`◄███►`, `◄`/`►`, `═`): `ui.rs` 1332, 1367-1397,
  1576, 1710, 1784, ~1838-1906, 1908, 1995-2010; `ascii.rs` 254-283.
