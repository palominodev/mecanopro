use crate::core::curriculum::Curriculum;
use crate::core::engine::TypingEngine;
use crate::core::metrics::MetricsCalculator;
use crate::core::model::{Lesson, SessionKind, SessionMetrics, SessionSummary, Tier, UserProgress};
use crate::core::words::observations_from_text_strokes;
use crate::storage::ProgressRepository;
use crate::tui::animation::{ORBIT, ShipAnimation, ShipPhase};
use crate::tui::planet_layout::{MenuRow, build_rows};
use std::time::{Duration, Instant};

/// D10: env pin enabling reduced motion. Read exactly once per `App`
/// construction (`with_repository`); value `"1"` means on. No runtime
/// re-read and no settings UI — the hot path never touches the env.
const REDUCED_MOTION_ENV: &str = "MECANOPRO_REDUCED_MOTION";

/// Demo recordings: when set, every practice session types this text
/// instead of the lesson's own text, and no session result is saved.
/// Read once per `App` construction.
const DEMO_TEXT_ENV: &str = "MECANOPRO_DEMO_TEXT";

/// Test-only parallelism guard for [`REDUCED_MOTION_ENV`]. The lib tests
/// run on parallel threads and every `App::new()`/`with_repository` reads
/// the variable, so the env-mutating reduced-motion test's construction
/// window leaked the pin into sibling constructions — observed as 1–6
/// flaky failures in 8 of 10 runs before this lock. Choice: an `RwLock` instead of a plain
/// `Mutex`, so the hundreds of non-mutating `App::new()` constructions
/// keep running fully in parallel (read lock) while the single env test
/// takes the write lock for its whole mutation window. `App::new()` takes
/// the read side under `#[cfg(test)]`; production builds are unchanged.
#[cfg(test)]
pub(crate) static REDUCED_MOTION_ENV_RW: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// Reader side of [`REDUCED_MOTION_ENV_RW`]; a poisoned lock is fine — a
/// panicked sibling test must not cascade into unrelated failures.
#[cfg(test)]
fn reduced_motion_env_read() -> std::sync::RwLockReadGuard<'static, ()> {
    REDUCED_MOTION_ENV_RW
        .read()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentView {
    MainMenu,
    Practice,
    Summary,
    Stats,
    History,
    PlanetLessons,
    /// Docked-planet observatory: the large ray-cast sphere view opened
    /// by confirming a docked ship. Enter opens the lessons, Esc
    /// ascends back to the galaxy map.
    Observatory,
}

/// Panel shown by the Stats view's tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatsTab {
    Keyboard,
    Evolution,
    Table,
}

pub struct App {
    pub current_view: CurrentView,
    /// Tab selected in [`CurrentView::Stats`]; starts on the keyboard heatmap.
    pub stats_tab: StatsTab,
    /// D1 docked representation: `true` once a descend has landed on the
    /// selected planet (maintained by the private settle helper), `false`
    /// everywhere else. NOT derivable from `ship.is_idle()` — idle-at-target
    /// is also the startup and post-travel state. While docked the galaxy
    /// map keeps rendering and `confirm_planet` opens the observatory
    /// instead of starting another descend; the dock holds through the
    /// observatory and lifts when its Enter opens the lessons or its Esc
    /// ascends away.
    pub docked: bool,
    pub repository: ProgressRepository,
    pub user_progress: UserProgress,
    pub selected_lesson_index: usize,
    pub selected_planet_index: usize,
    pub current_engine: Option<TypingEngine>,
    pub last_session_metrics: Option<SessionMetrics>,
    pub last_session_passed: bool,
    pub should_quit: bool,
    pub ship: ShipAnimation,
    /// D10 reduced motion: `true` when `MECANOPRO_REDUCED_MOTION == "1"` at
    /// construction. Transitions then start and immediately finish (the
    /// dock lands instantly) and every render call site pins its sprite
    /// frame to 0, so nothing on screen animates.
    pub reduced_motion: bool,
    /// Practice text override from `MECANOPRO_DEMO_TEXT`, for scripted demos.
    pub demo_text: Option<String>,
    pub last_tick: Instant,
    /// Time spent in the current observatory orbit; reset to zero each
    /// time the view becomes [`CurrentView::Observatory`].
    orbit_elapsed: Duration,
    /// Test builds only: the per-`App` temp directory backing the
    /// repository created by `App::new()`; dropped (and deleted) with the
    /// `App`. `None` when built through `with_repository`.
    #[cfg(test)]
    _test_data_dir: Option<tempfile::TempDir>,
}

impl App {
    /// Production constructor: loads progress from the real XDG-resolved
    /// `progress.json` via `ProgressRepository::new()`.
    #[cfg(not(test))]
    pub fn new() -> Self {
        Self::with_repository(ProgressRepository::new())
    }

    /// Test-build constructor: never touches the real progress file. Each
    /// call gets a fresh temp directory (kept alive in `_test_data_dir`
    /// and deleted when the `App` drops), so tests neither read nor write
    /// the developer's `progress.json` and never share state with each
    /// other through it.
    #[cfg(test)]
    pub fn new() -> Self {
        // Serialize this construction against the one env-mutating
        // reduced-motion test (see REDUCED_MOTION_ENV_RW).
        let _env_read = reduced_motion_env_read();
        let dir = tempfile::TempDir::new().expect("test temp data dir");
        let repository = ProgressRepository::with_path(dir.path().join("progress.json"));
        let mut app = Self::with_repository(repository);
        app._test_data_dir = Some(dir);
        app
    }

    /// Test seam: builds an `App` around a caller-supplied `repository`
    /// instead of `ProgressRepository::new()`'s real XDG-resolved path.
    /// Production `App::new()` uses that real path; test builds of
    /// `App::new()` use a per-call temp directory and never touch the real
    /// progress file. Use this constructor when a test needs to control
    /// the repository location itself (e.g. to reopen it afterwards).
    pub fn with_repository(repository: ProgressRepository) -> Self {
        let user_progress = repository.load();
        let selected_planet_index = user_progress.unlocked_tier.index();
        // D10: read once, here — never in the render/event hot path.
        let reduced_motion = std::env::var(REDUCED_MOTION_ENV).as_deref() == Ok("1");
        let demo_text = std::env::var(DEMO_TEXT_ENV)
            .ok()
            .filter(|text| !text.is_empty());

        Self {
            current_view: CurrentView::MainMenu,
            stats_tab: StatsTab::Keyboard,
            docked: false,
            repository,
            user_progress,
            selected_lesson_index: 0,
            selected_planet_index,
            current_engine: None,
            last_session_metrics: None,
            last_session_passed: false,
            should_quit: false,
            ship: ShipAnimation::new(selected_planet_index),
            reduced_motion,
            demo_text,
            last_tick: Instant::now(),
            orbit_elapsed: Duration::ZERO,
            #[cfg(test)]
            _test_data_dir: None,
        }
    }

    /// Clock adapter: advances the ship animation by the elapsed time since
    /// the last tick. Deliberately not unit-tested (a 3-line wrapper around
    /// [`Self::advance_animation`]); covered by [`Self::advance_animation`]'s
    /// own tests, which drive `Duration` directly.
    pub fn tick(&mut self, now: Instant) {
        let dt = now.saturating_duration_since(self.last_tick);
        self.last_tick = now;
        self.advance_animation(dt);
    }

