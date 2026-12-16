use crate::core::Curriculum;
use crate::core::model::{KeyStat, Lesson, PlanetStatus, SessionKind, SessionRecord, Tier};
use crate::tui::ambient;
use crate::tui::animation::{Facing, ShipPhase};
use crate::tui::app::{App, CurrentView, StatsTab};
use crate::tui::ascii::AsciiArt;
use crate::tui::components::{
    KeyboardVisualizer, StatsBar, SummaryModal, TypingArea, planet_sphere::paint_half_block,
    render_map_card, render_observatory,
};
use crate::tui::planet_layout::{
    MapMode, MenuRow, PLANET_COUNT, ROUTE_SAMPLES, band_viewport_start, display_index_of,
    info_column, map_mode, planet_layout, route_point, ship_gutter, ship_x, ship_y, sprite_lane,
};
use crate::tui::planets::halfblock::HalfBlockCell;
use crate::tui::ship_sprite::{SHIP_HEIGHT, SHIP_WIDTH, plume_cells, ship_cells};
use crate::tui::theme::Theme;
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Position, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Paragraph, Sparkline, Tabs, Wrap},
};
use std::collections::HashMap;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

/// Maps a [`PlanetStatus`] to its galaxy-map glyph, colour, and Spanish
/// status badge. Colour is never the sole indicator: the glyph and badge
/// text are always present alongside it.
fn planet_style(status: PlanetStatus) -> (&'static str, Color, &'static str) {
    match status {
        PlanetStatus::Conquered => ("◉", Theme::SUCCESS, "CONQUISTADO"),
        PlanetStatus::Current => ("◎", Theme::PRIMARY, "DESTINO ACTUAL"),
        PlanetStatus::InProgress => ("◍", Theme::ACCENT, "EN CURSO"),
        PlanetStatus::Unexplored => ("○", Theme::MUTED, "SIN EXPLORAR"),
    }
}

pub fn render(f: &mut Frame, app: &App) {
    match app.current_view {
        CurrentView::MainMenu => render_main_menu(f, app),
        CurrentView::Practice => render_practice(f, app),
        CurrentView::Summary => {
            render_practice(f, app);
            if let (Some(engine), Some(metrics)) = (&app.current_engine, &app.last_session_metrics)
            {
                SummaryModal::render(
                    f,
                    f.area(),
                    &engine.lesson,
                    metrics,
                    app.last_session_passed,
                );
            }
        }
        CurrentView::Stats => render_stats(f, app),
        CurrentView::History => render_history(f, app),
        CurrentView::PlanetLessons => render_planet_lessons(f, app),
        CurrentView::Observatory => render_observatory_view(f, app),
    }
}

/// Full-screen docked-planet view ([`CurrentView::Observatory`]): the
/// large ray-cast sphere with rings, moon, and telemetry HUD for the
/// currently selected planet. Opened by confirming a docked ship
/// (three-step Enter: descend → confirm → observatory); its Enter opens
/// the lessons, its Esc ascends back to the map.
fn render_observatory_view(f: &mut Frame, app: &App) {
    let tier_idx = app.selected_planet_index;
    let tier_progress = Curriculum::all_tier_progress(&app.user_progress);
    if let Some(tp) = tier_progress.get(tier_idx) {
        render_observatory(
            f,
            f.area(),
            tier_idx,
            tp.tier.planet_name(),
            tp.status,
            app.ship.total_elapsed(),
            app.reduced_motion,
            app.orbit_progress(),
        );
    }
}

/// Retro ASCII header banner shared by [`render_main_menu`] and
/// [`render_planet_lessons`].
fn render_header(f: &mut Frame, area: Rect) {
    let header_lines = vec![
        gradient_line(AsciiArt::LOGO_LINES[0], Theme::PRIMARY, Theme::SECONDARY),
        gradient_line(AsciiArt::LOGO_LINES[1], Theme::PRIMARY, Theme::SECONDARY),
        gradient_line(AsciiArt::LOGO_LINES[2], Theme::PRIMARY, Theme::SECONDARY),
        Line::from(Span::styled(
            AsciiArt::SUBTITLE,
            Style::default().fg(Theme::NEBULA_PURPLE),
        )),
        Line::from(vec![
            Span::styled(
                "★ REGLA DE ORO ",
                Style::default()
                    .fg(Theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("│ Precisión ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                "≥ 96%",
                Style::default()
                    .fg(Theme::SUCCESS)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                " para desbloquear sectores estelares",
                Style::default().fg(Theme::TEXT),
            ),
        ]),
    ];
    let header = Paragraph::new(header_lines)
        .block(Theme::retro_block(
            "COMANDO CENTRAL :: MECANOPRO",
            Theme::PRIMARY,
        ))
        .alignment(Alignment::Center);
    f.render_widget(header, area);
}

/// Bold line whose glyphs fade column by column from `from` to `to`
/// (synthwave neon sweep for the logo). Non-RGB colors fall back to `from`.
fn gradient_line(text: &'static str, from: Color, to: Color) -> Line<'static> {
    let (Color::Rgb(r0, g0, b0), Color::Rgb(r1, g1, b1)) = (from, to) else {
        return Line::from(Span::styled(
            text,
            Style::default().fg(from).add_modifier(Modifier::BOLD),
        ));
    };
    let last = text.chars().count().saturating_sub(1).max(1) as f32;
    let mix = |a: u8, b: u8, t: f32| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
    let spans: Vec<Span<'static>> = text
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            let t = i as f32 / last;
            Span::styled(
                ch.to_string(),
                Style::default()
                    .fg(Color::Rgb(mix(r0, r1, t), mix(g0, g1, t), mix(b0, b1, t)))
                    .add_modifier(Modifier::BOLD),
            )
        })
        .collect();
    Line::from(spans)
}

/// Rect of the galaxy map body (left panel of the [`CurrentView::MainMenu`]
/// body row) for a full-window `frame`. Reproduces the exact `Layout` math
/// [`render_main_menu`] uses to place the planet cards, so mouse
/// hit-testing (`EventHandler::handle_mouse`) can never drift from render.
pub fn map_body_area(frame: Rect) -> Rect {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7),
            Constraint::Min(12),
            Constraint::Length(3),
        ])
        .split(frame);
    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(chunks[1]);
    body_chunks[0]
}

/// Rect of the planet lesson list block for a full-window `frame`.
/// [`render_planet_lessons`] uses the identical outer chunking as
/// [`render_main_menu`], so this currently reuses [`map_body_area`]; kept as
/// its own named function so hit-testing reads intent, not coincidence.
pub fn lesson_list_area(frame: Rect) -> Rect {
    map_body_area(frame)
}

/// Truncates `s` to fit `max_width` display columns, appending an ellipsis.
fn ellipsize(s: &str, max_width: u16) -> String {
    if max_width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(s) as u16 <= max_width {
        return s.to_string();
    }
    let mut out = String::new();
    let mut w = 0usize;
    for ch in s.chars() {
        let cw = ch.width().unwrap_or(0);
        if w + cw > max_width.saturating_sub(1) as usize {
            break;
        }
        out.push(ch);
        w += cw;
    }
    format!("{out}…")
}

/// Pure content of one Full-mode planet card's info block: `[name, status
/// line, progress·meta line]` stacked below the sprite lane (D8). Degrades
/// monotonically with `width`: (1) the trailing CPM meta detail truncates
/// first (the progress digits lead the line, so they never drop), (2) the
/// planet name is ellipsized. The status glyph and the badge are never
/// dropped.
fn info_column_content(
    name: &str,
    glyph: &str,
    badge: &str,
    progress: &str,
    meta: Option<&str>,
    width: u16,
) -> [String; 3] {
    [
        ellipsize(name, width),
        format!("{glyph} {badge}"),
        match meta {
            Some(m) => ellipsize(m, width),
            None => progress.to_string(),
        },
    ]
}

/// Pre-formatted text pieces of one Full-mode planet row's info column.
struct InfoRow<'a> {
    /// Display name; the selection marker `▶` is already prefixed.
    name: &'a str,
    glyph: &'a str,
    color: Color,
    badge: &'a str,
    progress: &'a str,
    meta: &'a str,
}

/// Renders the info column of a Full-mode planet row, delegating the content
/// degrade to [`info_column_content`]. Selection bolds the whole column.
fn render_info_column(
    f: &mut Frame,
    area: Rect,
    row: &InfoRow,
    is_selected: bool,
    text_style: Style,
) {
    let base_color = text_style.fg.unwrap_or(Theme::TEXT);
    let content = info_column_content(
        row.name,
        row.glyph,
        row.badge,
        row.progress,
        Some(row.meta),
        area.width,
    );
    let lines: Vec<Line> = content
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let line_color = if i == 1 {
                row.color
            } else if i == 2 {
                Theme::ACCENT
            } else {
                base_color
            };
            let style = Style::default().fg(line_color);
            let style = if is_selected {
                style.add_modifier(Modifier::BOLD)
            } else {
                style
            };
            Line::from(Span::styled(text.clone(), style))
        })
        .collect();
    f.render_widget(Paragraph::new(lines), area);
}

