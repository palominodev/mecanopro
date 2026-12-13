# Planet visual upgrade: half-block true-color rendering

Replace the 5-glyph brightness ramp (`·░▒▓█`) planet discs with half-block (`▀`)
true-color rendering: 2 vertical subpixels per terminal cell, smooth RGB shading.
Branch: `feat/planet-visual-upgrade`. Framework stays Ratatui (user decision).

## Specs
- S1: Planet discs render with half-block cells (`▀` with foreground = upper
  subpixel RGB, background = lower subpixel RGB), doubling vertical resolution
  versus the current one-glyph-per-cell disc.
- S2: Shading is a continuous RGB gradient: each subpixel's Lambert value maps
  to a color interpolated between a dark (night) tone and the palette's
  primary/secondary terrain colors — no quantized 5-step glyph ramp in the
  rendered disc. Rim glow is preserved as a brightness lift on limb subpixels.
- S3: Cells fully outside the disc stay transparent (no character painted over
  the starfield/background).
- S4: Rotation animation and the reduced-motion mode keep working exactly as
  before: reduced motion freezes rotation, it does not change the new shading.
- S5: The navigation/map view (planet band, ship, dock indicator, labels) uses
  the new discs and keeps current behavior (navigation keys, two-step enter,
  dock-hold semantics) unchanged.
- S6: Terminals without true color still get a recognizable disc: colors fall
  through ratatui's `Color::Rgb` as today (no new terminal detection code).

## Tasks
- [x] T1 (core planets, S1-S3): pure half-block shading pipeline in
  `src/tui/planets/`: 2x-vertical supersampled raycast, Lambert -> RGB gradient
  (new `palette.rs` interpolation), per-cell `(upper: Rgb, lower: Rgb, inside)`
  output. Keep `RAMP`/`shade_disc` until T2 removes their last caller. Tests
  first. Route: delegated writer.
- [x] T2 (renderer, S1-S6): `planet_sphere.rs` renders the half-block cells;
  wire map/navigation views; preserve rotation + reduced motion; delete the
  glyph-ramp path and its dead tests; adapt affected tests. Route: delegated
  writer.
- [x] T3 (polish + visual check, S5): map view polish (starfield/labels/dock
  styling consistent with theme.rs) and one scripted pty visual check of the
  map and a planet view; record evidence. Route: delegated writer.

## Log
- L1 (user, verbatim): "Vamos a mejorar el diseño y la interfaz, lo veo muy
  pixeliada. Ademas de muy poco creible, me gustaría que se pueda usar algún
  tipo de framework de TUI para poder diseñar mejor y tener un mejor acabado,
  revisa opciones en internet"
- L2 (user decisions): path = redesign on Ratatui (recommended option);
  "No vamos a utilizar imagenes"; priority = planet map / navigation.
- L4 (T1 done): delegated writer. New src/tui/planets/halfblock.rs (HalfBlockCell, SubpixelDisc, shade_disc_halfblock(cfg,status,phase,cols,rows) — shade_disc signature minus the output buffer, 1:1 swap for T2), palette lerp/night, mod.rs exports. 8 tests, RED->GREEN evidence. Aspect: no CELL_ASPECT change needed (sample_sphere normalizes per-axis; rows*2 covers the same area). surface.rs returns step 0..=4 -> base color = lerp(secondary, primary, step/4). cell() returns BLANK out of range (no panic). cargo test 331+2, clippy -D warnings, fmt --check green. T2 note: SubpixelDisc allocates a Vec per frame; decide if acceptable in render path. S2,S3 covered; S1 data side only.
- L5 (T2 done): delegated writer. planet_sphere.rs: both call sites use shade_disc_halfblock via paint_half_block ('▀' fg=upper/bg=lower; '▄' when only the lower subpixel is on-disc — accepted deviation, avoids painting terminal default); clipped_cell() shared with paint(). Glyph path deleted: RAMP, ShadedCell, shade_disc, ramp_step, lit_step, modulate + dead tests; kept lambert/is_rim/sun_* (callers in halfblock.rs / public API). ui.rs test helpers: contains_half_block, lane_cells (rotation now shows only as color), lane_light palette-normalized. Parent fixed dangling doc link in halfblock.rs:74 inline. Evidence (parent run): cargo test 321+2 ok, clippy -D warnings ok, fmt --check ok; rg RAMP|ShadedCell|shade_disc only doc text. S1,S3-S6 covered (S2 via T1 data + gradient tests).
- L6 (T3 done): delegated writer. (a) No-op with grep evidence: every map-chrome color already comes from theme.rs (ui.rs map code has zero hardcoded Color::; planet_sphere.rs only builds Color::Rgb in tone() for planet palette data). (b) Visual check, pty+pyte on the release binary, run once, XDG_DATA_HOME on a copy: menu shows 4 discs of 72 cells with 78-109 distinct RGB colors each; observatory disc 677 cells, 408 distinct colors; half-block glyphs with RGB fg/bg confirmed; clean exit via keys. Script's automated menu PASS=False was a false positive (MECANOPRO banner letters grouped as 4-cell "discs"); manual read of snap_menu.txt confirms the real discs pass. S5 covered.
- L7 (review pending): native review START failed twice with provider-unavailable (no automatic retry; gentle-ai CLI absent from PATH in that session). No lineage created. User decision: retry the native review in a later session before merging. Candidate: branch vs 8784109, target sha256:d0349b1098b11935612d91bc4e53a30a729a8797bd9ba55988ee400c9aa84c4d.
- L3 (diagnosis): pixelation comes from `RAMP: ['·','░','▒','▓','█']` in
  `src/tui/planets/lighting.rs` (5 quantized glyph steps). Palette already has
  `Rgb` (`src/tui/planets/palette.rs`). Renderer: `planet_sphere.rs` (1273
  lines). Half-block + 24-bit color removes the quantization.