    /// Advances the ship animation by `dt`. Pure with respect to wall-clock
    /// time — tests drive this directly instead of sleeping or calling
    /// `Instant::now()`. A descend that settles during the advance docks
    /// the ship (`docked = true`) without ever flipping the view (D2:
    /// auto-flip is gone; the map keeps rendering the docked ship).
    /// While the observatory orbit runs, `dt` also advances it, and the
    /// orbit's end opens the lesson list exactly as the observatory's
    /// Enter does.
    pub fn advance_animation(&mut self, dt: Duration) {
        let was_descending = self.ship.phase() == ShipPhase::Descending;
        self.ship.advance(dt);
        self.settle_dock(was_descending);

        if self.orbit_progress().is_some() {
            self.orbit_elapsed += dt;
            if self.orbit_elapsed >= ORBIT {
                self.open_planet_lessons();
            }
        }
    }

    /// Fraction of the observatory ship orbit already flown, clamped to
    /// `0.0..=1.0`. `None` outside [`CurrentView::Observatory`] and under
    /// reduced motion (D10), where no orbit runs.
    pub fn orbit_progress(&self) -> Option<f32> {
        if self.current_view == CurrentView::Observatory && !self.reduced_motion {
            Some((self.orbit_elapsed.as_secs_f32() / ORBIT.as_secs_f32()).clamp(0.0, 1.0))
        } else {
            None
        }
    }

    /// The only way into [`CurrentView::Observatory`]: every entry restarts
    /// the ship orbit from its beginning.
    fn enter_observatory(&mut self) {
        self.current_view = CurrentView::Observatory;
        self.orbit_elapsed = Duration::ZERO;
    }

    /// Instantly finishes any in-flight ship animation (travel, descend, or
    /// ascend), docking when the finished transition was a descend. Both
    /// event handlers call this before acting on a key or mouse event, so
    /// an input never has to wait for the animation — and a key pressed
    /// mid-descent lands docked, letting the same key dispatch open the
    /// lessons in one press (never swallowed by the dock window).
    pub fn finish_ship_animation(&mut self) {
        let was_descending = self.ship.phase() == ShipPhase::Descending;
        if !self.ship.is_idle() {
            self.ship.complete();
        }
        self.settle_dock(was_descending);
    }

    /// D3 landing detection: a transition that WAS descending and is now
    /// idle has landed — set `docked`. Called from exactly two places
    /// ([`Self::advance_animation`] and [`Self::finish_ship_animation`]);
    /// capturing `was_descending` before the mutation is what makes the
    /// distinction between "just landed" and "was already parked".
    fn settle_dock(&mut self, was_descending: bool) {
        if was_descending && self.ship.is_idle() {
            self.docked = true;
        }
    }

    /// D10 reduced motion: called right after any transition starts, so the
    /// flight/descend/ascend completes in the same call — motion-sensitive
    /// users see only the result, never the animation.
    fn settle_instantly_if_reduced(&mut self) {
        if self.reduced_motion {
            self.finish_ship_animation();
        }
    }

    /// Event-poll interval: fast (16ms, ~60fps) while the ship animates,
    /// while the galaxy map is on screen (it always animates — ambient
    /// planet frames), or while the observatory is on screen (the docked
    /// planet spins and its moon orbits); slow (50ms) elsewhere to avoid
    /// burning CPU. Reduced motion (D10) short-circuits to the slow
    /// cadence: nothing animates, so nothing justifies the fast poll.
    pub fn poll_interval(&self) -> Duration {
        if self.reduced_motion {
            Duration::from_millis(50)
        } else if !self.ship.is_idle()
            || self.current_view == CurrentView::MainMenu
            || self.current_view == CurrentView::Observatory
        {
            Duration::from_millis(16)
        } else {
            Duration::from_millis(50)
        }
    }

    pub fn available_lessons(&self) -> Vec<Lesson> {
        Curriculum::all_lessons()
    }

    pub fn selected_lesson(&self) -> Option<Lesson> {
        self.available_lessons()
            .get(self.selected_lesson_index)
            .cloned()
    }

    pub fn start_practice(&mut self, mut lesson: Lesson) {
        if let Some(text) = &self.demo_text {
            lesson.text = text.clone();
        }
        self.current_engine = Some(TypingEngine::new(lesson));
        self.current_view = CurrentView::Practice;
    }

    pub fn select_stats_tab(&mut self, tab: StatsTab) {
        self.stats_tab = tab;
    }

    /// Keyboard → Evolution → Table → Keyboard.
    pub fn next_stats_tab(&mut self) {
        self.stats_tab = match self.stats_tab {
            StatsTab::Keyboard => StatsTab::Evolution,
            StatsTab::Evolution => StatsTab::Table,
            StatsTab::Table => StatsTab::Keyboard,
        };
    }

    /// Reverse of [`Self::next_stats_tab`].
    pub fn prev_stats_tab(&mut self) {
        self.stats_tab = match self.stats_tab {
            StatsTab::Keyboard => StatsTab::Table,
            StatsTab::Evolution => StatsTab::Keyboard,
            StatsTab::Table => StatsTab::Evolution,
        };
    }

    /// Weak keys (error rate > 4% or mean latency > 400 ms), worst error
    /// rate first; ties ordered by char ascending.
    pub fn weak_keys_ranked(&self) -> Vec<char> {
        let mut weak: Vec<(char, f64)> = self
            .user_progress
            .key_stats
            .iter()
            .filter(|(_, stat)| stat.error_rate() > 4.0 || stat.avg_latency_ms() > 400.0)
            .map(|(&c, stat)| (c, stat.error_rate()))
            .collect();
        weak.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        weak.into_iter().map(|(c, _)| c).collect()
    }

    pub fn start_adaptive_drill(&mut self) {
        // The drill only checks membership in this list, so the ranked
        // order is harmless and keeps one definition of "weak key".
        let weak_keys = self.weak_keys_ranked();

        let drill =
            Curriculum::generate_weak_word_drill(&self.user_progress.word_stats, &weak_keys);
        self.start_practice(drill);
    }

    pub fn handle_key_input(&mut self, ch: char) {
        if let Some(engine) = &mut self.current_engine {
            let completed = engine.handle_char(ch, Instant::now());
            if completed {
                self.finish_current_session();
            }
        }
    }

    pub fn finish_current_session(&mut self) {
        if let Some(engine) = &self.current_engine {
            let metrics = engine.current_metrics();
            let passed = MetricsCalculator::meets_progression_gate(&metrics, &engine.lesson.tier);

            let summary = SessionSummary {
                cpm: metrics.cpm,
                raw_wpm: metrics.raw_wpm,
                net_wpm: metrics.net_wpm,
                accuracy: metrics.accuracy,
                consistency: metrics.consistency,
                total_keystrokes: metrics.total_keystrokes,
                correct_keystrokes: metrics.correct_keystrokes,
                error_count: metrics.error_count,
            };
            // An adaptive drill is absent from `available_lessons()` by
            // construction (`Curriculum::generate_weak_word_drill`), so its
            // id is the only signal `finish_current_session` has to tell it
            // apart from a real curriculum lesson. Routing it as
            // `SessionKind::Drill` here is the adaptive-drill fix: a drill
            // structurally cannot write a `completed_lessons` entry, since
            // `repository::record_session_result` only does that inside its
            // `SessionKind::Lesson` arm.
            let kind = if engine.lesson.id == Curriculum::ADAPTIVE_DRILL_ID {
                SessionKind::Drill
            } else {
                SessionKind::Lesson {
                    lesson_id: engine.lesson.id.clone(),
                    tier: engine.lesson.tier,
                    passed,
                }
            };

            let word_observations = observations_from_text_strokes(&engine.keystrokes);
            // Demo mode types a text that is not the lesson's, so its result
            // must never count as real progress.
            if self.demo_text.is_some() {
                // Nothing is saved; the summary below still shows.
            } else if let Ok(updated_progress) = self.repository.record_session_result(
                kind,
                &summary,
                metrics.elapsed.as_secs(),
                &engine.keystrokes,
                &word_observations,
            ) {
                self.user_progress = updated_progress;
            }

            self.last_session_metrics = Some(metrics);
            self.last_session_passed = passed;
            self.current_view = CurrentView::Summary;
        }
    }

