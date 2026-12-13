# Observatory: the ship orbits the planet, then the lesson list opens

Today the observatory shows the planet rotating forever until Enter. Now the
ship flies one orbit around the planet and the lesson list opens by itself.
Branch: `feat/ship-redesign` (continues on the unmerged ship sprite).

## Specs
- S1: "Ahora quiero la animación que la nave orbitando ese planeta": while the
  observatory is open the ship sprite flies one full orbit around the big
  planet disc. Per the user's sketch it starts at the left of the disc, crosses
  in front of it slightly below the equator moving right, then goes around
  behind the disc moving left, back to the left side.
- S2: While the ship is on the far half of the orbit, the parts of it that
  overlap the planet disc are hidden (same rule as the moon). On the near half
  it is painted over the disc.
- S3: "Y luego, la animación termina y me muestra la lista de las lecciones":
  when the orbit ends the view changes to the planet's lesson list by itself,
  reaching exactly the state Enter reaches today.
- S4: The orbit lasts 3 seconds (user chose "Unos 3 segundos (recomendado)").
- S5: Keys keep working during the orbit: Enter opens the lesson list at once,
  Esc returns to the map. Opening the observatory again restarts the orbit
  from the beginning.
- S6: Reduced motion keeps today's behavior: no ship orbit, no automatic
  change of view; the frozen observatory waits for Enter or Esc.
- S7: Planet rotation, rings, moon, orbit dots and the info panel keep
  rendering as today.

## Design (parent decisions, settled)
- Timer: `ORBIT: Duration = 3000 ms` in `src/tui/animation.rs`; `App` holds a
  private `orbit_elapsed: Duration`, reset to zero every time the view becomes
  `Observatory`. `App::orbit_progress() -> Option<f32>` is
  `Some(elapsed / ORBIT)` clamped to `0.0..=1.0` only when the view is
  `Observatory` and reduced motion is off; otherwise `None`.
- Auto-advance: `advance_animation(dt)` adds `dt` to `orbit_elapsed` only when
  `orbit_progress()` is `Some`; when `orbit_elapsed >= ORBIT` it calls
  `open_planet_lessons()`.
- Path: `theta = PI + TAU * progress`; center `x = cx + orbit_x * cos(theta)`,
  `y = cy - orbit_y * sin(theta)`, with `orbit_x = Rx + 3 * CELL_ASPECT` and
  `orbit_y = Ry * 0.35` (`Rx`, `Ry` = the disc's half width and half height in
  cells). `sin(theta) > 0` is the far half (behind), as for the moon.
- Facing: `Right` while `progress < 0.5` (near half, moving right), `Left`
  otherwise. The travel plume is always drawn behind the ship on sprite row 1.
  Thruster frame = `(t / 120 ms) % 2`.
- Paint order: after the rings and the moon.

## Tasks
- [x] T1 (S3-S6 state, commit b317100): orbit timer, `orbit_progress`, automatic opening of
  the lesson list, key behavior during the orbit. Route: delegated writer.
- [x] T2 (S1, S2, S6, S7 render, commit e563eca): `render_observatory` paints the orbiting
  ship with occlusion; wire `orbit_progress` from `ui.rs`. Route: delegated
  writer.
- [x] T3 (S1-S5): pty capture of the orbit (front pass, behind, lesson list
  reached without a key) checked by the parent on the PNGs. Route: parent.

## Log
- L1 (user, verbatim): "[Image#1]  ahoora quiero animar esta parte, ahora solo
  se ve una animación infinita de un planeta girando. Ahora quiero la animación
  que la nave orbitando ese planeta. Y luego, la animación termina y me muestra
  la lista de las lecciones"