fn render_main_menu(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7), // Retro ASCII Header
            Constraint::Min(12),   // Body (Sectors & Telemetry)
            Constraint::Length(3), // Retro Footer
        ])
        .split(f.area());

    render_header(f, chunks[0]);

    // 2. Body: Left = Sectors List, Right = Pilot Telemetry & Stats
    let map_area = map_body_area(f.area());
    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(chunks[1]);

    let lessons = app.available_lessons();

    // Galaxy tier map: Tier1→7 "planet" cards left to right in a zigzag
    // (even tiers on the top row, odd tiers on a lower row), driven by
    // aggregated lesson counters. In Full mode `render_ship_sprite` flies
    // the ship on a curve between neighbor planets; the camera window pans
    // so the selected planet stays visible.
    let tier_progress = Curriculum::all_tier_progress(&app.user_progress);
    let planet_rects = planet_layout(map_area, app.selected_planet_index);
    // Ray-cast spheres: each lane's disc rotates with the ship's monotonic
    // mission clock at the tier's own config period (D10: reduced motion
    // pins the phase at t=0 inside the widget).
    let is_full_mode = map_mode(map_area) == MapMode::Full;

    for (i, (tp, rect)) in tier_progress.iter().zip(planet_rects.iter()).enumerate() {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }

        let (glyph, color, badge) = planet_style(tp.status);
        let is_selected = i == app.selected_planet_index;
        let text_style = if tp.status == PlanetStatus::Unexplored {
            Style::default().fg(Theme::MUTED)
        } else {
            Style::default().fg(Theme::TEXT)
        };

        if is_full_mode {
            // Borderless card (D8 stacked anatomy): sphere lane on top,
            // info lines below. Deliberately no `Block`/`Borders` — the
            // card rect must stay free of ╭╮╰╯ chrome.
            let lane = sprite_lane(*rect);
            let info = info_column(*rect);
            render_map_card(
                f.buffer_mut(),
                lane,
                i,
                tp.status,
                app.ship.total_elapsed(),
                app.reduced_motion,
            );

            let display_name = if is_selected {
                format!("▶ {}", tp.tier.planet_name())
            } else {
                tp.tier.planet_name().to_string()
            };
            let progress = format!("{}/{}", tp.passed, tp.total);
            let meta = format!("{progress} sectores · meta {:.0} CPM", tp.tier.min_cpm());
            let row = InfoRow {
                name: &display_name,
                glyph,
                color,
                badge,
                progress: &progress,
                meta: &meta,
            };
            render_info_column(f, info, &row, is_selected, text_style);
        } else {
            let prefix = if is_selected { "▶ " } else { "  " };
            let line = Line::from(vec![
                Span::styled(
                    prefix,
                    Style::default().fg(color).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!("{} ", glyph), Style::default().fg(color)),
                Span::styled(format!("{:<10}  ", tp.tier.planet_name()), text_style),
                Span::styled(
                    format!("{}/{}  ", tp.passed, tp.total),
                    Style::default().fg(Theme::ACCENT),
                ),
                Span::styled(badge, Style::default().fg(color)),
            ]);
            f.render_widget(Paragraph::new(line), *rect);
        }
    }

    if is_full_mode {
        render_route(f, map_area, &planet_rects);
        render_ambient(f, map_area, &planet_rects, app);
        render_ship_sprite(f, map_area, &planet_rects, app);
    }

    // Sidebar: Pilot Log & Telemetry
    let total_mins = app.user_progress.total_practice_seconds / 60;
    let completed_count = app
        .user_progress
        .completed_lessons
        .values()
        .filter(|v| v.passed)
        .count();

    let rank_title = match app.user_progress.unlocked_tier {
        Tier::Tier1Foundation => "Cadete de Órbita (Tier 1)",
        Tier::Tier2FullAlphabet => "Navegante Alfa (Tier 2)",
        Tier::Tier3SpanishOrthography => "Piloto de Ortografía Estelar (Tier 3)",
        Tier::Tier4NumbersAndSymbols => "Especialista en Código (Tier 4)",
        Tier::Tier5SpeedAndCadence => "Capitán de Impulso Lumínico (Tier 5)",
        Tier::Tier6AdvancedFluency => "Comandante de Prosa Cuántica (Tier 6)",
        Tier::Tier7GrandMaster => "Gran Maestro del Hiperespacio (Tier 7 - 150 WPM)",
    };

    let sidebar_lines = vec![
        Line::from(vec![
            Span::styled("Rango Espacial: ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                rank_title,
                Style::default()
                    .fg(Theme::ACCENT)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(""),
        Line::from(vec![
            Span::styled("Sectores Conquistados: ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                format!("{}/{}", completed_count, lessons.len()),
                Style::default()
                    .fg(Theme::SUCCESS)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Horas de Vuelo: ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                format!("{} minutos", total_mins),
                Style::default().fg(Theme::TEXT),
            ),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "✦ SENSORES DE IMPACTO (TECLAS CRÍTICAS) ✦",
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        )),
    ];

    let mut sidebar_all_lines = sidebar_lines;
    let mut weak_keys: Vec<_> = app.user_progress.key_stats.iter().collect();
    weak_keys.sort_by(|a, b| {
        b.1.error_rate()
            .partial_cmp(&a.1.error_rate())
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    let mut has_weak = false;
    for (ch, stat) in weak_keys.into_iter().take(4) {
        if stat.errors > 0 {
            has_weak = true;
            let display_char = if *ch == ' ' {
                "ESPACIO".to_string()
            } else {
                format!("'{}'", ch)
            };
            sidebar_all_lines.push(Line::from(vec![
                Span::styled(
                    format!(" • Tecla {}: ", display_char),
                    Style::default().fg(Theme::ERROR),
                ),
                Span::styled(
                    format!("{:.1}% fallo ({} err)", stat.error_rate(), stat.errors),
                    Style::default().fg(Theme::MUTED),
                ),
            ]));
        }
    }

    if !has_weak {
        sidebar_all_lines.push(Line::from(Span::styled(
            " • Sensores nominales (0 fallos registrados)",
            Style::default().fg(Theme::SUCCESS),
        )));
    }

    let sidebar = Paragraph::new(sidebar_all_lines)
        .block(Theme::retro_block(
            "✦ BITÁCORA DEL PILOTO & TELEMETRÍA ✦",
            Theme::NEBULA_PURPLE,
        ))
        .wrap(Wrap { trim: true });
    f.render_widget(sidebar, body_chunks[1]);

    // 3. Footer Keybinds
    let footer_spans = vec![
        Span::styled(
            "[←/→ h/l] ",
            Style::default()
                .fg(Theme::PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Planeta  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[ENTER] ",
            Style::default()
                .fg(Theme::SUCCESS)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Aterrizar/Abrir  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[D] ",
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Adaptativo  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[E] ",
            Style::default()
                .fg(Theme::PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Telemetría  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[Q] ",
            Style::default()
                .fg(Theme::MUTED)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Salir", Style::default().fg(Theme::TEXT)),
    ];
    let footer = Paragraph::new(Line::from(footer_spans))
        .block(Theme::retro_block("MANDOS DE LA NAVE", Theme::MUTED))
        .alignment(Alignment::Center);
    f.render_widget(footer, chunks[2]);
}

/// Draws the fixed dotted route joining each planet to the next on the
/// galaxy map ([`MapMode::Full`] only; the caller already checked the
/// mode). Each dot is a [`route_point`] sample of the ship's idle cruise
/// curve, painted as a muted `·` only on blank cells inside `map_area`,
/// so cards and other content stay untouched.
fn render_route(f: &mut Frame, map_area: Rect, planet_rects: &[Rect]) {
    let gutter = ship_gutter(map_area);
    let buf = f.buffer_mut();
    let buf_area = buf.area;
    for from in 0..PLANET_COUNT - 1 {
        for sample in 1..ROUTE_SAMPLES {
            let Some((x, y)) = route_point(gutter, planet_rects, from, sample) else {
                continue;
            };
            let pos = Position::new(x, y);
            if !map_area.contains(pos) || !buf_area.contains(pos) {
                continue;
            }
            if let Some(cell) = buf.cell_mut(pos)
                && cell.symbol() == " "
            {
                cell.set_symbol("·")
                    .set_style(Style::default().fg(Theme::MUTED));
            }
        }
    }
}

/// Paints the decorative ambient of the galaxy map ([`MapMode::Full`] only;
/// the caller already checked the mode): first the fixed landmarks below
/// the visible top-row planets, then the sparse starfield. Both write only
/// blank cells outside every visible card, so cards and route dots stay
/// untouched; the ship is painted afterwards and may cover decoration.
/// Reduced motion pins the star twinkle at tick 0.
fn render_ambient(f: &mut Frame, map_area: Rect, planet_rects: &[Rect], app: &App) {
    let tick = if app.reduced_motion {
        0
    } else {
        (app.ship.total_elapsed().as_millis() / 700) as u64
    };
    let visible = |r: &&Rect| r.width > 0 && r.height > 0;
    let in_card = |pos: Position| planet_rects.iter().filter(visible).any(|r| r.contains(pos));
    let buf = f.buffer_mut();
    let buf_area = buf.area;

    for (planet, card) in planet_rects.iter().enumerate() {
        let Some(index) = ambient::landmark_for_planet(planet) else {
            continue;
        };
        let Some(rect) = ambient::landmark_rect(map_area, *card) else {
            continue;
        };
        if planet_rects
            .iter()
            .filter(visible)
            .any(|r| r.intersects(rect))
        {
            continue;
        }
        for (row, text) in ambient::LANDMARKS[index].rows.iter().enumerate() {
            for (col, ch) in text.chars().enumerate() {
                if ch == ' ' {
                    continue;
                }
                let pos = Position::new(rect.x + col as u16, rect.y + row as u16);
                if !buf_area.contains(pos) {
                    continue;
                }
                if let Some(cell) = buf.cell_mut(pos)
                    && cell.symbol() == " "
                {
                    cell.set_char(ch).set_style(
                        Style::default().fg(ambient::landmark_cell_color(index, row, col)),
                    );
                }
            }
        }
    }

    for y in map_area.y..map_area.y.saturating_add(map_area.height) {
        for x in map_area.x..map_area.x.saturating_add(map_area.width) {
            let pos = Position::new(x, y);
            if !buf_area.contains(pos) || in_card(pos) {
                continue;
            }
            let Some(star) = ambient::star_at(x, y, tick) else {
                continue;
            };
            if let Some(cell) = buf.cell_mut(pos)
                && cell.symbol() == " "
            {
                cell.set_symbol(star.glyph)
                    .set_style(Style::default().fg(star.color));
            }
        }
    }
}

/// Renders the animated ship sprite on the galaxy map ([`MapMode::Full`]
/// only; the caller already checked the mode). The ship follows the
/// planets' zigzag: [`ship_x`] lerps its center column between the
/// straddled cards' centers by the fractional planet position, while
/// [`ship_y`] curves (smoothstep) between the hover rows right above those
/// two cards and dips down onto the docked card's top row by `dock_depth`
/// while [`ShipPhase::Descending`] (reversing while
/// [`ShipPhase::Ascending`]). The ship is an 11x3
/// side-view sprite painted cell by cell with true-color half blocks
/// ([`ship_cells`]), nose toward the travel direction; transparent
/// subpixels leave the starfield or planet disc behind untouched. During
/// [`ShipPhase::Traveling`] a flame plume ([`plume_cells`]) trails on the
/// sprite's middle row, directly behind the ship, flicker-synced with the
/// thruster frames.
fn render_ship_sprite(f: &mut Frame, map_area: Rect, planet_rects: &[Rect], app: &App) {
    let gutter = ship_gutter(map_area);
    // D10: reduced motion pins the thruster flicker at frame 0; full mode
    // cycles with the 120ms flicker clock.
    let frame_idx = if app.reduced_motion {
        0
    } else {
        app.ship.frame_index()
    };
    let sprite_h = SHIP_HEIGHT;
    let frame_w = SHIP_WIDTH;

    if planet_rects.iter().all(|r| r.width == 0 || r.height == 0) {
        return; // degenerate layout: no visible planet to fly over
    }

    // D9 docked render: a docked ship renders as a fully-settled descend —
    // ship_y maps Descending + dock_depth 1.0 onto the card's top row.
    // Passing the real (Idle) phase would park it back on the card's hover
    // row, because `ship_y` short-circuits Idle to the cruise row and
    // `dock_depth()` itself returns 0.0 when idle.
    let (phase, dock_depth) = if app.is_docked() {
        (ShipPhase::Descending, 1.0)
    } else {
        (app.ship.phase(), app.ship.dock_depth())
    };

    let center_x = ship_x(planet_rects, app.ship.position());
    let center_y = ship_y(
        gutter,
        planet_rects,
        app.ship.position(),
        app.selected_planet_index,
        phase,
        dock_depth,
    );

    // Center → top-left conversion, clamped inside the map body so the
    // sprite and its trail can never spill into the header or sidebar.
    let max_x = map_area
        .x
        .saturating_add(map_area.width)
        .saturating_sub(frame_w)
        .max(map_area.x);
    let left = if center_x.is_finite() {
        (center_x - frame_w as f32 / 2.0).round() as u16
    } else {
        map_area.x
    };
    let rect_x = left.clamp(map_area.x, max_x);

    let max_y = map_area
        .y
        .saturating_add(map_area.height)
        .saturating_sub(sprite_h)
        .max(map_area.y);
    let top = if center_y.is_finite() {
        (center_y - sprite_h as f32 / 2.0).round() as u16
    } else {
        map_area.y
    };
    let rect_y = top.clamp(map_area.y, max_y);

    let rect = Rect::new(rect_x, rect_y, frame_w, sprite_h);
    let facing = app.ship.facing();
    let buf = f.buffer_mut();
    let buf_area = buf.area;
    let paint = |buf: &mut ratatui::buffer::Buffer, x: i32, y: i32, half: &HalfBlockCell| {
        let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
            return;
        };
        let pos = Position::new(x, y);
        if !map_area.contains(pos) || !buf_area.contains(pos) {
            return;
        }
        if let Some(cell) = buf.cell_mut(pos) {
            paint_half_block(cell, half);
        }
    };

    for (row, cells) in ship_cells(facing, frame_idx).iter().enumerate() {
        for (col, half) in cells.iter().enumerate() {
            paint(
                buf,
                i32::from(rect.x) + col as i32,
                i32::from(rect.y) + row as i32,
                half,
            );
        }
    }

    // Travel plume: flame cells on the sprite's middle row, directly behind
    // the ship (opposite the nose), index 0 nearest the hull.
    if app.ship.phase() == ShipPhase::Traveling {
        let plume_y = i32::from(rect.y) + 1;
        for (i, half) in plume_cells(frame_idx).iter().enumerate() {
            let x = match facing {
                Facing::Right => i32::from(rect.x) - 1 - i as i32,
                Facing::Left => i32::from(rect.x) + i32::from(SHIP_WIDTH) + i as i32,
            };
            paint(buf, x, plume_y, half);
        }
    }
}

/// Styled [`Line`] for one row of the planet lesson list. Headers render
/// dimmed/bold; lesson rows show a selection marker, a passed badge, the
/// title and target CPM.
fn menu_row_line(row: &MenuRow, app: &App, lessons: &[Lesson]) -> Line<'static> {
    match row {
        MenuRow::Header(title) => Line::from(Span::styled(
            title.clone(),
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        )),
        MenuRow::Lesson(flat_idx) => {
            let lesson = &lessons[*flat_idx];
            let passed = app
                .user_progress
                .completed_lessons
                .get(&lesson.id)
                .map(|score| score.passed)
                .unwrap_or(false);
            let is_selected = *flat_idx == app.selected_lesson_index;

            let marker = if is_selected { "▶ " } else { "  " };
            let badge = if passed { "✔ " } else { "  " };
            let style = if is_selected {
                Style::default()
                    .fg(Theme::PRIMARY)
                    .add_modifier(Modifier::BOLD)
            } else if passed {
                Style::default().fg(Theme::SUCCESS)
            } else {
                Style::default().fg(Theme::TEXT)
            };

            let text = format!(
                "{marker}{badge}{} · {:.0} CPM",
                lesson.title, lesson.target_cpm
            );
            Line::from(Span::styled(text, style))
        }
    }
}

fn render_planet_lessons(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(7),
            Constraint::Min(12),
            Constraint::Length(3),
        ])
        .split(f.area());

    render_header(f, chunks[0]);

    let body_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .split(chunks[1]);

    // Left panel: section-grouped lesson list for the selected tier. `rows`
    // is shared with `EventHandler::handle_mouse` via `App::current_tier_rows`
    // so click hit-testing can never see a different row order than render.
    let tier = app.selected_tier();
    let lessons = app.available_lessons();
    let rows = app.current_tier_rows();

    let list_area = lesson_list_area(f.area());
    let list_title = format!(" ◎ {} :: SECTORES ", tier.planet_name());
    let list_block = Theme::retro_block(&list_title, Theme::PRIMARY);
    let inner = list_block.inner(list_area);
    f.render_widget(list_block, list_area);

    if inner.height > 0 {
        let capacity = inner.height as usize;
        let selected_display = display_index_of(&rows, app.selected_lesson_index).unwrap_or(0);
        let start = band_viewport_start(selected_display, capacity);

        let lines: Vec<Line> = rows
            .iter()
            .skip(start)
            .take(capacity)
            .map(|row| menu_row_line(row, app, &lessons))
            .collect();
        f.render_widget(Paragraph::new(lines), inner);
    }

    // Right panel: compact tier telemetry.
    let tier_progress = Curriculum::all_tier_progress(&app.user_progress);
    let tp = &tier_progress[tier.index()];
    let sidebar_lines = vec![
        Line::from(Span::styled(
            tier.name(),
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(vec![
            Span::styled("Sectores conquistados: ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                format!("{}/{}", tp.passed, tp.total),
                Style::default()
                    .fg(Theme::SUCCESS)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        Line::from(vec![
            Span::styled("Velocidad mínima: ", Style::default().fg(Theme::MUTED)),
            Span::styled(
                format!("{:.0} CPM", tier.min_cpm()),
                Style::default().fg(Theme::TEXT),
            ),
        ]),
    ];
    let sidebar = Paragraph::new(sidebar_lines)
        .block(Theme::retro_block(
            "✦ TELEMETRÍA DEL SECTOR ✦",
            Theme::NEBULA_PURPLE,
        ))
        .wrap(Wrap { trim: true });
    f.render_widget(sidebar, body_chunks[1]);

    // Footer keybinds.
    let footer_spans = vec![
        Span::styled(
            "[↑/↓ j/k] ",
            Style::default()
                .fg(Theme::PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Lección  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[ENTER] ",
            Style::default()
                .fg(Theme::SUCCESS)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Practicar  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[ESC/←] ",
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Volver al mapa  ", Style::default().fg(Theme::TEXT)),
        Span::styled(
            "[Q] ",
            Style::default()
                .fg(Theme::MUTED)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("Volver", Style::default().fg(Theme::TEXT)),
    ];
    let footer = Paragraph::new(Line::from(footer_spans))
        .block(Theme::retro_block("MANDOS DE LA NAVE", Theme::MUTED))
        .alignment(Alignment::Center);
    f.render_widget(footer, chunks[2]);
}

fn render_practice(f: &mut Frame, app: &App) {
    if let Some(engine) = &app.current_engine {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(4),
                Constraint::Length(6),
                Constraint::Min(10),
                Constraint::Length(3),
            ])
            .split(f.area());

        // 1. Stats Bar (Speed, accuracy, time, progress)
        StatsBar::render(f, chunks[0], engine);

        // 2. Typing Area
        let typing_widget = TypingArea::render(engine);
        f.render_widget(typing_widget, chunks[1]);

        // 3. Spanish ISO Keyboard Visualizer
        let target_char = engine.current_expected_char();
        let keyboard_widget = KeyboardVisualizer::render(target_char);
        f.render_widget(keyboard_widget, chunks[2]);

        // 4. Practice Footer
        let footer_spans = vec![
            Span::styled(
                "[ESC] ",
                Style::default()
                    .fg(Theme::MUTED)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Abortar al Menú   ", Style::default().fg(Theme::TEXT)),
            Span::styled(
                "[TAB] ",
                Style::default()
                    .fg(Theme::SECONDARY)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled("Reiniciar Misión   ", Style::default().fg(Theme::TEXT)),
            Span::styled(
                "✦ FILA GUÍA: Mantén dedos en ASDF - JKLÑ sin apartar la vista ✦",
                Style::default().fg(Theme::NEBULA_PURPLE),
            ),
        ];
        let footer = Paragraph::new(Line::from(footer_spans))
            .block(Theme::retro_block("MANDOS DE VUELO", Theme::MUTED))
            .alignment(Alignment::Center);
        f.render_widget(footer, chunks[3]);
    }
}

/// Empty-state copy shared by the summary, keyboard and evolution panels.
const STATS_EMPTY_MESSAGE: &str =
    "Aún no hay datos de vuelo. Completá una misión para encender la telemetría.";

/// Heatmap rows of the keyboard panel (the last row is the space bar).
const HEATMAP_ROWS: [&[char]; 4] = [
    &['q', 'w', 'e', 'r', 't', 'y', 'u', 'i', 'o', 'p'],
    &['a', 's', 'd', 'f', 'g', 'h', 'j', 'k', 'l', 'ñ'],
    &['z', 'x', 'c', 'v', 'b', 'n', 'm', ',', '.', '-'],
    &['á', 'é', 'í', 'ó', 'ú', 'ü'],
];

/// Number of recent sessions plotted by the evolution panel.
const EVOLUTION_SESSIONS: usize = 12;

fn render_stats(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Length(1),
            Constraint::Min(8),
            Constraint::Length(3),
            Constraint::Length(3),
        ])
        .split(f.area());

    render_stats_summary(f, app, chunks[0]);
    render_stats_tab_bar(f, app, chunks[1]);
    match app.stats_tab {
        StatsTab::Keyboard => render_stats_keyboard(f, app, chunks[2]),
        StatsTab::Evolution => render_stats_evolution(f, app, chunks[2]),
        StatsTab::Table => render_stats_table(f, app, chunks[2]),
    }
    render_stats_recommendation(f, app, chunks[3]);
    render_stats_footer(f, chunks[4]);
}

fn stats_empty_line() -> Line<'static> {
    Line::from(Span::styled(
        STATS_EMPTY_MESSAGE,
        Style::default().fg(Theme::MUTED),
    ))
}

fn pass_color(passed: bool) -> Color {
    if passed { Theme::SUCCESS } else { Theme::ERROR }
}

fn render_stats_summary(f: &mut Frame, app: &App, area: Rect) {
    let tier = app.user_progress.unlocked_tier;
    let title = format!("✦ TELEMETRÍA DE VUELO · NIVEL {} ✦", tier.index() + 1);
    let sessions = app.user_progress.sessions_recent_first();

    let lines = match sessions.first() {
        None => vec![stats_empty_line()],
        Some(latest) => {
            let s = &latest.summary;
            let (min_cpm, min_acc) = (tier.min_cpm(), tier.min_accuracy());
            let speed_ok = s.cpm >= min_cpm;
            let acc_ok = s.accuracy >= min_acc;
            let text = Style::default().fg(Theme::TEXT);
            let mark = |ok: bool| if ok { "✓" } else { "✗" };
            vec![
                Line::from(vec![
                    Span::styled(
                        format!(
                            "Velocidad {:.0} CPM   PPM {:.1}   Precisión ",
                            s.cpm, s.raw_wpm
                        ),
                        text,
                    ),
                    Span::styled(
                        format!("{:.1}%", s.accuracy),
                        Style::default()
                            .fg(pass_color(acc_ok))
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("   Consistencia {:.0}%", s.consistency), text),
                ]),
                Line::from(vec![
                    Span::styled("Compuerta: ", Style::default().fg(Theme::MUTED)),
                    Span::styled(
                        format!("{} velocidad {:.0}/{:.0}", mark(speed_ok), s.cpm, min_cpm),
                        Style::default().fg(pass_color(speed_ok)),
                    ),
                    Span::styled(" · ", Style::default().fg(Theme::MUTED)),
                    Span::styled(
                        format!(
                            "{} precisión {:.1}/{:.0}",
                            mark(acc_ok),
                            s.accuracy,
                            min_acc
                        ),
                        Style::default().fg(pass_color(acc_ok)),
                    ),
                ]),
            ]
        }
    };

    let summary = Paragraph::new(lines).block(Theme::retro_block(&title, Theme::PRIMARY));
    f.render_widget(summary, area);
}

fn render_stats_tab_bar(f: &mut Frame, app: &App, area: Rect) {
    let selected = match app.stats_tab {
        StatsTab::Keyboard => 0,
        StatsTab::Evolution => 1,
        StatsTab::Table => 2,
    };
    let tabs = Tabs::new(vec!["[1] Teclado", "[2] Evolución", "[3] Tabla"])
        .select(selected)
        .style(Style::default().fg(Theme::MUTED))
        .highlight_style(
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        )
        .divider(" ");
    f.render_widget(tabs, area);
}

/// Colour and text of one heatmap key's error rate; `None` = no data.
fn heatmap_level(stat: Option<&KeyStat>) -> (Color, String) {
    match stat {
        None => (Theme::MUTED, "·".to_string()),
        Some(stat) => {
            let rate = stat.error_rate();
            let color = if rate > 7.0 {
                Theme::ERROR
            } else if rate > 4.0 {
                Theme::ACCENT
            } else if rate <= 2.0 {
                Theme::SUCCESS
            } else {
                Theme::TEXT
            };
            (color, format!("{rate:.1}"))
        }
    }
}

/// Rows a boxed heatmap needs: three letter rows and the space bar, 4 lines
/// each, plus the legend.
const HEATMAP_BOXED_HEIGHT: u16 = 4 * 4 + 1;
/// Inner width of one boxed key; the box is two columns wider.
const HEATMAP_KEY_WIDTH: usize = 5;
/// Left offset of each letter row, mimicking a physical keyboard's stagger
/// (home row ~1/4 key, bottom row ~3/4 key).
const HEATMAP_ROW_OFFSETS: [usize; 3] = [0, 2, 5];

/// One boxed key as its four lines (top border, label, value, bottom border).
fn heatmap_box(key: char, stat: Option<&KeyStat>, width: usize) -> [Vec<Span<'static>>; 4] {
    let label = if key == ' ' { "ESPACIO".to_string() } else { key.to_string() };
    let (color, value) = heatmap_level(stat);
    let border = Style::default().fg(color);
    let label_style = if stat.is_some() {
        Style::default().fg(Theme::TEXT).add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(Theme::MUTED)
    };
    [
        vec![Span::styled(format!("╭{}╮", "─".repeat(width)), border)],
        vec![
            Span::styled("│", border),
            Span::styled(format!("{label:^width$}"), label_style),
            Span::styled("│", border),
        ],
        vec![Span::styled(format!("│{value:^width$}│"), border)],
        vec![Span::styled(format!("╰{}╯", "─".repeat(width)), border)],
    ]
}

/// Boxed heatmap: staggered letter rows, the accented vowels as a separate
/// 2-column group on the right, and the space bar under `c`..`m`.
fn heatmap_boxed_lines(key_stats: &HashMap<char, KeyStat>) -> Vec<Line<'static>> {
    let key_cols = HEATMAP_KEY_WIDTH + 2;
    let main_width = HEATMAP_ROW_OFFSETS[2] + HEATMAP_ROWS[0].len() * key_cols;
    let accents = HEATMAP_ROWS[3];
    let mut lines = Vec::new();

    for (r, row) in HEATMAP_ROWS[..3].iter().enumerate() {
        let offset = HEATMAP_ROW_OFFSETS[r];
        let mut parts: [Vec<Span<'static>>; 4] = Default::default();
        for part in parts.iter_mut() {
            part.push(Span::raw(" ".repeat(offset)));
        }
        for &key in row.iter() {
            for (part, spans) in parts.iter_mut().zip(heatmap_box(key, key_stats.get(&key), HEATMAP_KEY_WIDTH)) {
                part.extend(spans);
            }
        }
        let used = offset + row.len() * key_cols;
        for part in parts.iter_mut() {
            part.push(Span::raw(" ".repeat(main_width - used + 3)));
        }
        for &key in accents.iter().skip(r * 2).take(2) {
            for (part, spans) in parts.iter_mut().zip(heatmap_box(key, key_stats.get(&key), HEATMAP_KEY_WIDTH)) {
                part.extend(spans);
            }
        }
        lines.extend(parts.into_iter().map(Line::from));
    }

    // Space bar spans from `c` to `m` on the bottom row.
    let space_offset = HEATMAP_ROW_OFFSETS[2] + 2 * key_cols;
    let space_width = 5 * key_cols - 2;
    for spans in heatmap_box(' ', key_stats.get(&' '), space_width) {
        let mut line = vec![Span::raw(" ".repeat(space_offset))];
        line.extend(spans);
        lines.push(Line::from(line));
    }
    lines
}

/// Compact heatmap for short terminals: one line per keyboard row.
fn heatmap_compact_lines(key_stats: &HashMap<char, KeyStat>) -> Vec<Line<'static>> {
    let space_row: &[char] = &[' '];
    HEATMAP_ROWS
        .iter()
        .copied()
        .chain([space_row])
        .enumerate()
        .map(|(i, row)| {
            let offset = HEATMAP_ROW_OFFSETS.get(i).copied().unwrap_or(0);
            let mut spans = vec![Span::raw(" ".repeat(offset))];
            for &key in row {
                let label = if key == ' ' { "ESPACIO".to_string() } else { key.to_string() };
                let (color, value) = heatmap_level(key_stats.get(&key));
                spans.push(Span::styled(format!(" {label}"), Style::default().fg(Theme::TEXT)));
                spans.push(Span::styled(format!("{value:>5}"), Style::default().fg(color)));
            }
            Line::from(spans)
        })
        .collect()
}

fn render_stats_keyboard(f: &mut Frame, app: &App, area: Rect) {
    let block = Theme::retro_block("MAPA DE CALOR · % ERROR POR TECLA", Theme::SECONDARY);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let key_stats = &app.user_progress.key_stats;
    if key_stats.is_empty() {
        f.render_widget(Paragraph::new(stats_empty_line()), inner);
        return;
    }

    // Tall panels draw every key as a closed box; short terminals (80x24)
    // fall back to one line per keyboard row.
    let mut lines = if inner.height >= HEATMAP_BOXED_HEIGHT {
        heatmap_boxed_lines(key_stats)
    } else {
        heatmap_compact_lines(key_stats)
    };
    lines.push(Line::from(vec![
        Span::styled("■ ≤2%  ", Style::default().fg(Theme::SUCCESS)),
        Span::styled("■ 2–4%  ", Style::default().fg(Theme::TEXT)),
        Span::styled("■ 4–7%  ", Style::default().fg(Theme::ACCENT)),
        Span::styled("■ >7%  ", Style::default().fg(Theme::ERROR)),
        Span::styled("· sin datos", Style::default().fg(Theme::MUTED)),
    ]));

    f.render_widget(Paragraph::new(lines), inner);
}

fn render_stats_evolution(f: &mut Frame, app: &App, area: Rect) {
    let block = Theme::retro_block("EVOLUCIÓN · ÚLTIMAS 12 SESIONES", Theme::NEBULA_PURPLE);
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut sessions: Vec<&SessionRecord> = app
        .user_progress
        .sessions_recent_first()
        .into_iter()
        .take(EVOLUTION_SESSIONS)
        .collect();
    sessions.reverse();

    let (Some(first), Some(last)) = (sessions.first(), sessions.last()) else {
        f.render_widget(Paragraph::new(stats_empty_line()), inner);
        return;
    };

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(2),
            Constraint::Length(1),
            Constraint::Min(2),
        ])
        .split(inner);

    let min_acc = app.user_progress.unlocked_tier.min_accuracy();
    let label = Style::default().fg(Theme::TEXT);

    f.render_widget(
        Paragraph::new(Span::styled(
            format!(
                "Velocidad (CPM) · {:.0} → {:.0}",
                first.summary.cpm, last.summary.cpm
            ),
            label,
        )),
        rows[0],
    );
    let cpm: Vec<u64> = sessions.iter().map(|s| s.summary.cpm as u64).collect();
    f.render_widget(
        Sparkline::default()
            .data(&cpm)
            .style(Style::default().fg(Theme::PRIMARY)),
        rows[1],
    );

    let over_goal = sessions
        .iter()
        .filter(|s| s.summary.accuracy >= min_acc)
        .count();
    f.render_widget(
        Paragraph::new(Span::styled(
            format!(
                "Precisión (%) · {:.1} → {:.1} · meta {:.0} · {} de {} sobre la meta",
                first.summary.accuracy,
                last.summary.accuracy,
                min_acc,
                over_goal,
                sessions.len()
            ),
            label,
        )),
        rows[2],
    );
    let accuracy: Vec<u64> = sessions
        .iter()
        .map(|s| ((s.summary.accuracy - 80.0).max(0.0) * 10.0) as u64)
        .collect();
    f.render_widget(
        Sparkline::default()
            .data(&accuracy)
            .max(200)
            .style(Style::default().fg(pass_color(last.summary.accuracy >= min_acc))),
        rows[3],
    );
}

fn render_stats_table(f: &mut Frame, app: &App, area: Rect) {
    let mut lines = Vec::new();

    let mut stats: Vec<_> = app.user_progress.key_stats.iter().collect();
    stats.sort_by_key(|b| std::cmp::Reverse(b.1.attempts));

    if stats.is_empty() {
        lines.push(Line::from(Span::styled("Aún no hay datos de vuelo registrados. ¡Completa misiones para generar tu cartografía estelar!", Style::default().fg(Theme::MUTED))));
    } else {
        lines.push(Line::from(vec![Span::styled(
            format!(
                "{:<8} {:<12} {:<12} {:<15} {:<15}",
                "Tecla", "Intentos", "Impactos", "% Error", "Latencia Med."
            ),
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        )]));
        lines.push(Line::from(Span::styled(
            "─".repeat(65),
            Style::default().fg(Theme::MUTED),
        )));

        // Borders (2) + header + separator leave the rest for rows.
        let fitting_rows = usize::from(area.height.saturating_sub(4)).min(14);
        for (ch, stat) in stats.into_iter().take(fitting_rows) {
            let error_color = if stat.error_rate() > 4.0 {
                Theme::ERROR
            } else {
                Theme::SUCCESS
            };
            let display_char = if *ch == ' ' {
                "ESPACIO".to_string()
            } else {
                format!("'{}'", ch)
            };

            lines.push(Line::from(vec![
                Span::styled(
                    format!("{:<8} ", display_char),
                    Style::default().fg(Theme::TEXT),
                ),
                Span::styled(
                    format!("{:<12} ", stat.attempts),
                    Style::default().fg(Theme::MUTED),
                ),
                Span::styled(
                    format!("{:<12} ", stat.errors),
                    Style::default().fg(Theme::MUTED),
                ),
                Span::styled(
                    format!("{:<14.1}% ", stat.error_rate()),
                    Style::default()
                        .fg(error_color)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:.0} ms", stat.avg_latency_ms()),
                    Style::default().fg(Theme::TEXT),
                ),
            ]));
        }
    }

    let stats_widget = Paragraph::new(lines)
        .block(Theme::retro_block(
            "TELEMETRÍA HISTÓRICA DE VUELO",
            Theme::PRIMARY,
        ))
        .alignment(Alignment::Left);
    f.render_widget(stats_widget, area);
}

fn render_stats_recommendation(f: &mut Frame, app: &App, area: Rect) {
    let tier = app.user_progress.unlocked_tier;
    let (min_cpm, min_acc) = (tier.min_cpm(), tier.min_accuracy());
    let sessions = app.user_progress.sessions_recent_first();

    let verdict = match sessions.first().map(|r| &r.summary) {
        None => "Completá una misión para recibir una recomendación. ".to_string(),
        Some(s) if s.accuracy < min_acc => format!(
            "Te frena la precisión (faltan {:.1} pts). ",
            min_acc - s.accuracy
        ),
        Some(s) if s.cpm < min_cpm => {
            format!("Te frena la velocidad (faltan {:.0} CPM). ", min_cpm - s.cpm)
        }
        Some(_) => "Compuerta superada. ".to_string(),
    };

    let mut spans = vec![Span::styled(verdict, Style::default().fg(Theme::TEXT))];
    let weak: Vec<String> = app
        .weak_keys_ranked()
        .into_iter()
        .take(4)
        .map(|c| {
            if c == ' ' {
                "ESPACIO".to_string()
            } else {
                c.to_string()
            }
        })
        .collect();
    if !weak.is_empty() {
        spans.push(Span::styled("Practicá: ", Style::default().fg(Theme::TEXT)));
        spans.push(Span::styled(
            weak.join(", "),
            Style::default()
                .fg(Theme::ACCENT)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::raw("  "));
    }
    spans.push(Span::styled(
        "[D] ",
        Style::default()
            .fg(Theme::SECONDARY)
            .add_modifier(Modifier::BOLD),
    ));
    spans.push(Span::styled(
        "Iniciar Drill: Palabras Débiles",
        Style::default().fg(Theme::TEXT),
    ));

    let panel = Paragraph::new(Line::from(spans))
        .block(Theme::retro_block("PRÓXIMA MANIOBRA", Theme::ACCENT));
    f.render_widget(panel, area);
}

fn render_stats_footer(f: &mut Frame, area: Rect) {
    let key = |label: &'static str, color: Color| {
        Span::styled(
            label,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )
    };
    let text = |label: &'static str| Span::styled(label, Style::default().fg(Theme::TEXT));

    let full = Line::from(vec![
        key("[1-3 / TAB] ", Theme::PRIMARY),
        text("Cambiar vista   "),
        key("[D] ", Theme::SECONDARY),
        text("Drill   "),
        key("[ESC / ENTER / Q] ", Theme::PRIMARY),
        text("Volver al Comando Central"),
    ]);
    // Narrow terminals (80 columns) cannot fit the full hint line inside
    // the borders; the compact form keeps "Volver al Comando Central".
    let line = if full.width() + 2 <= usize::from(area.width) {
        full
    } else {
        Line::from(vec![
            key("[1-3/TAB] ", Theme::PRIMARY),
            text("Vista  "),
            key("[D] ", Theme::SECONDARY),
            text("Drill  "),
            key("[ESC/ENTER/Q] ", Theme::PRIMARY),
            text("Volver al Comando Central"),
        ])
    };

    let footer = Paragraph::new(line)
        .block(Theme::retro_block("ACCIONES", Theme::MUTED))
        .alignment(Alignment::Center);
    f.render_widget(footer, area);
}

/// Renders the session-history view (`CurrentView::History`), reached from
/// `MainMenu` via `b`/`B`.
///
/// States covered: **ideal** (populated list) and **empty** (fresh install,
/// no sessions yet). Loading/error/partial states are deliberately not
/// modeled here — unlike an async fetch, `app.user_progress` is already
/// fully loaded into memory by `App::with_repository` before any frame is
/// drawn, so there is no in-flight or failable read at render time.
///
/// Reads exclusively through [`crate::core::model::UserProgress::sessions_recent_first`]
/// — never `app.user_progress.sessions` directly — so entries always appear
/// most-recent-first regardless of storage/retention order (design D7).
///
/// Deliberately out of scope (spec's history-view negative scenarios,
/// design's content-scope requirement): no confusion/substitution matrix, no
/// per-finger latency breakdown, no net-WPM figure, no export/import
/// control. That data is stored (`SessionSummary::net_wpm`, `SessionBucket`,
/// etc.) but intentionally not surfaced by this view.
fn render_history(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(10), Constraint::Length(3)])
        .split(f.area());

    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        "✦ BITÁCORA DE VUELO — HISTORIAL DE SESIONES ✦",
        Style::default()
            .fg(Theme::PRIMARY)
            .add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    let sessions = app.user_progress.sessions_recent_first();

    if sessions.is_empty() {
        lines.push(Line::from(Span::styled(
            "Aún no hay sesiones en tu bitácora. Completa una lección o un drill para comenzar tu historial de vuelo.",
            Style::default().fg(Theme::MUTED),
        )));
    } else {
        for record in sessions {
            lines.push(session_history_line(record));
        }
    }

    let history_widget = Paragraph::new(lines)
        .block(Theme::retro_block("HISTORIAL DE SESIONES", Theme::PRIMARY))
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });
    f.render_widget(history_widget, chunks[0]);

    let footer_spans = vec![
        Span::styled(
            "[ESC / ENTER / Q] ",
            Style::default()
                .fg(Theme::PRIMARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "Volver al Comando Central",
            Style::default().fg(Theme::TEXT),
        ),
    ];
    let footer = Paragraph::new(Line::from(footer_spans))
        .block(Theme::retro_block("ACCIONES", Theme::MUTED))
        .alignment(Alignment::Center);
    f.render_widget(footer, chunks[1]);
}

/// One rendered line for a single [`SessionRecord`], with kind-specific
/// detail. Never reads `summary.net_wpm` — see [`render_history`]'s
/// content-scope note.
fn session_history_line(record: &SessionRecord) -> Line<'static> {
    let (kind_label, detail) = match &record.kind {
        SessionKind::Lesson {
            lesson_id, passed, ..
        } => {
            let result = if *passed {
                "✓ Aprobado"
            } else {
                "✗ No aprobado"
            };
            ("LECCIÓN".to_string(), format!("{lesson_id} — {result}"))
        }
        SessionKind::Drill => (
            "DRILL".to_string(),
            "Práctica de palabras débiles".to_string(),
        ),
        // Legacy kind: no longer produced, but older history files still hold it.
        SessionKind::Dictation {
            completed_words,
            total_words,
            ..
        } => (
            "DICTADO".to_string(),
            format!("{completed_words}/{total_words} palabras"),
        ),
    };

    let summary = &record.summary;
    Line::from(vec![
        Span::styled(
            format!("• {kind_label:<8} "),
            Style::default()
                .fg(Theme::SECONDARY)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("{detail} — "), Style::default().fg(Theme::TEXT)),
        Span::styled(
            format!(
                "{:.0} CPM · {:.1}% precisión · {}s",
                summary.cpm, summary.accuracy, record.duration_secs
            ),
            Style::default().fg(Theme::MUTED),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::model::{
        PlanetStatus, SessionKind, SessionRecord, SessionSummary, UserProgress,
    };
    use crate::tui::planet_layout::{PLANET_CARD_WIDTH, SHIP_GUTTER_HEIGHT, planet_at};
    use ratatui::style::Color;
    use ratatui::{Terminal, backend::TestBackend};
    use std::time::Duration;

    /// True when `symbols` contains at least one half-block disc glyph
    /// (`▀`/`▄`) — the map-card lane contract painted by
    /// [`crate::tui::components::render_map_card`].
    fn contains_half_block(symbols: &str) -> bool {
        symbols.contains('▀') || symbols.contains('▄')
    }

    /// Light shown by tier `tier`'s sphere inside `rect`: the truecolor
    /// channel sum over the fg and bg of its half-block cells, divided by
    /// the brightness of the tier's own palette (mean of its two tones),
    /// so cards with brighter or darker palettes compare fairly.
    fn lane_light(buffer: &ratatui::buffer::Buffer, rect: Rect, tier: usize) -> f64 {
        let channel_sum = |color: Color| match color {
            Color::Rgb(r, g, b) => r as u32 + g as u32 + b as u32,
            _ => 0,
        };
        let palette = crate::tui::planets::TIER_PALETTES[tier];
        let tone_sum = |c: crate::tui::planets::Rgb| c.r as u32 + c.g as u32 + c.b as u32;
        let palette_brightness =
            f64::from(tone_sum(palette.primary) + tone_sum(palette.secondary)) / 2.0;
        let mut total = 0;
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                if let Some(cell) = buffer.cell(ratatui::layout::Position::new(x, y))
                    && contains_half_block(cell.symbol())
                {
                    total += channel_sum(cell.fg) + channel_sum(cell.bg);
                }
            }
        }
        f64::from(total) / palette_brightness
    }

    /// Renders `app` into a `width x height` `TestBackend` buffer and returns
    /// every cell symbol concatenated into a single string, so plain
    /// `contains` checks can assert on rendered content.
    fn render_to_string(app: &App, width: u16, height: u16) -> String {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        terminal
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|cell| cell.symbol())
            .collect()
    }

    /// Every cell (glyph + fg + bg) inside `rect`, row-major: half-block
    /// shading changes in color, so frame diffs compare whole cells.
    fn lane_cells(buffer: &ratatui::buffer::Buffer, rect: Rect) -> Vec<ratatui::buffer::Cell> {
        (rect.y..rect.y + rect.height)
            .flat_map(|y| (rect.x..rect.x + rect.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| buffer.cell(ratatui::layout::Position::new(x, y)).cloned())
            .collect()
    }

    /// Truecolor value of a pure sprite tone.
    fn rgb(c: crate::tui::planets::Rgb) -> Color {
        Color::Rgb(c.r, c.g, c.b)
    }

    /// Positions of every cell painted with the ship's cockpit tone (fg or
    /// bg). `▀`/`▄` are shared with the planets, so the ship is found by
    /// its exclusive cockpit color instead of a glyph.
    fn ship_cells_at(buffer: &ratatui::buffer::Buffer) -> Vec<(u16, u16)> {
        let cockpit = rgb(crate::tui::ship_sprite::COCKPIT);
        let area = buffer.area();
        (area.y..area.y + area.height)
            .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                buffer
                    .cell(ratatui::layout::Position::new(x, y))
                    .is_some_and(|c| c.fg == cockpit || c.bg == cockpit)
            })
            .collect()
    }

    /// Positions of every cell whose fg is the plume's near tone (the plume
    /// cell right behind the ship).
    fn plume_cells_at(buffer: &ratatui::buffer::Buffer) -> Vec<(u16, u16)> {
        let near = rgb(crate::tui::ship_sprite::PLUME_NEAR);
        let area = buffer.area();
        (area.y..area.y + area.height)
            .flat_map(|y| (area.x..area.x + area.width).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                buffer
                    .cell(ratatui::layout::Position::new(x, y))
                    .is_some_and(|c| c.fg == near)
            })
            .collect()
    }

    /// Renders `app` at `width x height` and returns the buffer.
    fn render_buffer(app: &App, width: u16, height: u16) -> ratatui::buffer::Buffer {
        let backend = TestBackend::new(width, height);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, app)).unwrap();
        terminal.backend().buffer().clone()
    }

    /// Concatenates the symbols of the cells inside `rect`, so assertions
    /// can scope their scans to a single widget's area.
    fn rect_symbols(buffer: &ratatui::buffer::Buffer, rect: Rect) -> String {
        let mut out = String::new();
        for y in rect.y..rect.y + rect.height {
            for x in rect.x..rect.x + rect.width {
                if let Some(cell) = buffer.cell(ratatui::layout::Position::new(x, y)) {
                    out.push_str(cell.symbol());
                }
            }
        }
        out
    }

    #[test]
    fn test_info_column_degrades_monotonically() {
        // Stacked D8 anatomy: the info block is as wide as the card, so the
        // meta line truncates instead of dropping wholesale.
        let long_name = "ORTOGRAFÍA ALARGADA";
        let meta = Some("7/9 sectores · meta 175 CPM");
        let rungs = [28u16, 22, 16, 10];
        let contents: Vec<[String; 3]> = rungs
            .map(|w| info_column_content(long_name, "◎", "DESTINO ACTUAL", "7/9", meta, w))
            .to_vec();

        // Line 3 is the progress·meta line: the leading progress digits
        // survive every rung, the trailing CPM detail drops first.
        for c in &contents {
            assert!(
                c[2].starts_with("7/9"),
                "progress must lead every rung: {:?}",
                c[2]
            );
        }
        assert!(
            contents[0][2].ends_with("CPM"),
            "full meta fits at rung 28: {:?}",
            contents[0][2]
        );
        for c in &contents[1..] {
            assert!(
                !c[2].contains("CPM"),
                "narrow rungs must drop the CPM meta: {:?}",
                c
            );
        }

        // ...then the planet name ellipsizes once it no longer fits.
        assert_eq!(contents[0][0], long_name, "name fits at rung 28 untouched");
        assert!(
            contents[2][0].ends_with('…'),
            "rung 16 must ellipsize the name: {:?}",
            contents[2][0]
        );
        assert!(
            contents[3][0].ends_with('…'),
            "rung 10 must ellipsize the name: {:?}",
            contents[3][0]
        );

        // Glyph + badge + progress NEVER drop at any rung (content-wise).
        for c in &contents {
            let joined = c.join("\n");
            assert!(
                joined.contains('◎'),
                "glyph must survive every rung: {joined}"
            );
            assert!(
                joined.contains("DESTINO ACTUAL"),
                "badge must survive every rung: {joined}"
            );
            assert!(
                joined.contains("7/9"),
                "progress must survive every rung: {joined}"
            );
        }

        // The amount of shown detail never grows as the column shrinks.
        let detail: Vec<usize> = contents
            .iter()
            .map(|c| {
                c.iter()
                    .map(|line| UnicodeWidthStr::width(line.as_str()))
                    .sum()
            })
            .collect();
        assert!(
            detail.windows(2).all(|w| w[0] >= w[1]),
            "detail must be monotonic non-increasing as width shrinks: {detail:?}"
        );
    }

    #[test]
    fn test_full_mode_planets_are_borderless_sprites() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, app.selected_planet_index);
        let progresses = Curriculum::all_tier_progress(&app.user_progress);

        for (i, card) in cards.iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue; // off-window planet: zero rect, nothing rendered
            }
            let symbols = rect_symbols(buffer, *card);
            for corner in ['╭', '╮', '╰', '╯'] {
                assert!(
                    !symbols.contains(corner),
                    "card {i} must not render a rounded border inside its rect:\n{symbols}"
                );
            }
            let tp = &progresses[i];
            let (glyph, _, _) = planet_style(tp.status);
            assert!(
                symbols.contains(glyph),
                "card {i} must show status glyph '{glyph}' in:\n{symbols}"
            );
            // D8 stacked anatomy: the info lines below the lane carry the
            // full badge text again (the card-wide info block replaced the
            // Batch-A 2-column side sliver that clipped it). The lane
            // itself paints the ray-cast sphere: half-block cells only.
            let lane = rect_symbols(buffer, sprite_lane(*card));
            assert!(
                contains_half_block(&lane),
                "card {i} lane must paint half-block sphere cells (▀/▄): '{lane}'"
            );
        }
    }

    #[test]
    fn mainmenu_selected_planet_visible_at_end_of_band() {
        // Camera follow: selecting the last planet pans the window so card 6
        // stays visible at the band's trailing edge, with its full stacked
        // anatomy — sprite lane on top, selection marker leading the info
        // rows BELOW the lane.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 6;
        app.ship.snap_to(6);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let card = planet_layout(map, 6)[6];
        assert!(
            card.width > 0 && card.height > 0,
            "selected end-of-band planet must be on screen: {card:?}"
        );
        let lane = rect_symbols(buffer, sprite_lane(card));
        assert!(
            lane.chars().any(|c| !c.is_whitespace()),
            "card 6 sprite lane must render: '{lane}'"
        );
        let info_top = card.y + sprite_lane(card).height;
        let marker_row = rect_symbols(buffer, Rect::new(card.x, info_top, card.width, 1));
        assert!(
            marker_row.contains('▶'),
            "selected card's marker+name row must render below the lane: '{marker_row}'"
        );
    }

    #[test]
    fn planets_render_in_horizontal_tier_order() {
        // The visible window renders tier cards left→right in tier order,
        // each as a stacked card: ray-cast sphere in the top lane rows,
        // status glyph in the info rows below the lane.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);
        let progresses = Curriculum::all_tier_progress(&app.user_progress);
        let visible: Vec<(usize, Rect)> = cards
            .iter()
            .cloned()
            .enumerate()
            .filter(|(_, r)| r.width > 0 && r.height > 0)
            .collect();
        assert!(
            visible.len() >= 2,
            "expected a multi-card window: {visible:?}"
        );
        for w in visible.windows(2) {
            assert!(
                w[1].1.x > w[0].1.x,
                "cards must render in tier order left→right: {visible:?}"
            );
        }
        for (i, card) in &visible {
            let lane = rect_symbols(buffer, sprite_lane(*card));
            assert!(
                lane.chars().any(|c| !c.is_whitespace()),
                "tier {i} sprite lane must render: '{lane}'"
            );
            let info_below_lane = Rect::new(
                card.x,
                card.y + sprite_lane(*card).height,
                card.width,
                card.height.saturating_sub(sprite_lane(*card).height),
            );
            let info = rect_symbols(buffer, info_below_lane);
            let (glyph, _, _) = planet_style(progresses[*i].status);
            assert!(
                info.contains(glyph),
                "tier {i} status glyph must sit in the info rows below the lane: '{info}'"
            );
        }
    }

    #[test]
    fn ship_renders_in_top_gutter_row() {
        // The parked ship flies in the top gutter rows, above the card band:
        // no ship glyph may dip into the cards' sprite lanes while idle.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let gutter = ship_gutter(map);
        // The ship is located by its exclusive cockpit color.
        let cells = ship_cells_at(buffer);
        assert!(!cells.is_empty(), "parked ship sprite must render");
        for (_, y) in cells {
            assert!(
                y >= gutter.y && y < gutter.y + gutter.height,
                "parked ship must stay inside the top gutter row (y={y})"
            );
        }
    }

    #[test]
    fn mainmenu_map_body_shorter_than_thirteen_rows_falls_back_to_compact() {
        // Full-window heights of 19–22 leave a 9–12 row map body (the
        // 7+3 header/footer chrome reservation). Those used to reach Full
        // mode and must now fall back to Compact with the taller lane.
        // The user-visible tell is the ship sprite: `render_ship_sprite`
        // runs in Full mode only.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        // 100×22 → map body 62×12: below the Full threshold → Compact.
        let compact_map = map_body_area(Rect::new(0, 0, 100, 22));
        assert_eq!(
            compact_map.height, 12,
            "fixture premise: body height after the 7+3 chrome reservation"
        );
        assert_eq!(map_mode(compact_map), MapMode::Compact);
        assert!(
            ship_cells_at(&render_buffer(&app, 100, 22)).is_empty(),
            "no ship lane below the 13-row Full threshold"
        );

        // 100×23 → map body 62×13: one row above the threshold → Full,
        // with exactly one card band (3 gutter + 10 card rows) fitting.
        let full_map = map_body_area(Rect::new(0, 0, 100, 23));
        assert_eq!(full_map.height, 13, "fixture premise: threshold + 1");
        assert_eq!(map_mode(full_map), MapMode::Full);
        assert!(
            !ship_cells_at(&render_buffer(&app, 100, 23)).is_empty(),
            "Full mode renders the ship gutter at threshold + 1"
        );
    }

    #[test]
    fn full_mode_sphere_spans_the_tall_lane() {
        // The ray-cast disc is 7×7 inside the 12-wide lane: centered
        // horizontally (glyph offset 2) and spanning the lane's full
        // height, so the sphere silhouette reaches the lane's top and
        // bottom rows alike — no blank filler rows below the sphere.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        for (i, card) in planet_layout(map, 0).iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue;
            }
            let lane = sprite_lane(*card);
            assert_eq!(lane.height, 7, "card {i} lane must be the tall sphere lane");
            for (row, label) in [(0u16, "top"), (lane.height - 1, "bottom")] {
                let row_symbols =
                    rect_symbols(buffer, Rect::new(lane.x, lane.y + row, lane.width, 1));
                assert!(
                    contains_half_block(&row_symbols),
                    "card {i} sphere must reach the lane's {label} row: '{row_symbols}'"
                );
            }
        }
    }

    #[test]
    fn no_border_chrome_inside_planet_cards() {
        // Cards are chrome-free across their FULL stacked extent: no
        // retro-block corner glyphs inside any visible card, and the info
        // rows below each sprite lane must carry text. The ray-cast sphere
        // paints only half blocks, so double-line box chrome (the legacy
        // tier-4 sprite art) is banned alongside the rounded-block chrome.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        for (i, card) in planet_layout(map, 0).iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue;
            }
            let symbols = rect_symbols(buffer, *card);
            for corner in ['╭', '╮', '╰', '╯', '╔', '╗', '╚', '╝', '║'] {
                assert!(
                    !symbols.contains(corner),
                    "card {i} must not render border chrome inside its rect:\n{symbols}"
                );
            }
            let info_below_lane = Rect::new(
                card.x,
                card.y + sprite_lane(*card).height,
                card.width,
                card.height.saturating_sub(sprite_lane(*card).height),
            );
            let info = rect_symbols(buffer, info_below_lane);
            assert!(
                info.chars().any(|c| !c.is_whitespace()),
                "card {i} info rows below the lane must render text: '{info}'"
            );
        }
    }

    #[test]
    fn mainmenu_planet_lane_rotates_over_time() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        // Slice-1 occlusion constraint: a ship DOCKED on a tier-4 card
        // covers ~11 left columns of that sprite lane (SHIP_WIDTH), so
        // frame-diff tests must either diff only visible columns or park
        // the ship elsewhere. Here the ship parks idle in the top gutter
        // over tier 0, so every lane's differing columns stay uncovered.
        app.ship.snap_to(0);

        let draw = |app: &App| {
            let backend = TestBackend::new(120, 40);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|f| render(f, app)).unwrap();
            terminal.backend().buffer().clone()
        };

        let before = draw(&app);
        // 1600ms is exactly two legacy idle sprite periods — it would park
        // the old two-frame sprite back on frame 0 — while every tier's
        // per-config rotation period (2400–8000ms) lands on a distinct
        // nonzero phase, so a rotating sphere must move at least one lane
        // cell per card.
        app.ship.advance(Duration::from_millis(1600));
        let after = draw(&app);

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        for (i, card) in planet_layout(map, 0).iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue; // off-window planet: no sprite lane on screen
            }
            if matches!(i, 3 | 4) {
                // GasBands tiers (SÍMBOLOS, CADENCIA) are pure latitude
                // belts (`gas_bands_step` takes no longitude), so their
                // discs are longitude-invariant and rotation is invisible
                // at map-card fidelity by construction. The mission clock
                // itself is global: it provably drives every lon-dependent
                // archetype below. Design gap recorded for sdd-verify.
                continue;
            }
            // Half-block shading rotates in color, so compare whole
            // cells (glyph + fg + bg), not just symbols.
            let lane = sprite_lane(*card);
            assert_ne!(
                lane_cells(&before, lane),
                lane_cells(&after, lane),
                "tier {i} sphere lane must rotate after 1600ms of mission time"
            );
        }
    }

    #[test]
    fn reduced_motion_pins_planet_sphere_at_first_phase() {
        // Inverse of `mainmenu_planet_lane_rotates_over_time`: the same
        // time advance must leave every lane byte-identical (and still
        // drawn — a blank lane would trivially pass) when reduced motion
        // pins the sphere at the t=0 rotation phase.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0); // park idle in the gutter, lanes uncovered
        app.reduced_motion = true;

        let draw = |app: &App| {
            let backend = TestBackend::new(120, 40);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|f| render(f, app)).unwrap();
            terminal.backend().buffer().clone()
        };

        let before = draw(&app);
        // 1600ms mirrors the rotation test; under reduced motion (D10) the
        // amount is arbitrary — every advance must leave the spheres pinned
        // at the t=0 phase.
        app.ship.advance(Duration::from_millis(1600));
        let after = draw(&app);

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        for (i, card) in planet_layout(map, 0).iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue; // off-window planet: no sprite lane on screen
            }
            let frozen = rect_symbols(&before, sprite_lane(*card));
            assert!(
                contains_half_block(&frozen),
                "tier {i} frozen sphere must still draw half blocks: '{frozen}'"
            );
            assert_eq!(
                lane_cells(&before, sprite_lane(*card)),
                lane_cells(&after, sprite_lane(*card)),
                "tier {i} sphere lane must stay frozen at the t=0 phase"
            );
        }
    }

    #[test]
    fn reduced_motion_ship_flicker_pinned_to_frame_zero() {
        // +120ms flips ONLY the thruster flicker in the gutter (the spheres
        // are D10-frozen in the reduced render). Under reduced motion the
        // gutter must stay identical; a full-mode companion renders the
        // same delta and MUST flicker, proving the setup exercises the
        // sprite clock (no trivially-green equality).
        let build = |reduced: bool| {
            let mut app = App::new();
            app.user_progress = UserProgress::default();
            app.selected_planet_index = 0;
            app.ship.snap_to(0);
            app.reduced_motion = reduced;
            app
        };
        // The flicker is a flame color change (glyphs stay), so the
        // gutter is compared cell by cell, colors included.
        let gutter_symbols = |app: &App| {
            let map = map_body_area(Rect::new(0, 0, 120, 40));
            lane_cells(&render_buffer(app, 120, 40), ship_gutter(map))
        };

        // Full mode: the thruster flicker visibly changes the gutter.
        let mut full = build(false);
        let before = gutter_symbols(&full);
        full.ship.advance(Duration::from_millis(120));
        let after = gutter_symbols(&full);
        assert_ne!(before, after, "full mode must flicker at +120ms");

        // Reduced mode: same delta, frozen gutter.
        let mut reduced = build(true);
        let pinned_before = gutter_symbols(&reduced);
        reduced.ship.advance(Duration::from_millis(120));
        let pinned_after = gutter_symbols(&reduced);
        assert_eq!(
            pinned_before, pinned_after,
            "reduced motion must pin the ship sprite to frame 0"
        );
    }

    #[test]
    fn reduced_motion_buffers_identical_over_time() {
        // Whole-screen freeze: at t=0 vs t=+2s a full-mode render rotates
        // every sphere (2s is a nonzero fraction of each tier's
        // 2400–8000ms period) and flips the thruster flicker (~16 cycles);
        // reduced motion must render the exact same buffer, proving no
        // ambient animation leaks through anywhere.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);
        app.reduced_motion = true;

        let draw = |app: &App| {
            let backend = TestBackend::new(120, 40);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|f| render(f, app)).unwrap();
            terminal.backend().buffer().clone()
        };

        let before = draw(&app);
        app.ship.advance(Duration::from_secs(2));
        let after = draw(&app);

        assert_eq!(before, after, "buffers must be identical across 2s");
    }

    #[test]
    fn mainmenu_renders_sphere_lane_for_every_tier() {
        // The band window pans with the selection, so driving `selected`
        // through every tier proves each tier's sphere lane renders half-block
        // cells (each tier's own palette + surface archetype).
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        for sel in 0..crate::tui::planet_layout::PLANET_COUNT {
            let mut app = App::new();
            app.user_progress = UserProgress::default();
            app.selected_planet_index = sel;
            let backend = TestBackend::new(120, 40);
            let mut terminal = Terminal::new(backend).unwrap();
            terminal.draw(|f| render(f, &app)).unwrap();
            let buffer = terminal.backend().buffer();

            let card = planet_layout(map, sel)[sel];
            assert!(
                card.width > 0 && card.height > 0,
                "selected tier {sel} must be inside the camera window"
            );
            let lane = rect_symbols(buffer, sprite_lane(card));
            assert!(
                contains_half_block(&lane),
                "tier {sel} sphere lane must render half blocks: '{lane}'"
            );
        }
    }

    #[test]
    fn test_selected_planet_card_shows_marker_and_bold() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);
        let sel_info = info_column(cards[0]);
        assert!(
            sel_info.width > 0,
            "selected card must keep an info column sliver"
        );
        // Batch-A note: the narrow band card ellipsizes the name, so the
        // marker is asserted cell-wise rather than as a full string.
        let marker = buffer
            .cell(ratatui::layout::Position::new(sel_info.x, sel_info.y))
            .expect("selected info column origin must carry the marker cell");
        assert!(
            marker.symbol() == "▶" && marker.style().add_modifier.contains(Modifier::BOLD),
            "selected row's marker/name must be '▶' and BOLD: {:?}",
            marker.style()
        );
        for (i, card) in cards.iter().enumerate().skip(1) {
            if card.width == 0 || card.height == 0 {
                continue; // off-window planet renders nothing
            }
            let symbols = rect_symbols(buffer, info_column(*card));
            assert!(
                !symbols.contains('▶'),
                "unselected card {i} must not carry the marker:\n{symbols}"
            );
        }
    }

    #[test]
    fn test_render_ship_in_lane_during_travel() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        // App::new() loads saved progress; pin the ship at planet 0 so the
        // move below really travels right.
        app.ship = crate::tui::animation::ShipAnimation::new(0);
        app.move_planet_right(); // Traveling toward planet 1, still mid-flight

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);
        // Bounded by the hover rows of planets 0 and 1: no higher than the
        // map top, no lower than the row right above card 1.
        let lane_top = cards[0].y - SHIP_GUTTER_HEIGHT;
        let lane_bottom = cards[1].y;
        // The travelling ship is located by its exclusive cockpit color.
        let ship = ship_cells_at(buffer);
        assert!(!ship.is_empty(), "travelling ship must render its sprite");
        for &(_, y) in &ship {
            assert!(
                y >= lane_top && y < lane_bottom,
                "travelling ship must fly between the hover rows of planets 0 and 1 (y={y})"
            );
        }
        let ship_min_x = ship.iter().map(|&(x, _)| x).min().unwrap_or(0);
        assert!(
            ship_min_x >= map.x,
            "ship cells must stay inside the map body (x >= {}), found min x {ship_min_x}",
            map.x
        );

        // The plume trails behind the ship (opposite the nose) during the
        // whole flight: travelling right, it sits left of the ship.
        let plume = plume_cells_at(buffer);
        assert!(!plume.is_empty(), "plume must be visible during travel");
        for &(px, _) in &plume {
            assert!(
                px < ship_min_x,
                "travelling right, plume x {px} must be left of every ship cell (min {ship_min_x})"
            );
        }

        // Travelling left: the nose flips and the plume trails on the right.
        let mut left = App::new();
        left.user_progress = UserProgress::default();
        left.selected_planet_index = 3;
        left.ship = crate::tui::animation::ShipAnimation::new(3);
        left.move_planet_left();
        let buffer = render_buffer(&left, 120, 40);
        let ship = ship_cells_at(&buffer);
        assert!(!ship.is_empty(), "left-travelling ship must render");
        let ship_max_x = ship.iter().map(|&(x, _)| x).max().unwrap_or(0);
        let plume = plume_cells_at(&buffer);
        assert!(!plume.is_empty(), "plume must be visible travelling left");
        for &(px, _) in &plume {
            assert!(
                px > ship_max_x,
                "travelling left, plume x {px} must be right of every ship cell (max {ship_max_x})"
            );
        }
    }

    #[test]
    fn idle_ship_hovers_over_a_lower_planet() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 1;
        app.ship.snap_to(1);
        assert!(!app.is_docked(), "fixture premise: idle, not docked");

        let buffer = render_buffer(&app, 120, 40);
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let card = planet_layout(map, 1)[1];
        let gutter = ship_gutter(map);
        let rows: Vec<u16> = ship_cells_at(&buffer).iter().map(|&(_, y)| y).collect();
        assert!(!rows.is_empty(), "idle ship must render");
        for &y in &rows {
            assert!(
                (card.y - SHIP_HEIGHT..card.y).contains(&y),
                "ship row {y} must hover right above card 1 (top {})",
                card.y
            );
            assert!(
                !(gutter.y..gutter.y + gutter.height).contains(&y),
                "ship row {y} must not sit in the top gutter"
            );
        }
    }

    #[test]
    fn idle_ship_paints_no_plume() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let buffer = render_buffer(&app, 120, 40);
        assert!(
            !ship_cells_at(&buffer).is_empty(),
            "idle ship must render in full mode"
        );
        assert!(
            plume_cells_at(&buffer).is_empty(),
            "idle ship must not paint the travel plume"
        );
    }

    #[test]
    fn test_planet_at_never_resolves_under_ship() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier4NumbersAndSymbols.index();
        app.ship = crate::tui::animation::ShipAnimation::new(app.selected_planet_index);
        app.confirm_planet();
        // Mid-dock: advance exactly to the cubic-out t where progress() ==
        // 0.5, so the ship's lane x is the midpoint of the ~6-cell dock.
        let half_t = crate::tui::animation::DESCEND.mul_f32(1.0 - (0.5f64).cbrt() as f32);
        app.advance_animation(half_t);

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, app.selected_planet_index);
        let i = app.selected_planet_index;
        // Mid-dock: the ship dips from the flight lane onto card i's top
        // row (the sprite lane's first row). A point on that top row —
        // directly under the docking ship — must still resolve to card i:
        // cards drive hit-testing, the ship sprite never does.
        let lane = sprite_lane(cards[i]);
        let under_ship = ratatui::layout::Position::new(lane.x + lane.width / 2, cards[i].y);
        assert_eq!(
            planet_at(map, under_ship, i),
            Some(i),
            "hit-testing must resolve by card rect, never by the ship sprite"
        );
    }

    #[test]
    fn test_ship_sprite_parks_over_selected_card_full_mode() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        // Real flows always move the ship with the selection; App::new()
        // loads the developer's saved progress, so snap explicitly.
        app.ship.snap_to(app.selected_planet_index);

        // 120x40 is the smallest round size that actually reaches Full mode:
        // the map body is 62% of window width and the derived MIN_FULL_HEIGHT
        // is checked against `chunks[1].height` (window height minus the
        // 6-row header and 3-row footer).
        let buffer = render_buffer(&app, 120, 40);
        let ship = ship_cells_at(&buffer);
        assert!(!ship.is_empty(), "expected ship sprite in Full mode");

        // The horizontal band parks the ship over the selected card's
        // columns (its lerped center), not at an arbitrary map column.
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let card = planet_layout(map, app.selected_planet_index)[app.selected_planet_index];
        for &(x, _) in &ship {
            assert!(
                x >= card.x && x < card.x + PLANET_CARD_WIDTH,
                "ship must park over the selected card ({}..{}), found ship cell at x {x}",
                card.x,
                card.x + PLANET_CARD_WIDTH
            );
        }

        assert!(
            ship_cells_at(&render_buffer(&app, 40, 12)).is_empty(),
            "compact mode must not render the ship sprite"
        );
    }

    #[test]
    fn test_render_dock_visible_before_flip() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        // Real flows always move the ship with the selection (App::new()
        // loads the developer's saved progress); park it on the target so
        // the dock below happens at the selected card, like Enter does.
        app.ship.snap_to(app.selected_planet_index);
        app.confirm_planet();
        // Advance to the cubic-out midpoint of DESCEND: dock_depth == 0.5
        // puts the ship's lane y halfway between flight lane and card top.
        let half_t = crate::tui::animation::DESCEND.mul_f32(1.0 - (0.5f64).cbrt() as f32);
        app.advance_animation(half_t);

        assert_eq!(
            app.current_view,
            CurrentView::MainMenu,
            "the dock itself must never flip the view (only a second Enter opens)"
        );

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        // MainMenu keeps rendering, docking ship included, for the whole
        // descent; the docked state it lands in is the map's to keep.
        let ship = ship_cells_at(buffer);
        assert!(!ship.is_empty(), "docking ship must stay visible pre-flip");
        let rendered = render_to_string(&app, 120, 40);
        assert!(
            rendered.contains('◎'),
            "MainMenu content must render pre-flip:\n{rendered}"
        );

        // The dock is a real vertical move onto the planet's card: the ship's
        // columns stay pinned over the target card's span for the whole
        // descent while its rows dip onto the card's top row.
        let card = planet_layout(
            map_body_area(Rect::new(0, 0, 120, 40)),
            app.selected_planet_index,
        )[app.selected_planet_index];
        for &(x, _) in &ship {
            assert!(
                x >= card.x && x < card.x + card.width,
                "docking ship must stay over the target card ({}..{}), found ship cell at x {x}",
                card.x,
                card.x + card.width
            );
        }
    }

    #[test]
    fn docked_ship_pinned_to_lane_core() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship = crate::tui::animation::ShipAnimation::new(0);
        app.confirm_planet();
        app.finish_ship_animation();
        assert!(app.is_docked());

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let card = planet_layout(map, app.selected_planet_index)[app.selected_planet_index];
        let gutter = ship_gutter(map);
        let gutter_core_y = gutter.y + gutter.height / 2;

        // Rows carrying the ship's cockpit color (exclusive to the ship
        // sprite; sphere palettes never use it).
        let ship_rows: Vec<u16> = ship_cells_at(buffer).iter().map(|&(_, y)| y).collect();
        assert!(!ship_rows.is_empty(), "docked ship must render its sprite");

        // D9: the docked ship stays pinned into the target card's sprite
        // lane (its marker row is the card's top row), instead of popping
        // back out to the gutter's core row the way an idle ship would.
        assert!(
            ship_rows.contains(&card.y),
            "docked ship's marker row must be the card's top row {}, found {ship_rows:?}",
            card.y
        );
        assert!(
            !ship_rows.contains(&gutter_core_y),
            "docked ship must not sit in the gutter core row {gutter_core_y}"
        );
    }

    #[test]
    fn docked_planet_lane_keeps_painting_the_sphere() {
        // The legacy docked sprite breathed at a slower frame period (D5);
        // the ray-cast sphere replaces that mechanism with each tier's
        // fixed config rotation period. What must survive docking is the
        // sphere itself: the selected card's lane keeps painting half
        // blocks underneath the docked ship (the ship's 3-row sprite at
        // most covers rows card.y-2..=card.y+1, so lane rows from y+2
        // down are always ship-free).
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship = crate::tui::animation::ShipAnimation::new(0);
        app.confirm_planet();
        app.finish_ship_animation();
        assert!(app.is_docked());

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let card = planet_layout(map, app.selected_planet_index)[app.selected_planet_index];
        let lane = sprite_lane(card);
        assert_eq!(lane.height, 7, "docked card keeps the tall sphere lane");
        let below_ship = rect_symbols(
            buffer,
            Rect::new(lane.x, lane.y + 2, lane.width, lane.height - 2),
        );
        assert!(
            contains_half_block(&below_ship),
            "docked planet must keep painting its sphere below the ship: '{below_ship}'"
        );
    }

    #[test]
    fn test_80x24_terminal_renders_full_mode() {
        // 80x24 is a very common default terminal size; with the Full-mode
        // threshold (46x6 on the map body), it must render the horizontal
        // band — ship sprite in the top lane plus planet sphere lanes —
        // not the cramped Compact layout.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let rendered = render_to_string(&app, 80, 24);

        assert!(
            !ship_cells_at(&render_buffer(&app, 80, 24)).is_empty(),
            "expected ship sprite in:\n{rendered}"
        );
        assert!(
            rendered.contains('◎'),
            "expected current-planet status glyph in:\n{rendered}"
        );

        // Planet lanes: each visible card's lane paints ray-cast sphere
        // half blocks (80×24 fits ~3 cards).
        let backend = TestBackend::new(80, 24);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let map = map_body_area(Rect::new(0, 0, 80, 24));
        for (i, card) in planet_layout(map, 0).iter().enumerate() {
            if card.width == 0 || card.height == 0 {
                continue;
            }
            let lane = rect_symbols(buffer, sprite_lane(*card));
            assert!(
                contains_half_block(&lane),
                "80x24 card {i} lane must paint half-block sphere cells: '{lane}'"
            );
        }
    }

    #[test]
    fn observatory_glyphs_stay_out_of_map_and_summary_renders() {
        // Dock-only invariant (approval guard): the observatory's ring,
        // moon, and HUD glyphs may never leak into map-only or summary
        // renders. Green before AND after the observatory view wiring,
        // so the wiring can never silently regress it.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let map = render_to_string(&app, 100, 24);
        assert!(!map.contains('≡'), "ring glyphs must stay dock-only");
        assert!(!map.contains('☾'), "moon glyphs must stay dock-only");
        assert!(
            !map.contains("OBSERVATORIO"),
            "HUD labels must stay dock-only"
        );

        app.start_practice(Curriculum::all_lessons()[0].clone());
        app.current_view = CurrentView::Summary;
        let summary = render_to_string(&app, 100, 24);
        assert!(!summary.contains('≡'), "ring glyphs must stay dock-only");
        assert!(!summary.contains('☾'), "moon glyphs must stay dock-only");
        assert!(
            !summary.contains("OBSERVATORIO"),
            "HUD labels must stay dock-only"
        );
    }

    #[test]
    fn observatory_view_renders_the_dock_frame() {
        // Full wiring: an App parked on CurrentView::Observatory must
        // render the docked planet — rings, moon, and HUD — through the
        // shared render() dispatch.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.current_view = CurrentView::Observatory;

        let rendered = render_to_string(&app, 100, 24);

        assert!(rendered.contains('≡'), "dock frame must show ring glyphs");
        assert!(rendered.contains('☾'), "dock frame must show the moon");
        assert!(
            rendered.contains("OBSERVATORIO"),
            "dock frame must show the HUD title"
        );
        // Telemetry reflects the selected planet: tier 1 CIMIENTOS.
        assert!(
            rendered.contains("CIMIENTOS"),
            "HUD must name the selected planet"
        );
    }

    /// An app docked on tier 1 and opened into the observatory through
    /// the public flow (confirm → dock → confirm), with `reduced_motion`
    /// set explicitly.
    fn observatory_app(reduced_motion: bool) -> App {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.reduced_motion = reduced_motion;
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship.snap_to(app.selected_planet_index);
        app.confirm_planet();
        app.finish_ship_animation();
        app.confirm_planet();
        assert_eq!(app.current_view, CurrentView::Observatory);
        app
    }

    #[test]
    fn observatory_shows_the_orbiting_ship() {
        let app = observatory_app(false);
        let buffer = render_buffer(&app, 120, 40);
        assert!(
            !ship_cells_at(&buffer).is_empty(),
            "the observatory must paint the orbiting ship"
        );
    }

    #[test]
    fn observatory_shows_no_ship_under_reduced_motion() {
        let app = observatory_app(true);
        let buffer = render_buffer(&app, 120, 40);
        assert!(
            ship_cells_at(&buffer).is_empty(),
            "reduced motion keeps the frozen observatory without a ship"
        );
    }

    #[test]
    fn finished_session_relights_passed_tier_card_conquered() {
        // Integration (three-step flow + status-as-lighting): pass a
        // lesson through the real engine, return to the galaxy map, and
        // the passed tier's card must render Conquered lighting — more
        // sphere light than its pre-session Current look, and
        // strictly brighter than any still-Unexplored tier's night card.
        let mut app = App::new();
        // Conquered needs every Tier1 lesson passed: pre-pass all but the
        // first one (persisted, since the session result is recorded on top
        // of the stored progress), so passing the first lesson completes it.
        let mut progress = UserProgress::default();
        for lesson in Curriculum::lessons_for_tier(Tier::Tier1Foundation)
            .iter()
            .skip(1)
        {
            progress.completed_lessons.insert(
                lesson.id.clone(),
                crate::core::model::BestScore {
                    cpm: 100.0,
                    accuracy: 100.0,
                    completed_at: 0,
                    passed: true,
                },
            );
        }
        app.repository.save(&progress).expect("seed progress");
        app.user_progress = progress;
        app.selected_planet_index = Tier::Tier1Foundation.index();
        app.ship.snap_to(app.selected_planet_index);
        assert_eq!(
            Curriculum::all_tier_progress(&app.user_progress)[0].status,
            PlanetStatus::Current,
            "fixture premise: Tier1 starts as the Current destination"
        );

        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let tier1_lane = sprite_lane(planet_layout(map, app.selected_planet_index)[0]);
        let tier3_lane = sprite_lane(planet_layout(map, app.selected_planet_index)[2]);

        let backend = TestBackend::new(120, 40);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let bright_before = lane_light(terminal.backend().buffer(), tier1_lane, 0);
        assert!(
            bright_before > 0.0,
            "fixture premise: the Current dawn crescent must already show some light ({bright_before})"
        );

        // Pass Tier1's first lesson through the real flow: three-step
        // Enter into the lessons, then a flawless run through the engine.
        open_lessons_via_three_step_enter(&mut app);
        let lesson = app
            .selected_lesson()
            .expect("a lesson must be selected")
            .clone();
        assert_eq!(
            lesson.id,
            Curriculum::lessons_for_tier(Tier::Tier1Foundation)[0].id,
            "fixture premise: the pass must be the one that completes Tier1"
        );
        app.start_practice(lesson);
        let text = app.current_engine.as_ref().unwrap().lesson.text.clone();
        for ch in text.chars() {
            app.handle_key_input(ch);
        }
        assert!(
            app.last_session_passed,
            "fixture premise: the flawless run must pass"
        );
        app.return_from_session(); // Summary -> PlanetLessons (lesson row)
        app.leave_planet_lessons(); // -> MainMenu: the map return

        assert_eq!(
            Curriculum::all_tier_progress(&app.user_progress)[0].status,
            PlanetStatus::Conquered,
            "passing the lesson must conquer Tier1 in the derived statuses"
        );

        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        let bright_after = lane_light(buffer, tier1_lane, 0);
        let tier3_bright = lane_light(buffer, tier3_lane, 2);

        assert!(
            bright_after > bright_before,
            "the Conquered relight must add light to the passed card (before {bright_before}, after {bright_after})"
        );
        assert!(
            bright_after > tier3_bright,
            "the conquered card must out-shine a still-Unexplored night card ({bright_after} vs {tier3_bright})"
        );
        assert!(
            contains_half_block(&rect_symbols(buffer, tier1_lane)),
            "the relit card must keep painting its sphere"
        );
    }

    #[test]
    fn test_full_mode_card_shows_progress_cpm_and_badge() {
        // D8 stacked anatomy: the card-wide info lines below the sprite
        // lane restore the per-tier text — status badge and progress·meta
        // — alongside the status glyphs across the visible window.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let rendered = render_to_string(&app, 120, 40);

        assert!(
            rendered.contains('◎'),
            "expected current-tier glyph in:\n{rendered}"
        );
        assert!(
            rendered.contains('○'),
            "expected unexplored glyph in:\n{rendered}"
        );
        assert!(
            rendered.contains("SIN EXPLORAR"),
            "expected unexplored badge text (fits the 14-col card) in:\n{rendered}"
        );
        assert!(
            rendered.contains("sectores"),
            "expected progress·meta line in:\n{rendered}"
        );
        assert!(
            rendered.contains('/'),
            "expected progress digits in:\n{rendered}"
        );
    }

    #[test]
    fn test_100x34_shows_cimientos_and_sin_explorar_badges() {
        // Deterministic progress: Tier1 unlocked, nothing completed yet, so
        // the galaxy map always shows the current destination and every
        // other planet as unexplored regardless of the player's real saved
        // progress file. The D8 card-wide info lines carry the badge text.
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let rendered = render_to_string(&app, 100, 34);

        assert!(
            rendered.contains('◎'),
            "expected current-planet glyph in:\n{rendered}"
        );
        assert!(
            rendered.contains("SIN EXPLORAR"),
            "expected unexplored badge text in:\n{rendered}"
        );
    }

    #[test]
    fn test_40x12_compact_shows_7_columns_no_sprite_no_panic() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let rendered = render_to_string(&app, 40, 12);

        // Compact = seven equal one-row columns; each shows at least its
        // status glyph (names clip to the column width).
        let map = map_body_area(Rect::new(0, 0, 40, 12));
        let progresses = Curriculum::all_tier_progress(&app.user_progress);
        let backend = TestBackend::new(40, 12);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| render(f, &app)).unwrap();
        let buffer = terminal.backend().buffer();
        for (i, card) in planet_layout(map, app.selected_planet_index)
            .iter()
            .enumerate()
        {
            let (glyph, _, _) = planet_style(progresses[i].status);
            let symbols = rect_symbols(buffer, *card);
            assert!(
                symbols.contains(glyph),
                "compact column {i} must show status glyph '{glyph}': '{symbols}'"
            );
        }
        assert!(
            !rendered.contains('▲'),
            "compact mode must not render the ship sprite:\n{rendered}"
        );
        assert!(
            !rendered.contains('█'),
            "compact mode must not render the ship sprite:\n{rendered}"
        );
        assert!(
            ship_cells_at(buffer).is_empty(),
            "compact mode must not paint any ship cell"
        );
    }

    #[test]
    fn main_menu_draws_route_between_planets() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let buffer = render_buffer(&app, 120, 40);
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);
        let in_card = |x: u16, y: u16| {
            cards
                .iter()
                .any(|c| c.width > 0 && c.height > 0 && c.contains(Position::new(x, y)))
        };

        let mut route_cells = 0;
        for y in map.y..map.y + map.height {
            for x in map.x..map.x + map.width {
                if let Some(cell) = buffer.cell(Position::new(x, y))
                    && cell.symbol() == "·"
                    && cell.fg == Theme::MUTED
                    && !in_card(x, y)
                {
                    route_cells += 1;
                }
            }
        }
        assert!(
            route_cells >= 3,
            "expected at least 3 route dots outside the cards, got {route_cells}"
        );

        let gutter = ship_gutter(map);
        for from in 0..PLANET_COUNT - 1 {
            for sample in 1..ROUTE_SAMPLES {
                if let Some((x, y)) = route_point(gutter, &cards, from, sample) {
                    assert!(
                        !in_card(x, y),
                        "route cell ({x}, {y}) of segment {from} lies inside a card"
                    );
                }
            }
        }
    }

    /// True when `card` is an on-screen planet card (not a zero rect).
    fn visible(card: &Rect) -> bool {
        card.width > 0 && card.height > 0
    }

    /// Positions inside `map` whose symbol is a starfield glyph.
    fn star_cells(buffer: &ratatui::buffer::Buffer, map: Rect) -> Vec<(u16, u16, String)> {
        (map.y..map.y + map.height)
            .flat_map(|y| (map.x..map.x + map.width).map(move |x| (x, y)))
            .filter_map(|(x, y)| {
                let symbol = buffer.cell(Position::new(x, y))?.symbol().to_string();
                matches!(symbol.as_str(), "." | "+" | "✦").then_some((x, y, symbol))
            })
            .collect()
    }

    #[test]
    fn main_menu_paints_ambient_outside_planet_cards() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let buffer = render_buffer(&app, 120, 40);
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);

        let stars = star_cells(&buffer, map);
        assert!(
            stars.len() >= 10,
            "expected at least 10 stars in the map body, got {}",
            stars.len()
        );
        for (x, y, glyph) in &stars {
            assert!(
                !cards
                    .iter()
                    .any(|c| visible(c) && c.contains(Position::new(*x, *y))),
                "star {glyph:?} at ({x}, {y}) lies inside a planet card"
            );
        }

        assert!(visible(&cards[2]), "fixture premise: card 2 on screen");
        let rect = crate::tui::ambient::landmark_rect(map, cards[2])
            .expect("room for the black hole below card 2");
        let top = rect_symbols(&buffer, Rect::new(rect.x, rect.y, rect.width, 1));
        assert!(
            top.contains("▄▄▄▄▄"),
            "black hole top row must render below card 2: {top:?}"
        );
    }

    #[test]
    fn ambient_keeps_cards_and_route_intact() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);

        let buffer = render_buffer(&app, 120, 40);
        let map = map_body_area(Rect::new(0, 0, 120, 40));
        let cards = planet_layout(map, 0);
        let gutter = ship_gutter(map);

        let mut dots = 0;
        for from in 0..PLANET_COUNT - 1 {
            for sample in 1..ROUTE_SAMPLES {
                if let Some((x, y)) = route_point(gutter, &cards, from, sample)
                    && buffer
                        .cell(Position::new(x, y))
                        .is_some_and(|c| c.symbol() == "·")
                {
                    dots += 1;
                }
            }
        }
        assert!(dots >= 3, "route dots must survive the ambient, got {dots}");

        let progresses = Curriculum::all_tier_progress(&app.user_progress);
        for (i, card) in cards.iter().enumerate() {
            if !visible(card) {
                continue;
            }
            let info = rect_symbols(&buffer, info_column(*card));
            let name = progresses[i].tier.planet_name();
            assert!(
                info.contains(name),
                "card {i} info rows must still show {name:?}: {info:?}"
            );
        }
    }

    #[test]
    fn reduced_motion_freezes_the_starfield() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;
        app.ship.snap_to(0);
        app.reduced_motion = true;
        let map = map_body_area(Rect::new(0, 0, 120, 40));

        let before = star_cells(&render_buffer(&app, 120, 40), map);
        app.ship.advance(Duration::from_millis(2800));
        let after = star_cells(&render_buffer(&app, 120, 40), map);

        assert!(!before.is_empty(), "fixture premise: stars render");
        assert_eq!(before, after, "reduced motion must freeze the starfield");
    }

    #[test]
    fn compact_map_paints_no_ambient() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        let buffer = render_buffer(&app, 40, 12);
        assert!(
            !buffer
                .content()
                .iter()
                .any(|c| c.fg == Color::Rgb(70, 82, 104)),
            "compact mode must not paint dim stars"
        );
    }

    #[test]
    fn compact_map_draws_no_route() {
        let map = map_body_area(Rect::new(0, 0, 40, 12));
        assert_eq!(map_mode(map), MapMode::Compact, "fixture premise");
        let cards = planet_layout(map, 0);
        let gutter = ship_gutter(map);
        for from in 0..PLANET_COUNT - 1 {
            for sample in 1..ROUTE_SAMPLES {
                assert_eq!(
                    route_point(gutter, &cards, from, sample),
                    None,
                    "compact segment {from} sample {sample}"
                );
            }
        }
    }

    #[test]
    fn test_1x1_area_does_not_panic() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = 0;

        // Must not panic; the assertion below is a secondary sanity check.
        let rendered = render_to_string(&app, 1, 1);
        assert_eq!(rendered.chars().count(), 1);
    }

    #[test]
    fn test_status_badges_match_precedence_for_each_glyph() {
        assert_eq!(
            planet_style(PlanetStatus::Conquered),
            ("◉", Theme::SUCCESS, "CONQUISTADO")
        );
        assert_eq!(
            planet_style(PlanetStatus::Current),
            ("◎", Theme::PRIMARY, "DESTINO ACTUAL")
        );
        assert_eq!(
            planet_style(PlanetStatus::InProgress),
            ("◍", Theme::ACCENT, "EN CURSO")
        );
        assert_eq!(
            planet_style(PlanetStatus::Unexplored),
            ("○", Theme::MUTED, "SIN EXPLORAR")
        );
    }

    #[test]
    fn test_map_body_area_matches_render_main_menu_body_left_chunk() {
        // Approval test: reproduces the pre-extraction inline Layout math so
        // `map_body_area` is proven equivalent, not just plausible.
        let area = Rect::new(0, 0, 120, 40);
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(7),
                Constraint::Min(12),
                Constraint::Length(3),
            ])
            .split(area);
        let body_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
            .split(chunks[1]);

        assert_eq!(map_body_area(area), body_chunks[0]);
    }

    #[test]
    fn test_lesson_list_area_matches_map_body_area() {
        // `render_planet_lessons` uses the identical outer chunking as the
        // galaxy map, so the list block occupies the same left-panel rect.
        let area = Rect::new(0, 0, 100, 34);
        assert_eq!(lesson_list_area(area), map_body_area(area));
    }

    /// Three-step Enter through the public API (D2): confirm starts the
    /// descend, finish docks it, the second confirm opens the
    /// observatory, and the observatory's Enter opens the lessons.
    /// Leaves the app in PlanetLessons — replaces the old two-step
    /// setup idiom.
    fn open_lessons_via_three_step_enter(app: &mut App) {
        app.confirm_planet();
        app.finish_ship_animation();
        app.confirm_planet();
        assert_eq!(app.current_view, CurrentView::Observatory);
        app.open_planet_lessons();
        assert_eq!(app.current_view, CurrentView::PlanetLessons);
    }

    #[test]
    fn test_planet_lessons_view_lists_only_selected_tier() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        open_lessons_via_three_step_enter(&mut app);

        let tier1_title = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier1Foundation)
            .expect("fixture needs a Tier1 lesson")
            .title;
        let tier2_title = app
            .available_lessons()
            .into_iter()
            .find(|l| l.tier == Tier::Tier2FullAlphabet)
            .expect("fixture needs a Tier2 lesson")
            .title;

        let rendered = render_to_string(&app, 100, 34);

        assert!(
            rendered.contains(&tier1_title),
            "expected Tier1 lesson '{tier1_title}' in:\n{rendered}"
        );
        assert!(
            rendered.contains(Tier::Tier1Foundation.planet_name()),
            "expected Tier1 planet name in:\n{rendered}"
        );
        assert!(
            !rendered.contains(&tier2_title),
            "must not list Tier2 lesson '{tier2_title}' while on Tier1:\n{rendered}"
        );
    }

    #[test]
    fn test_planet_lessons_view_1x1_no_panic() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        open_lessons_via_three_step_enter(&mut app);

        let rendered = render_to_string(&app, 1, 1);
        assert_eq!(rendered.chars().count(), 1);
    }

    #[test]
    fn test_planet_lessons_view_shows_section_header() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.selected_planet_index = Tier::Tier1Foundation.index();
        open_lessons_via_three_step_enter(&mut app);

        let section_title = Curriculum::all_sections()
            .into_iter()
            .find(|s| s.tier == Tier::Tier1Foundation)
            .expect("fixture needs a Tier1 section")
            .title;

        let rendered = render_to_string(&app, 100, 34);

        assert!(
            rendered.contains(&section_title),
            "expected section header '{section_title}' in:\n{rendered}"
        );
    }

    /// Builds a minimal, arbitrary [`SessionRecord`] for `CurrentView::History`
    /// rendering tests. Mirrors the fixture pattern already used in
    /// `storage::repository` and `core::model`'s own test modules.
    fn make_session_record(kind: SessionKind, completed_at: u64) -> SessionRecord {
        SessionRecord {
            completed_at,
            duration_secs: 42,
            summary: SessionSummary {
                cpm: 180.0,
                raw_wpm: 36.0,
                net_wpm: 34.0,
                accuracy: 96.5,
                consistency: 90.0,
                total_keystrokes: 120,
                correct_keystrokes: 116,
                error_count: 4,
            },
            kind,
        }
    }

    #[test]
    fn test_history_view_empty_renders_without_panic() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.current_view = CurrentView::History;

        // Must not panic; the assertion below is a secondary sanity check
        // that something was actually drawn (an empty-state message).
        let rendered = render_to_string(&app, 100, 30);
        assert!(!rendered.trim().is_empty());
    }

    #[test]
    fn test_history_view_mixed_kind_shows_both_kinds_and_excludes_out_of_scope_content() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.user_progress.sessions.push(make_session_record(
            SessionKind::Lesson {
                lesson_id: "t1-l1".to_string(),
                tier: Tier::Tier1Foundation,
                passed: true,
            },
            1_700_000_000,
        ));
        app.user_progress.sessions.push(make_session_record(
            SessionKind::Dictation {
                avg_reaction_time_ms: 300.0,
                min_reaction_time_ms: 150.0,
                max_reaction_time_ms: 500.0,
                total_words: 5,
                completed_words: 5,
            },
            1_700_000_100,
        ));
        app.current_view = CurrentView::History;

        let rendered = render_to_string(&app, 120, 30);

        assert!(
            rendered.contains("LECCIÓN"),
            "expected a Lesson-kind entry in:\n{rendered}"
        );
        assert!(
            rendered.contains("DICTADO"),
            "expected a legacy Dictation-kind entry in:\n{rendered}"
        );

        // Spec rev 2's three negative scenarios (history-view content scope):
        // no confusion/substitution matrix, no per-finger latency breakdown,
        // no net-WPM figure, no export/import control. This data is stored
        // (SessionSummary::net_wpm, SessionBucket, etc.) but never surfaced
        // by this view.
        let lower = rendered.to_lowercase();
        assert!(
            !lower.contains("confus"),
            "must not render a confusion matrix:\n{rendered}"
        );
        assert!(
            !lower.contains("sustituci"),
            "must not render a substitution matrix:\n{rendered}"
        );
        assert!(
            !lower.contains("matriz"),
            "must not render any matrix widget:\n{rendered}"
        );
        assert!(
            !lower.contains("dedo"),
            "must not render a per-finger latency breakdown:\n{rendered}"
        );
        assert!(
            !lower.contains("wpm neto"),
            "must not render a net-WPM figure:\n{rendered}"
        );
        assert!(
            !lower.contains("exportar"),
            "must not render an export control:\n{rendered}"
        );
        assert!(
            !lower.contains("importar"),
            "must not render an import control:\n{rendered}"
        );
    }

    #[test]
    fn test_stats_view_footer_offers_weak_words_drill() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.current_view = CurrentView::Stats;

        let rendered = render_to_string(&app, 120, 40);

        assert!(
            rendered.contains("Iniciar Drill: Palabras Débiles"),
            "expected the weak-words drill action in:\n{rendered}"
        );
        assert!(
            !rendered.contains("Teclas Débiles"),
            "the drill is word-based now, not key-based:\n{rendered}"
        );
    }

    #[test]
    fn test_history_view_drill_entry_mentions_weak_words() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.user_progress
            .sessions
            .push(make_session_record(SessionKind::Drill, 1_700_000_000));
        app.current_view = CurrentView::History;

        let rendered = render_to_string(&app, 120, 30);

        assert!(
            rendered.contains("Práctica de palabras débiles"),
            "expected the word-based drill label in:\n{rendered}"
        );
        assert!(
            !rendered.contains("teclas débiles"),
            "the drill is word-based now, not key-based:\n{rendered}"
        );
    }

    /// Stats-view fixture: tier 3, one drill session at 182 CPM / 94.8%,
    /// a weak 'ñ' (11.2% error) and a strong 'e' (1.4% error).
    fn stats_fixture_app() -> App {
        use crate::core::model::KeyStat;
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.user_progress.unlocked_tier = Tier::Tier3SpanishOrthography;
        let mut record = make_session_record(SessionKind::Drill, 1_700_000_000);
        record.summary.cpm = 182.0;
        record.summary.accuracy = 94.8;
        app.user_progress.sessions.push(record);
        app.user_progress.key_stats.insert(
            'ñ',
            KeyStat {
                attempts: 214,
                errors: 24,
                total_latency_ms: 88_168,
            },
        );
        app.user_progress.key_stats.insert(
            'e',
            KeyStat {
                attempts: 1000,
                errors: 14,
                total_latency_ms: 150_000,
            },
        );
        app.current_view = CurrentView::Stats;
        app
    }

    #[test]
    fn test_stats_summary_shows_latest_session_and_gate() {
        let app = stats_fixture_app();
        let rendered = render_to_string(&app, 120, 40);
        for expected in ["182", "94.8%", "✓ velocidad 182/175", "✗ precisión 94.8/96"] {
            assert!(
                rendered.contains(expected),
                "expected {expected:?} in:\n{rendered}"
            );
        }
    }

    #[test]
    fn test_stats_recommendation_names_accuracy_and_weak_key() {
        let app = stats_fixture_app();
        let rendered = render_to_string(&app, 120, 40);
        assert!(rendered.contains("Te frena la precisión"), "{rendered}");
        assert!(rendered.contains("Practicá: ñ"), "{rendered}");
    }

    #[test]
    fn test_stats_keyboard_tab_shows_heatmap_markers() {
        let app = stats_fixture_app();
        let rendered = render_to_string(&app, 120, 40);
        assert!(rendered.contains("╭─────╮"), "keys must be closed boxes:\n{rendered}");
        assert!(rendered.contains("│  ñ  │"), "{rendered}");
        assert!(rendered.contains("│11.2 │"), "{rendered}");
        assert!(rendered.contains("│ 1.4 │"), "{rendered}");
        assert!(!rendered.contains("✗11.2"), "no ✗ glyph on keys:\n{rendered}");
    }

    #[test]
    fn test_stats_keyboard_rows_are_staggered_like_a_real_keyboard() {
        let app = stats_fixture_app();
        let buffer = render_buffer(&app, 120, 40);
        let col_of = |needle: &str| {
            (0..40u16).find_map(|y| {
                let row = rect_symbols(&buffer, Rect::new(0, y, 120, 1));
                row.find(needle).map(|byte| row[..byte].chars().count())
            })
        };
        let q = col_of("│  q  │").expect("q key");
        let a = col_of("│  a  │").expect("a key");
        let z = col_of("│  z  │").expect("z key");
        assert_eq!(a - q, 2, "home row offset");
        assert_eq!(z - q, 5, "bottom row offset");
        let p = col_of("│  p  │").expect("p key");
        let accent = col_of("│  á  │").expect("accent group");
        assert!(accent > p, "accented vowels sit in a group to the right");
    }

    #[test]
    fn test_stats_keyboard_compact_on_short_terminal() {
        let app = stats_fixture_app();
        let rendered = render_to_string(&app, 80, 24);
        assert!(rendered.contains("11.2"), "{rendered}");
        assert!(rendered.contains("sin datos"), "legend must fit at 80x24:\n{rendered}");
    }

    #[test]
    fn test_stats_table_and_evolution_tabs_render_their_panels() {
        use crate::tui::app::StatsTab;
        let mut app = stats_fixture_app();
        app.select_stats_tab(StatsTab::Table);
        let rendered = render_to_string(&app, 120, 40);
        assert!(rendered.contains("Latencia Med."), "{rendered}");

        app.select_stats_tab(StatsTab::Evolution);
        let rendered = render_to_string(&app, 120, 40);
        assert!(rendered.contains("Velocidad (CPM)"), "{rendered}");
    }

    #[test]
    fn test_stats_empty_progress_shows_empty_state_and_tabs() {
        let mut app = App::new();
        app.user_progress = UserProgress::default();
        app.current_view = CurrentView::Stats;
        let rendered = render_to_string(&app, 120, 40);
        assert!(rendered.contains("Aún no hay datos de vuelo"), "{rendered}");
        assert!(rendered.contains("[1] Teclado"), "{rendered}");
    }

    #[test]
    fn test_stats_renders_at_80x24_with_footer() {
        use crate::tui::app::StatsTab;
        let mut app = stats_fixture_app();
        for tab in [StatsTab::Keyboard, StatsTab::Evolution, StatsTab::Table] {
            app.select_stats_tab(tab);
            let rendered = render_to_string(&app, 80, 24);
            assert!(rendered.contains("Volver al Comando Central"), "{rendered}");
        }
    }
}