    pub fn restart_current_session(&mut self) {
        if let Some(engine) = &self.current_engine {
            let lesson = engine.lesson.clone();
            self.start_practice(lesson);
        }
    }

    pub fn next_lesson(&mut self) {
        let lessons = self.available_lessons();
        if self.selected_lesson_index + 1 < lessons.len() {
            self.selected_lesson_index += 1;
            if let Some(next) = lessons.get(self.selected_lesson_index).cloned() {
                self.start_practice(next);
            }
        } else {
            self.return_from_session();
        }
    }

    pub fn move_selection_up(&mut self) {
        let (min, _) = self.selection_bounds();
        if self.selected_lesson_index > min {
            self.selected_lesson_index -= 1;
        }
    }

    pub fn move_selection_down(&mut self) {
        let (_, max) = self.selection_bounds();
        if self.selected_lesson_index < max {
            self.selected_lesson_index += 1;
        }
    }

    pub fn scroll_page_up(&mut self, amount: usize) {
        let (min, max) = self.selection_bounds();
        self.selected_lesson_index = self
            .selected_lesson_index
            .saturating_sub(amount)
            .clamp(min, max);
    }

    pub fn scroll_page_down(&mut self, amount: usize) {
        let (min, max) = self.selection_bounds();
        self.selected_lesson_index = (self.selected_lesson_index + amount).clamp(min, max);
    }

    pub fn scroll_to_top(&mut self) {
        let (min, _) = self.selection_bounds();
        self.selected_lesson_index = min;
    }

    pub fn scroll_to_bottom(&mut self) {
        let (_, max) = self.selection_bounds();
        self.selected_lesson_index = max;
    }

    pub fn selected_tier(&self) -> Tier {
        Tier::ALL[self.selected_planet_index]
    }

    /// Section-grouped display rows for [`Self::selected_tier`]'s lesson
    /// list. Shared by [`crate::tui::ui::render_planet_lessons`] and
    /// [`crate::tui::event::EventHandler::handle_mouse`] so the rendered
    /// row order and the click hit-test row order can never drift.
    pub fn current_tier_rows(&self) -> Vec<MenuRow> {
        let tier = self.selected_tier();
        let lessons = self.available_lessons();
        let tier_lessons: Vec<(usize, &Lesson)> = lessons
            .iter()
            .enumerate()
            .filter(|(_, lesson)| lesson.tier == tier)
            .collect();
        let sections = Curriculum::all_sections();
        build_rows(&tier_lessons, &sections)
    }

    /// FLAT index of the lesson with `lesson_id` inside [`Self::available_lessons`],
    /// or `None` if it does not exist there (e.g. the adaptive drill lesson).
    pub fn flat_index_of(&self, lesson_id: &str) -> Option<usize> {
        self.available_lessons()
            .iter()
            .position(|l| l.id == lesson_id)
    }

    /// Valid `(min, max)` FLAT index range for `selected_lesson_index`.
    /// Inside [`CurrentView::PlanetLessons`], selection is clamped to the
    /// lessons of [`Self::selected_tier`] (the curriculum is tier-contiguous,
    /// so this is a single contiguous range). Everywhere else — and when the
    /// selected tier unexpectedly has no lessons — the full lesson list is
    /// the valid range.
    ///
    /// AWARENESS: this couples selection semantics to `current_view`, which
    /// is a latent blast-radius amplifier for any future test that enters
    /// `PlanetLessons` by calling [`Self::open_planet_lessons`] and then
    /// navigates before the flip — the view decides between the clamped
    /// tier range and the full curriculum range.
    /// Migrations accompany every `open_planet_lessons` call that asserts
    /// tier-clamped selection.
    fn selection_bounds(&self) -> (usize, usize) {
        let lessons = self.available_lessons();
        let full_range = (0, lessons.len().saturating_sub(1));

        if self.current_view != CurrentView::PlanetLessons {
            return full_range;
        }

        let tier = self.selected_tier();
        let tier_indices: Vec<usize> = lessons
            .iter()
            .enumerate()
            .filter(|(_, lesson)| lesson.tier == tier)
            .map(|(idx, _)| idx)
            .collect();

        match (tier_indices.first(), tier_indices.last()) {
            (Some(&min), Some(&max)) => (min, max),
            _ => full_range,
        }
    }

    /// Three-step Enter (D2): the first confirm, made while not docked,
    /// starts the descend toward the selected card; the second confirm,
    /// made while docked, opens the observatory (the dock holds — it is
    /// the docked view); the observatory's Enter then opens the lesson
    /// list. The view only ever flips through a confirm or the
    /// observatory's keys, never as an animation side effect — with one
    /// exception: the end of the observatory ship orbit opens the lesson
    /// list by itself (see [`Self::advance_animation`]).
    pub fn confirm_planet(&mut self) {
        if self.is_docked() {
            self.enter_observatory();
        } else {
            self.ship.descend();
            self.settle_instantly_if_reduced();
        }
    }

    /// `true` while the ship is visibly docked into the selected planet's
    /// sprite lane (D1). See the `docked` field doc for the full contract.
    pub fn is_docked(&self) -> bool {
        self.docked
    }

    /// Enters [`CurrentView::PlanetLessons`] for [`Self::selected_tier`],
    /// resuming on the first lesson of that tier without a passed
    /// [`crate::core::model::BestScore`], or the tier's first lesson if all
    /// are passed. The flip is direct (no deferral): this only runs once
    /// the ship is docked, and it ends the dock state — the galaxy map is
    /// left, so the next arrival starts a fresh descend. Public for the
    /// observatory's Enter key, which opens the lessons from the docked
    /// view (the event-layer keymap dispatches it).
    pub fn open_planet_lessons(&mut self) {
        let tier = self.selected_tier();
        let lessons = self.available_lessons();
        let tier_lessons: Vec<(usize, &Lesson)> = lessons
            .iter()
            .enumerate()
            .filter(|(_, lesson)| lesson.tier == tier)
            .collect();

        let target = tier_lessons
            .iter()
            .find(|(_, lesson)| {
                !self
                    .user_progress
                    .completed_lessons
                    .get(&lesson.id)
                    .map(|score| score.passed)
                    .unwrap_or(false)
            })
            .or_else(|| tier_lessons.first());

        if let Some(&(flat_idx, _)) = target {
            self.selected_lesson_index = flat_idx;
        }
        self.current_view = CurrentView::PlanetLessons;
        self.docked = false;
    }

    /// Leaves [`CurrentView::PlanetLessons`] back to the galaxy map,
    /// preserving [`Self::selected_planet_index`]. The ascend it starts
    /// forbids `docked` (invariant `docked => ship.is_idle()`), so the
    /// dock lifts here unconditionally.
    pub fn leave_planet_lessons(&mut self) {
        self.current_view = CurrentView::MainMenu;
        self.docked = false;
        self.ship.ascend();
        self.settle_instantly_if_reduced();
    }