- L2 (user's image): observatory screenshot with a red square at the upper
  left of the disc (start) and a red curve crossing the front of the disc below
  the equator to the right edge, curling around behind it.
- L3 (user decision): duration = "Unos 3 segundos (recomendado)".
- L5 (T1 done, b317100): delegated writer. `ORBIT` (3000 ms),
  `App::orbit_elapsed`, private `enter_observatory()`, `orbit_progress()`;
  `advance_animation` opens the lessons when the orbit ends. 8 tests (6 in
  `app.rs`, 2 in `event.rs`). RED = compile error on the missing method ->
  GREEN; `cargo test` 336 lib + 2 passed, clippy `-D warnings` and
  `fmt --check` green. Slice boundary: this branch now holds the ship sprite
  (beb721f, c1e2d8d) and the orbit (b317100 onward) as separate commits; the
  branch is past the ~400-line slice.
- L6 (incident, user data): during T2 the user's real
  `~/.local/share/mecanopro/progress.json` was found emptied (1 lesson instead
  of 100) and its sibling `piper` directory gone; the data directory had been
  recreated at 14:17:10. Established: the test suite read and wrote the real
  file (111 test call sites used `App::new()`), and the file's mtime matched a
  `cargo test` run to the second. Not established: what removed the directory
  (the project has no directory-removal code). The user closed the running
  app and the parent restored the file from the 13:54 capture copy (sha256
  prefix 34f41bd8d22b4739, verified equal). `piper` had no copy.
- L7 (fix, 7049329): under test `App::new()` builds on a private
  `tempfile::TempDir` held in a `#[cfg(test)]` field; production path
  unchanged. `finished_session_relights_passed_tier_card_conquered` now seeds
  its own stored progress (it only passed because the real file had the rest
  of Tier1 passed). Verified on that commit alone with
  `XDG_DATA_HOME=$(mktemp -d) cargo test`: 337 passed, 0 files written to the
  default data location; clippy and fmt green. Rule for this repository until
  merged everywhere: run `cargo test` with a throwaway `XDG_DATA_HOME`.
- L8 (T2 done, e563eca): delegated writer. `render_observatory` takes
  `orbit: Option<f32>` and paints the ship and plume after the moon, skipping
  cells inside the disc on the far half; `SHIP_ORBIT = 3`, `SHIP_SQUASH =
  0.35`; `#[allow(clippy::too_many_arguments)]` on the function (8th parameter
  set by the design). 7 tests in `planet_sphere.rs`, 2 in `ui.rs`. Full suite
  in the worktree: 346 lib + 2 passed, real progress checksum unchanged
  before and after.
- L9 (T3 done): parent. pty+pyte capture of the release binary at 120x40 on a
  copy of the progress file (planet SIMBOLOS), PNGs viewed by the parent, in
  `/tmp/mecanopro-ship/orbit/` (outside the repository). About 0.15 s in: ship
  left of the disc, nose right, plume behind. About 0.75 s: ship painted over
  the disc below the equator. About 1.5 s: ship right of the disc. About
  2.25 s: no ship cell on screen (behind the disc); planet, rings, moon and
  panel intact. About 3.5 s with no key pressed: the lesson list of the planet
  is on screen. Real progress checksum unchanged by the capture.
- L10 (native review, lineage review-b4477138e03fff9e): approved and
  acknowledged for the whole branch against 2111187 (lenses risk and
  reliability, 2 reviewer runs). Three non-blocking findings:
  R3-001 (the isolation test asserted the default progress file does not
  exist, so it failed on any machine where the app is in use): reproduced
  with a data home holding a progress file, fixed by comparing the file's
  bytes before and after; full suite 346 + 2 passed on that data home and
  the file stayed byte-identical. R3-002 (a click entry might skip the orbit
  reset): checked, does not apply; the click calls `confirm_planet`, and
  `enter_observatory` (`app.rs`) is the only assignment of the view.
  R3-003 (doc claimed no test ever touches the real file, but `tests/` links
  the non-test build): doc comment narrowed; `tests/` does not use `App`
  today.
- L11 (merge of master, user request "merge a develop y main; push a develop
  y main"; this repository's main branch is `master`): master had gained 11
  commits from other sessions, including its own test isolation
  (`fix/tests-isolate-progress`) and the installer. Conflicts only in
  `src/tui/app.rs` and `src/tui/ui.rs`, both between the two isolation
  fixes: kept master's `App::new()` test constructor and its seeding of the
  Tier1 relight test, plus this branch's `orbit_elapsed` field and the
  fixture-premise assertion. Verified on the merged tree with a throwaway
  `XDG_DATA_HOME`: 347 lib + 15 installer + 2 integration tests passed, 0
  files written to the default data location, clippy `-D warnings` green.
  `cargo fmt --check` reports `tests/installer.rs`, which comes from master
  unchanged and was left as is.
- L4 (exploration): `CurrentView::Observatory` (`src/tui/app.rs:49`) is entered
  by `confirm_planet` (`app.rs:406`) and by a click on the docked card
  (`src/tui/event.rs:48`); its keys are Enter -> `open_planet_lessons`
  (`app.rs:433`) and Esc -> `leave_planet_lessons` (`app.rs:465`)
  (`event.rs:202-206`). Time: `tick` -> `advance_animation(dt)` (`app.rs:133`);
  the observatory renders from `app.ship.total_elapsed()` (never resets).
  `render_observatory(f, area, tier_idx, planet_name, status, t,
  reduced_motion)` is at `src/tui/components/planet_sphere.rs:150`; the moon is
  hidden when `sin(theta) > 0 && in_disc(...)` (`in_disc` at `:264`). The ship
  is not drawn on the observatory today.
