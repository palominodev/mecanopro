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
- [ ] T1 (S3-S6 state): orbit timer, `orbit_progress`, automatic opening of
  the lesson list, key behavior during the orbit. Route: delegated writer.
- [ ] T2 (S1, S2, S6, S7 render): `render_observatory` paints the orbiting
  ship with occlusion; wire `orbit_progress` from `ui.rs`. Route: delegated
  writer.
- [ ] T3 (S1-S5): pty capture of the orbit (front pass, behind, lesson list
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