    /// Returns from a finished/aborted practice session to
    /// [`CurrentView::PlanetLessons`], landing on the tier and row of the
    /// lesson that just ran. Falls back to [`CurrentView::MainMenu`] when
    /// that lesson has no place in the tier map (e.g. the adaptive drill).
    ///
    /// Derives the "just ran" lesson from `current_engine.lesson`, not from
    /// `selected_lesson_index`: `next_lesson()`'s end-of-list fallback calls
    /// this without ever advancing `selected_lesson_index`, so the engine's
    /// lesson is the only reliable signal for what just finished.
    pub fn return_from_session(&mut self) {
        let finished_lesson_id = self
            .current_engine
            .as_ref()
            .map(|engine| engine.lesson.id.clone());

        match finished_lesson_id.and_then(|id| self.flat_index_of(&id)) {
            Some(flat_idx) => {
                if let Some(lesson) = self.available_lessons().get(flat_idx) {
                    self.selected_lesson_index = flat_idx;
                    self.selected_planet_index = lesson.tier.index();
                }
                self.current_view = CurrentView::PlanetLessons;
            }
            None => {
                self.current_view = CurrentView::MainMenu;
            }
        }
        // D4: every snap_to path lifts the dock — the teleport re-parks the
        // ship at a planet without a landed descend behind it.
        self.docked = false;
        self.ship.snap_to(self.selected_planet_index);
    }

    /// Returns to the galaxy map, deriving [`Self::selected_planet_index`]
    /// from the tier of the lesson currently at `selected_lesson_index`.
    pub fn return_to_star_map(&mut self) {
        if let Some(lesson) = self.available_lessons().get(self.selected_lesson_index) {
            self.selected_planet_index = lesson.tier.index();
        }
        self.current_view = CurrentView::MainMenu;
        // D4: snap_to path — the dock cannot survive the teleport.
        self.docked = false;
        self.ship.snap_to(self.selected_planet_index);
    }

    /// Moves the selection one planet to the left (toward Tier 1, the
    /// band's left edge), saturating without wrap.
    pub fn move_planet_left(&mut self) {
        let before = self.selected_planet_index;
        self.selected_planet_index = self.selected_planet_index.saturating_sub(1);
        self.travel_ship_if_changed(before);
    }

    /// Moves the selection one planet to the right (toward Tier 7, the
    /// band's right edge), saturating without wrap.
    pub fn move_planet_right(&mut self) {
        let before = self.selected_planet_index;
        let max = Tier::ALL.len() - 1;
        self.selected_planet_index = (self.selected_planet_index + 1).min(max);
        self.travel_ship_if_changed(before);
    }

    pub fn planet_home(&mut self) {
        let before = self.selected_planet_index;
        self.selected_planet_index = 0;
        self.travel_ship_if_changed(before);
    }

    pub fn planet_end(&mut self) {
        let before = self.selected_planet_index;
        self.selected_planet_index = Tier::ALL.len() - 1;
        self.travel_ship_if_changed(before);
    }

    /// Starts a ship flight toward [`Self::selected_planet_index`] only when
    /// planet navigation actually moved it, avoiding a no-op `Traveling`
    /// transition on saturated up/home/end at the edges. An actual travel
    /// lifts the dock (D4): the ship leaves the lane core for the gutter.
    fn travel_ship_if_changed(&mut self, before: usize) {
        if self.selected_planet_index != before {
            self.docked = false;
            self.ship.travel_to(self.selected_planet_index);
            self.settle_instantly_if_reduced();
        }
    }
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{BestScore, PlanetStatus, Tier};

    #[test]
    fn new_app_in_tests_never_shares_progress() {
        let mut first = App::new();
        first.user_progress.unlocked_tier = Tier::Tier3SpanishOrthography;
        first
            .repository
            .save(&first.user_progress)
            .expect("saving progress must succeed");

        let second = App::new();
        assert_eq!(
            second.user_progress.unlocked_tier,
            Tier::Tier1Foundation,
            "a test-built App::new() must not see another App's saved progress"
        );
    }

    #[test]
    fn demo_text_replaces_the_practice_text() {
        let mut app = App::new();
        app.demo_text = Some("Quierez mehorar tu mevanogradia¡?".to_string());
        let lesson = app.selected_lesson().expect("a lesson must be selected");
        let id = lesson.id.clone();

        app.start_practice(lesson);

        let engine = app.current_engine.as_ref().expect("practice started");
        assert_eq!(engine.lesson.text, "Quierez mehorar tu mevanogradia¡?");
        assert_eq!(engine.lesson.id, id, "only the text changes");
    }

    #[test]
    fn practice_keeps_the_lesson_text_without_demo_text() {
        let mut app = App::new();
        // App::new() reads MECANOPRO_DEMO_TEXT; pin the default explicitly so
        // an exported variable in the developer's shell cannot leak in.
        app.demo_text = None;
        let lesson = app.selected_lesson().expect("a lesson must be selected");
        let text = lesson.text.clone();

        app.start_practice(lesson);

        let engine = app.current_engine.as_ref().expect("practice started");
        assert_eq!(engine.lesson.text, text);
    }

    #[test]
    fn reduced_motion_off_by_default() {
        // No MECANOPRO_REDUCED_MOTION in the ambient environment (the env
        // test below restores it), so a freshly constructed App must keep
        // the full animation experience.
        let app = App::new();
        assert!(
            !app.reduced_motion,
            "without the env pin, reduced motion must stay off"
        );
    }

    #[test]
    fn test_open_planet_lessons_matches_selected_tier() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier2FullAlphabet.index();

        app.open_planet_lessons();

        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        let selected = app.selected_lesson().expect("a lesson must be selected");
        assert_eq!(selected.tier, Tier::Tier2FullAlphabet);
    }

    /// RAII guard pinning `MECANOPRO_REDUCED_MOTION=1` for a single App
    /// construction and restoring the previous value on drop — even when an
    /// assertion inside the test panics. This is the ONLY env mutation in
    /// the whole suite; the caller holds REDUCED_MOTION_ENV_RW's write side
    /// for the whole mutation window, and the window itself is kept to one
    /// construction by scoping the guard tighter than the assertions.
    struct ReducedMotionEnvRestore(Option<String>);

    impl ReducedMotionEnvRestore {
        fn pin_enabled() -> Self {
            let previous = std::env::var(REDUCED_MOTION_ENV).ok();
            // SAFETY: single-writer discipline — the only test that mutates
            // the environment, and only while this guard is alive.
            unsafe { std::env::set_var(REDUCED_MOTION_ENV, "1") };
            Self(previous)
        }
    }

    impl Drop for ReducedMotionEnvRestore {
        fn drop(&mut self) {
            match self.0.take() {
                // SAFETY: same single-writer discipline as pin_enabled.
                Some(previous) => unsafe { std::env::set_var(REDUCED_MOTION_ENV, previous) },
                None => unsafe { std::env::remove_var(REDUCED_MOTION_ENV) },
            }
        }
    }

    #[test]
    fn reduced_motion_env_pin_enables_instant_transitions() {
        // Write side of the env lock: no sibling App::new() may construct
        // (and read the variable) inside the mutation window below.
        let _env_write = REDUCED_MOTION_ENV_RW
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let dir = tempfile::tempdir().unwrap();
        let mut app = {
            let _env = ReducedMotionEnvRestore::pin_enabled();
            // Construct inside the window: the pin must be read ONCE here.
            App::with_repository(ProgressRepository::with_path(
                dir.path().join("progress.json"),
            ))
            // `_env` drops here — the env is restored before any assertion.
        };
        drop(_env_write);

        assert!(app.reduced_motion, "the env pin must enable reduced motion");
        assert_eq!(app.current_view, CurrentView::MainMenu);

        // Confirm: normally starts a Descend; reduced motion must land
        // docked instantly, still on the galaxy map.
        app.confirm_planet();
        assert!(app.ship.is_idle(), "descend must finish immediately");
        assert!(app.is_docked(), "an instant descend must land docked");
        assert_eq!(app.current_view, CurrentView::MainMenu);

        // Travel: normally a multi-frame flight toward the neighbour;
        // reduced motion must park the ship idle at the target at once.
        app.move_planet_right();
        assert!(app.ship.is_idle(), "travel must finish immediately");
        assert!((app.ship.position() - 1.0).abs() < 1e-5);
        assert!(!app.is_docked(), "a travel must lift the dock");
    }

    #[test]
    fn test_enter_selects_first_unpassed_else_first() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();

        let tier1_lessons: Vec<_> = app
            .available_lessons()
            .into_iter()
            .filter(|l| l.tier == Tier::Tier1Foundation)
            .collect();
        assert!(
            tier1_lessons.len() >= 3,
            "fixture needs at least 3 Tier1 lessons"
        );

        let passed_score = BestScore {
            cpm: 100.0,
            accuracy: 99.0,
            completed_at: 0,
            passed: true,
        };
        app.user_progress
            .completed_lessons
            .insert(tier1_lessons[0].id.clone(), passed_score.clone());
        app.user_progress
            .completed_lessons
            .insert(tier1_lessons[1].id.clone(), passed_score);

        app.open_planet_lessons();

        let selected = app.selected_lesson().expect("a lesson must be selected");
        assert_eq!(selected.id, tier1_lessons[2].id);

        for lesson in &tier1_lessons {
            app.user_progress.completed_lessons.insert(
                lesson.id.clone(),
                BestScore {
                    cpm: 100.0,
                    accuracy: 99.0,
                    completed_at: 0,
                    passed: true,
                },
            );
        }

        app.open_planet_lessons();

        let selected = app.selected_lesson().expect("a lesson must be selected");
        assert_eq!(selected.id, tier1_lessons[0].id);
    }

    #[test]
    fn test_all_conquered_planet_seven_still_enterable() {
        let mut app = App::new();
        let mut progress = UserProgress {
            unlocked_tier: Tier::Tier7GrandMaster,
            ..Default::default()
        };
        for lesson in Curriculum::all_lessons() {
            progress.completed_lessons.insert(
                lesson.id.clone(),
                BestScore {
                    cpm: 999.0,
                    accuracy: 100.0,
                    completed_at: 0,
                    passed: true,
                },
            );
        }
        app.user_progress = progress;

        let all_progress = Curriculum::all_tier_progress(&app.user_progress);
        for tp in &all_progress {
            assert_eq!(
                tp.status,
                PlanetStatus::Conquered,
                "tier {:?} must be Conquered once every lesson is passed",
                tp.tier
            );
        }

        app.selected_planet_index = Tier::Tier7GrandMaster.index();
        app.open_planet_lessons();

        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        let selected = app
            .selected_lesson()
            .expect("Tier7 must still be enterable after full conquest");
        assert_eq!(selected.tier, Tier::Tier7GrandMaster);
    }

    #[test]
    fn test_selection_bounds_clamped_to_tier() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        // Open flips the view directly, so selection_bounds clamps to the
        // tier (it returns the full curriculum while the view is still
        // MainMenu).
        app.open_planet_lessons();

        let tier1_lessons: Vec<_> = app
            .available_lessons()
            .into_iter()
            .filter(|l| l.tier == Tier::Tier1Foundation)
            .collect();
        let (min_idx, max_idx) = (
            app.flat_index_of(&tier1_lessons.first().unwrap().id)
                .unwrap(),
            app.flat_index_of(&tier1_lessons.last().unwrap().id)
                .unwrap(),
        );

        app.scroll_to_bottom();
        assert_eq!(app.selected_lesson_index, max_idx);
        for _ in 0..tier1_lessons.len() + 5 {
            app.move_selection_down();
        }
        assert_eq!(
            app.selected_lesson_index, max_idx,
            "must never leave Tier1 downward"
        );

        app.scroll_to_top();
        assert_eq!(app.selected_lesson_index, min_idx);
        for _ in 0..tier1_lessons.len() + 5 {
            app.move_selection_up();
        }
        assert_eq!(
            app.selected_lesson_index, min_idx,
            "must never leave Tier1 upward"
        );

        app.current_view = CurrentView::MainMenu;
        let total_lessons = app.available_lessons().len();
        assert_eq!(app.selection_bounds(), (0, total_lessons - 1));
    }

    #[test]
    fn test_leave_preserves_selected_planet() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier4NumbersAndSymbols.index();
        app.open_planet_lessons();
        assert_eq!(app.current_view, CurrentView::PlanetLessons);

        app.leave_planet_lessons();

        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert_eq!(
            app.selected_planet_index,
            Tier::Tier4NumbersAndSymbols.index()
        );
    }

    #[test]
    fn test_return_from_session_lands_on_finished_tier_row_selected() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        let tier3_lesson = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier3SpanishOrthography)
            .expect("fixture needs a Tier3 lesson");
        let expected_flat_idx = app.flat_index_of(&tier3_lesson.id).unwrap();

        app.start_practice(tier3_lesson.clone());
        app.current_view = CurrentView::Summary;

        app.return_from_session();

        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        assert_eq!(
            app.selected_planet_index,
            Tier::Tier3SpanishOrthography.index()
        );
        assert_eq!(app.selected_lesson_index, expected_flat_idx);
    }

    #[test]
    fn test_return_from_session_adaptive_drill_goes_to_star_map() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.start_adaptive_drill();
        app.current_view = CurrentView::Summary;

        app.return_from_session();

        assert_eq!(app.current_view, CurrentView::MainMenu);
    }

    #[test]
    fn test_return_to_star_map_derives_planet_from_lesson() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        let tier5_lesson = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier5SpeedAndCadence)
            .expect("fixture needs a Tier5 lesson");
        app.selected_lesson_index = app.flat_index_of(&tier5_lesson.id).unwrap();
        app.selected_planet_index = Tier::Tier1Foundation.index();

        app.return_to_star_map();

        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert_eq!(
            app.selected_planet_index,
            Tier::Tier5SpeedAndCadence.index()
        );
    }

    #[test]
    fn test_next_lesson_at_end_of_curriculum_returns_from_session() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        let last_lesson = app
            .available_lessons()
            .last()
            .cloned()
            .expect("fixture needs lessons");
        let last_idx = app.flat_index_of(&last_lesson.id).unwrap();
        app.selected_lesson_index = last_idx;
        app.start_practice(last_lesson.clone());
        app.current_view = CurrentView::Summary;

        app.next_lesson();

        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        assert_eq!(app.selected_planet_index, last_lesson.tier.index());
        assert_eq!(app.selected_lesson_index, last_idx);
    }

    #[test]
    fn test_move_planet_left_right_no_wrap_saturating() {
        let mut app = App::new();

        app.selected_planet_index = 0;
        app.move_planet_left();
        assert_eq!(app.selected_planet_index, 0);

        app.selected_planet_index = 6;
        app.move_planet_right();
        assert_eq!(app.selected_planet_index, 6);

        app.selected_planet_index = 3;
        app.move_planet_left();
        assert_eq!(app.selected_planet_index, 2);
        app.move_planet_right();
        assert_eq!(app.selected_planet_index, 3);
    }

    #[test]
    fn test_planet_home_end() {
        let mut app = App::new();

        app.selected_planet_index = 4;
        app.planet_home();
        assert_eq!(app.selected_planet_index, 0);

        app.selected_planet_index = 2;
        app.planet_end();
        assert_eq!(app.selected_planet_index, 6);
    }

    #[test]
    fn test_selected_tier_matches_index() {
        let mut app = App::new();

        for i in 0..Tier::ALL.len() {
            app.selected_planet_index = i;
            assert_eq!(app.selected_tier(), Tier::ALL[i]);
        }
    }

    #[test]
    fn test_advance_animation_progresses_ship() {
        let mut app = App::new();
        app.selected_planet_index = 0;
        app.ship = crate::tui::animation::ShipAnimation::new(0);

        app.move_planet_right();
        assert!(!app.ship.is_idle());

        app.advance_animation(std::time::Duration::from_secs(1));

        assert!(app.ship.is_idle());
        assert!((app.ship.position() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn poll_interval_mainmenu_is_16ms() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        // The galaxy map always animates (ambient planet frames, docked or
        // parked), so MainMenu polls at the fast cadence even while idle.
        assert!(app.ship.is_idle());
        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert_eq!(app.poll_interval(), Duration::from_millis(16));
    }

    #[test]
    fn observatory_poll_interval_is_16ms_while_it_animates() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.enter_observatory();

        // The observatory always animates (planet spin, moon orbit), so it
        // polls at the fast cadence even with an idle ship.
        assert!(app.ship.is_idle());
        assert_eq!(app.poll_interval(), Duration::from_millis(16));

        // D10 still wins over the view: nothing animates under reduced
        // motion, so the slow cadence applies.
        app.reduced_motion = true;
        assert_eq!(app.poll_interval(), Duration::from_millis(50));
    }

    #[test]
    fn poll_interval_animating_vs_idle_matrix() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship = crate::tui::animation::ShipAnimation::new(0);

        // Animating (any view): fast cadence so the flight renders smoothly.
        app.ship.travel_to(3);
        assert_eq!(app.poll_interval(), Duration::from_millis(16));

        // Idle again, still on MainMenu: stays fast (MainMenu never slows).
        app.ship.complete();
        assert_eq!(app.poll_interval(), Duration::from_millis(16));

        // Idle outside MainMenu: nothing animates, so the slow cadence is
        // enough and the CPU is spared.
        app.current_view = CurrentView::Practice;
        assert_eq!(app.poll_interval(), Duration::from_millis(50));
        app.current_view = CurrentView::PlanetLessons;
        assert_eq!(app.poll_interval(), Duration::from_millis(50));
    }

    #[test]
    fn reduced_motion_poll_interval_is_50ms() {
        // Reduced motion short-circuits the cadence before BOTH fast-path
        // conditions (ship animating, MainMenu): nothing can animate, so the
        // slow poll must win even mid-flight on the map.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.reduced_motion = true;
        app.current_view = CurrentView::MainMenu;
        // Start a flight directly on the ship, bypassing App navigation
        // (which would settle it instantly under reduced motion). Snap
        // first: App::new() may load saved progress that already parks the
        // ship at 3, and travel_to(3) would no-op.
        app.ship.snap_to(0);
        app.ship.travel_to(3);
        assert!(!app.ship.is_idle());

        assert_eq!(app.poll_interval(), Duration::from_millis(50));
    }

    #[test]
    fn test_move_planet_calls_travel_to() {
        let mut app = App::new();
        app.selected_planet_index = 0;
        app.ship = crate::tui::animation::ShipAnimation::new(0);

        app.move_planet_right();

        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Traveling
        );
        app.ship.complete();
        assert!((app.ship.position() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn test_confirm_planet_triggers_descend_when_not_docked() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        app.confirm_planet();

        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Descending
        );
        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert!(!app.is_docked(), "descend alone must not dock");
    }

    #[test]
    fn test_leave_triggers_ascend() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        // Three-step Enter: dock first, the second confirm opens the
        // observatory, and the observatory's Enter opens the lessons.
        app.confirm_planet();
        app.finish_ship_animation();
        assert!(app.is_docked());
        app.confirm_planet();
        assert_eq!(app.current_view, CurrentView::Observatory);
        app.open_planet_lessons();
        assert_eq!(app.current_view, CurrentView::PlanetLessons);

        app.leave_planet_lessons();

        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Ascending
        );
        assert!(!app.is_docked());
    }

    /// Docks the ship at the currently selected planet through the real
    /// two-step flow (confirm → settle), leaving the view on MainMenu.
    fn docked_app() -> App {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);
        app.confirm_planet();
        app.finish_ship_animation();
        assert!(app.is_docked());
        app
    }

    /// Docked app (see [`docked_app`]) with motion on, opened into the
    /// observatory by the docked confirm.
    fn observatory_app() -> App {
        let mut app = docked_app();
        app.reduced_motion = false;
        app.confirm_planet();
        assert_eq!(app.current_view, CurrentView::Observatory);
        app
    }

    #[test]
    fn orbit_progress_is_none_outside_the_observatory() {
        let mut app = App::new();
        app.reduced_motion = false;
        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert_eq!(app.orbit_progress(), None);
    }

    #[test]
    fn orbit_starts_at_zero_and_advances_with_time() {
        let mut app = observatory_app();
        assert_eq!(app.orbit_progress(), Some(0.0));

        app.advance_animation(Duration::from_millis(1500));

        let progress = app.orbit_progress().expect("orbit must still run");
        assert!((progress - 0.5).abs() < 0.01, "progress was {progress}");
        assert_eq!(app.current_view, CurrentView::Observatory);
    }

    #[test]
    fn orbit_end_opens_the_lesson_list_like_enter() {
        let mut app = observatory_app();
        app.advance_animation(Duration::from_millis(3000));
        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        assert!(!app.is_docked(), "the orbit end must lift the dock");

        let mut by_enter = observatory_app();
        by_enter.open_planet_lessons();
        assert_eq!(app.current_view, by_enter.current_view);
        assert_eq!(app.is_docked(), by_enter.is_docked());
        assert_eq!(app.selected_planet_index, by_enter.selected_planet_index);
    }

    #[test]
    fn orbit_does_not_run_under_reduced_motion() {
        let mut app = observatory_app();
        app.reduced_motion = true;
        assert_eq!(app.orbit_progress(), None);

        app.advance_animation(Duration::from_secs(10));

        assert_eq!(app.current_view, CurrentView::Observatory);
        assert!(app.is_docked(), "the frozen observatory keeps the dock");
    }

    #[test]
    fn reopening_the_observatory_restarts_the_orbit() {
        let mut app = observatory_app();
        app.advance_animation(Duration::from_millis(2000));
        app.leave_planet_lessons();
        app.finish_ship_animation();

        app.confirm_planet();
        app.finish_ship_animation();
        assert!(app.is_docked());
        app.confirm_planet();

        assert_eq!(app.current_view, CurrentView::Observatory);
        assert_eq!(app.orbit_progress(), Some(0.0));
    }

    #[test]
    fn leaving_mid_orbit_never_opens_the_lessons_later() {
        let mut app = observatory_app();
        app.advance_animation(Duration::from_millis(1000));
        app.leave_planet_lessons();

        app.advance_animation(Duration::from_secs(5));

        assert_eq!(app.current_view, CurrentView::MainMenu);
    }

    #[test]
    fn docked_starts_false() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        // D1: "idle at the selected planet" is true at startup, so docked
        // is memory of a landed descend, never a derivable state.
        assert!(app.ship.is_idle());
        assert!(!app.is_docked());
    }

    #[test]
    fn docked_set_when_descending_settles_via_advance() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier2FullAlphabet.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        app.confirm_planet();
        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Descending
        );
        assert!(!app.is_docked());

        app.advance_animation(crate::tui::animation::DESCEND + Duration::from_millis(1));

        assert!(app.ship.is_idle());
        assert!(app.is_docked(), "a landed descend must set docked");
    }

    #[test]
    fn docked_set_via_finish_ship_animation_without_time() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        app.confirm_planet();
        app.finish_ship_animation();

        assert!(app.is_docked());
        assert!(app.ship.is_idle());
        assert_eq!(
            app.ship.total_elapsed(),
            Duration::ZERO,
            "finish must dock without consuming clock time"
        );
    }

    #[test]
    fn docked_lifts_on_travel() {
        let mut app = docked_app();
        app.selected_planet_index = 2;
        app.ship.snap_to(2);

        app.move_planet_right();

        assert!(!app.is_docked(), "an actual travel must lift the dock");
        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Traveling
        );
    }

    #[test]
    fn docked_lifts_on_all_snap_to_paths() {
        // D4: every snap_to path lifts the dock. return_to_star_map and
        // return_from_session are App-level; the third snap_to path
        // (click-select) lives in the mouse handler and is proven at the
        // event layer by test_planet_click_docked_opens_other_click_selects_
        // and_descends (asserting a same-card re-descend requires the lift).
        let tier5_lesson = {
            let probe = App::new();
            probe
                .available_lessons()
                .into_iter()
                .find(|l| l.tier == Tier::Tier5SpeedAndCadence)
                .expect("fixture needs a Tier5 lesson")
        };

        let mut app = docked_app();
        app.selected_lesson_index = app.flat_index_of(&tier5_lesson.id).unwrap();
        app.current_view = CurrentView::PlanetLessons;

        app.return_to_star_map();

        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert!(!app.is_docked(), "return_to_star_map must lift the dock");

        let mut app = docked_app();
        let tier3_lesson = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier3SpanishOrthography)
            .expect("fixture needs a Tier3 lesson")
            .clone();
        app.start_practice(tier3_lesson);
        app.current_view = CurrentView::Summary;

        app.return_from_session();

        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        assert!(!app.is_docked(), "return_from_session must lift the dock");
        assert!(app.ship.is_idle(), "snap_to lands idle");
    }

    #[test]
    fn docked_lifts_on_open_and_leave_planet_lessons() {
        // The docked confirm opens the observatory WITH the dock held
        // (the observatory is the docked view); open_planet_lessons:
        // the direct flip ends the dock state.
        let mut app = docked_app();
        app.confirm_planet();
        assert_eq!(app.current_view, CurrentView::Observatory);
        assert!(
            app.is_docked(),
            "the observatory is the docked view — the dock holds"
        );
        app.open_planet_lessons();
        assert_eq!(app.current_view, CurrentView::PlanetLessons);
        assert!(!app.is_docked(), "opening the lessons must lift the dock");

        // leave_planet_lessons pins its own lift even though open already
        // lifted in the real flow: leaving starts an ascend, and the
        // invariant `docked => is_idle` forbids docked during it.
        let mut app = docked_app();
        app.leave_planet_lessons();
        assert_eq!(
            app.ship.phase(),
            crate::tui::animation::ShipPhase::Ascending
        );
        assert!(!app.is_docked(), "leave must lift the dock by itself");
    }

    #[test]
    fn saturated_nav_does_not_lift_dock() {
        let mut app = docked_app();
        app.selected_planet_index = Tier::ALL.len() - 1;
        app.ship.snap_to(Tier::ALL.len() - 1);

        app.move_planet_right();

        assert_eq!(app.selected_planet_index, Tier::ALL.len() - 1);
        assert!(
            app.is_docked(),
            "saturated nav moves nothing, so the dock must hold"
        );
        assert!(app.ship.is_idle());
    }

    #[test]
    fn docked_invariant_docked_implies_idle() {
        fn assert_invariant(app: &App) {
            assert!(
                !(app.is_docked() && !app.ship.is_idle()),
                "invariant violated: docked while not idle"
            );
        }

        let mut app = docked_app();
        assert_invariant(&app);

        app.move_planet_right(); // lift + travel
        assert_invariant(&app);
        app.finish_ship_animation();
        assert_invariant(&app);

        app.confirm_planet(); // descend again
        assert_invariant(&app);
        app.advance_animation(crate::tui::animation::DESCEND + Duration::from_millis(1));
        assert_invariant(&app);

        app.confirm_planet(); // docked confirm opens the observatory
        assert_invariant(&app);
        app.leave_planet_lessons(); // observatory Esc ascends
        assert_invariant(&app);
    }

    #[test]
    fn docked_does_not_auto_flip_view() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);

        app.confirm_planet();
        app.advance_animation(crate::tui::animation::DESCEND + Duration::from_millis(1));

        assert!(app.is_docked());
        assert_eq!(
            app.current_view,
            CurrentView::MainMenu,
            "the dock itself must never flip the view (D2: auto-flip is gone)"
        );

        // Further ticks while docked keep the map on screen.
        app.advance_animation(Duration::from_millis(100));
        assert_eq!(app.current_view, CurrentView::MainMenu);
        assert!(app.is_docked());
    }

    /// RED for task 4.2 / GREEN via tasks 4.3+4.4: an adaptive-drill pass
    /// must not write a `completed_lessons["adaptive-drill"]` entry, but
    /// must still append a `SessionKind::Drill` history record (spec's
    /// "Adaptive drill pass writes no completed_lessons entry" scenario).
    /// Uses `App::with_repository` so this persistence assertion never
    /// touches the developer's real XDG `progress.json`.
    #[test]
    fn test_finish_current_session_adaptive_drill_writes_drill_record_not_completed_lessons() {
        let dir = tempfile::tempdir().unwrap();
        let repo = ProgressRepository::with_path(dir.path().join("progress.json"));
        let mut app = App::with_repository(repo);
        app.user_progress = UserProgress::default();

        app.start_adaptive_drill();
        let text = app.current_engine.as_ref().unwrap().lesson.text.clone();
        for ch in text.chars() {
            app.handle_key_input(ch);
        }

        assert!(
            !app.user_progress
                .completed_lessons
                .contains_key(Curriculum::ADAPTIVE_DRILL_ID)
        );
        assert_eq!(app.user_progress.sessions.len(), 1);
        assert!(matches!(
            app.user_progress.sessions[0].kind,
            SessionKind::Drill
        ));
    }

    /// Regression guard (task 4.2): an ordinary lesson completion is
    /// unaffected by the drill-kind branch and still writes its
    /// `completed_lessons` entry, exactly as today.
    #[test]
    fn test_finish_current_session_regular_lesson_still_writes_completed_lessons() {
        let dir = tempfile::tempdir().unwrap();
        let repo = ProgressRepository::with_path(dir.path().join("progress.json"));
        let mut app = App::with_repository(repo);
        app.user_progress = UserProgress::default();

        let lesson = Curriculum::find_lesson("t1-l1").expect("fixture needs t1-l1");
        app.start_practice(lesson.clone());
        for ch in lesson.text.chars() {
            app.handle_key_input(ch);
        }

        assert!(app.user_progress.completed_lessons.contains_key(&lesson.id));
        assert_eq!(app.user_progress.sessions.len(), 1);
        assert!(matches!(
            app.user_progress.sessions[0].kind,
            SessionKind::Lesson { .. }
        ));
    }

    /// `App::new()` under test must keep its progress in a private temporary
    /// directory: finishing (and saving) a lesson through the same flow as
    /// the regression guard above must never create the default XDG
    /// `progress.json`. Every run uses a fresh empty `XDG_DATA_HOME`, so the
    /// file exists only if the app wrote to the default location.
    #[test]
    fn app_new_under_test_never_touches_the_real_data_dir() {
        // Compared before and after, so the test also holds on a machine
        // where the app is in use and the default file already exists.
        let real = dirs::data_dir()
            .unwrap()
            .join("mecanopro")
            .join("progress.json");
        let before = std::fs::read(&real).ok();

        let mut app = App::new();
        app.user_progress = UserProgress::default();

        let lesson = Curriculum::find_lesson("t1-l1").expect("fixture needs t1-l1");
        app.start_practice(lesson.clone());
        for ch in lesson.text.chars() {
            app.handle_key_input(ch);
        }
        assert_eq!(app.current_view, CurrentView::Summary);
        assert_eq!(app.user_progress.sessions.len(), 1);

        assert!(
            std::fs::read(&real).ok() == before,
            "App::new() under test changed the default progress file {real:?}"
        );
    }

    /// Finishing a typing session derives word observations from the real
    /// engine's keystrokes and persists them: a word typed wrongly first
    /// shows `errors > 0` in `word_stats`, surviving a reload from disk.
    #[test]
    fn demo_text_sessions_show_the_summary_but_save_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("progress.json");
        let mut app = App::with_repository(ProgressRepository::with_path(path.clone()));
        app.demo_text = Some("casa luna".to_string());
        let before = app.user_progress.clone();

        let lesson = Curriculum::find_lesson("t1-l1").expect("fixture needs t1-l1");
        app.start_practice(lesson);
        for ch in "casa luna".chars() {
            app.handle_key_input(ch);
        }

        assert_eq!(app.current_view, CurrentView::Summary);
        assert!(app.last_session_metrics.is_some(), "the summary still shows");
        assert_eq!(app.user_progress.sessions.len(), before.sessions.len());
        assert_eq!(app.user_progress.completed_lessons, before.completed_lessons);
        assert_eq!(app.user_progress.word_stats, before.word_stats);
        assert!(!path.exists(), "nothing is written to the progress file");
    }

    #[test]
    fn test_finish_current_session_records_word_stats_with_errors() {
        let dir = tempfile::tempdir().unwrap();
        let repo = ProgressRepository::with_path(dir.path().join("progress.json"));
        let mut app = App::with_repository(repo);
        app.user_progress = UserProgress::default();

        let mut lesson = Curriculum::find_lesson("t1-l1").expect("fixture needs t1-l1");
        lesson.text = "casa luna".to_string();
        app.start_practice(lesson);
        for ch in "caxsa luna".chars() {
            app.handle_key_input(ch);
        }

        assert_eq!(app.current_view, CurrentView::Summary);
        let casa = &app.user_progress.word_stats["casa"];
        assert_eq!((casa.attempts, casa.errors), (1, 1));
        let luna = &app.user_progress.word_stats["luna"];
        assert_eq!((luna.attempts, luna.errors), (1, 0));

        let reloaded = app.repository.load();
        assert_eq!(reloaded.word_stats, app.user_progress.word_stats);
    }

    /// An adaptive drill finishes through the same path, so it feeds
    /// `word_stats` too: a known wrong stroke at the start of the drill must
    /// be attributed to the first drill word, and survive a reload from the
    /// repository file (never the real XDG one).
    #[test]
    fn test_finish_adaptive_drill_session_records_word_stats() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("progress.json");
        let mut app = App::with_repository(ProgressRepository::with_path(path.clone()));
        app.user_progress = UserProgress::default();

        app.start_adaptive_drill();
        let text = app.current_engine.as_ref().unwrap().lesson.text.clone();
        let first_word = text.split(' ').next().unwrap().to_string();
        // '#' is never part of a drill word, so this stroke is always wrong.
        app.handle_key_input('#');
        for ch in text.chars() {
            app.handle_key_input(ch);
        }

        assert_eq!(app.current_view, CurrentView::Summary);
        let reloaded = ProgressRepository::with_path(path).load();
        let key = crate::core::words::normalize_word_key(&first_word).unwrap();
        assert_eq!(
            reloaded.word_stats[&key].errors, 1,
            "the wrong stroke must be attributed to the first drill word {key:?}"
        );
        let total_errors: usize = reloaded.word_stats.values().map(|s| s.errors).sum();
        assert_eq!(total_errors, 1, "no other word may carry an error");
        assert_eq!(reloaded.word_stats, app.user_progress.word_stats);
    }

    /// The adaptive drill is built from the words the user fails most: after
    /// a failed word is persisted, the next drill starts from real words and
    /// contains that word.
    #[test]
    fn test_start_adaptive_drill_uses_failing_words_from_progress() {
        let dir = tempfile::tempdir().unwrap();
        let repo = ProgressRepository::with_path(dir.path().join("progress.json"));
        let mut app = App::with_repository(repo);
        app.user_progress = UserProgress::default();
        app.user_progress.word_stats.insert(
            "zumbido".to_string(),
            crate::core::model::WordStat {
                attempts: 2,
                errors: 4,
                total_latency_ms: 1_000,
            },
        );

        app.start_adaptive_drill();

        let engine = app.current_engine.as_ref().unwrap();
        assert_eq!(engine.lesson.id, Curriculum::ADAPTIVE_DRILL_ID);
        assert_eq!(
            engine
                .lesson
                .text
                .split(' ')
                .filter(|w| *w == "zumbido")
                .count(),
            3,
            "the failing word must be repeated in the drill"
        );
    }

    #[test]
    fn test_return_snaps_ship() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        let tier5_lesson = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier5SpeedAndCadence)
            .expect("fixture needs a Tier5 lesson");
        app.selected_lesson_index = app.flat_index_of(&tier5_lesson.id).unwrap();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship.travel_to(6);

        app.return_to_star_map();

        assert!(app.ship.is_idle());
        assert!((app.ship.position() - Tier::Tier5SpeedAndCadence.index() as f32).abs() < 1e-5);
    }

    #[test]
    fn test_weak_keys_ranked_orders_by_error_rate_and_excludes_strong_keys() {
        use crate::core::model::KeyStat;
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        let stats = &mut app.user_progress.key_stats;
        // 11.2% error → weak.
        stats.insert('ñ', KeyStat { attempts: 214, errors: 24, total_latency_ms: 88_168 });
        // 5% error → weak.
        stats.insert('a', KeyStat { attempts: 100, errors: 5, total_latency_ms: 20_000 });
        // 1% error but 500 ms latency → weak by latency, ranked last.
        stats.insert('z', KeyStat { attempts: 100, errors: 1, total_latency_ms: 50_000 });
        // Exactly 4% error and 400 ms latency → not weak (strict thresholds).
        stats.insert('b', KeyStat { attempts: 100, errors: 4, total_latency_ms: 40_000 });
        // 1.4% error, 150 ms → not weak.
        stats.insert('e', KeyStat { attempts: 1000, errors: 14, total_latency_ms: 150_000 });

        assert_eq!(app.weak_keys_ranked(), vec!['ñ', 'a', 'z']);
    }

    #[test]
    fn test_weak_keys_ranked_ties_break_by_char_ascending() {
        use crate::core::model::KeyStat;
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        for c in ['r', 'c', 'm'] {
            app.user_progress
                .key_stats
                .insert(c, KeyStat { attempts: 100, errors: 10, total_latency_ms: 10_000 });
        }
        assert_eq!(app.weak_keys_ranked(), vec!['c', 'm', 'r']);
    }

    #[test]
    fn test_stats_tab_cycles_and_selects() {
        let mut app = App::new();
        assert_eq!(app.stats_tab, StatsTab::Keyboard);
        app.next_stats_tab();
        assert_eq!(app.stats_tab, StatsTab::Evolution);
        app.next_stats_tab();
        assert_eq!(app.stats_tab, StatsTab::Table);
        app.next_stats_tab();
        assert_eq!(app.stats_tab, StatsTab::Keyboard);
        app.prev_stats_tab();
        assert_eq!(app.stats_tab, StatsTab::Table);
        app.select_stats_tab(StatsTab::Evolution);
        assert_eq!(app.stats_tab, StatsTab::Evolution);
    }
}
