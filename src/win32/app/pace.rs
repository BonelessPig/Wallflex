//! How much to do: the pace of the animations, the memory budget, resting
//! while nothing can be seen, and staying out of a game's way.

use super::{
    CONTROLLER, FLOW_TIMER, FRAME_TIMER, GAME_AFTER, GLIDE_MS, Governor, HWND,
    Instant, KillTimer, Level, MEMORY_BUDGET, Ordering, SENSOR_TIMER,
    SLEEP_AFTER, STATE, SetTimer, Sleep, State, Surface, VISUALIZER_TIMER,
    WAKE_CHECK_MS, WAKE_TIMER, apply_audio_settings, check_sound, cover,
    fetch_wanted_images, log, on_sensor_tick, rebuild, set_audio,
    set_mouse_hook, usage,
};

/// The performance level now.
pub(super) fn current_level() -> Level {
    STATE.with(|state| {
        state
            .try_borrow()
            .ok()
            .map_or(Level::Normal, |s| current_level_of(s.governor.as_ref()))
    })
}

/// `governor`'s level, or Normal before it exists.
pub(super) fn current_level_of(governor: Option<&Governor>) -> Level {
    governor.map_or(Level::Normal, Governor::level)
}

/// The config's performance mode changed: switches the governor.
pub(super) fn apply_performance_settings() {
    let controller = CONTROLLER.load(Ordering::Acquire);
    let changed = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        let mode = state.settings.performance;
        state.governor.as_mut()?.set_mode(mode)
    });
    if let Some(level) = changed {
        let hwnd = HWND(std::ptr::with_exposed_provenance_mut(controller));
        log!("performance: {}", level.name());
        apply_level(hwnd, level);
    }
}

/// Once a second: lets the governor step the level up or down for the
/// PC's CPU and RAM use.
pub(super) fn check_pace(hwnd: HWND) {
    let changed = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        let own = state.cpu_meter.sample();
        let cpu = state.dashboard.cpu_total();
        let ram = state.dashboard.ram_percent();
        let level = state.governor.as_mut()?.tick(cpu, ram)?;
        Some((level, cpu, ram, own))
    });
    if let Some((level, cpu, ram, own)) = changed {
        log!(
            "performance: now {} (CPU {:.0}%, RAM {:.0}%, Wallflex {own:.2}%)",
            level.name(),
            cpu.unwrap_or(0.0),
            ram.unwrap_or(0.0)
        );
        apply_level(hwnd, level);
    }
}

/// Puts `level` into effect: glide length, sensor rate, and the rate of
/// any frames already running.
pub(super) fn apply_level(hwnd: HWND, level: Level) {
    let (frames, visualizer) = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return (false, false);
        };
        state.dashboard.set_pace(level.pace());
        (state.dashboard.is_moving(), state.visualizer_running)
    });
    // SAFETY: our own window and timers; resetting a timer replaces its
    // interval. Failures only leave the old rate in place.
    unsafe {
        let _ = SetTimer(Some(hwnd), SENSOR_TIMER, level.sensor_ms(), None);
        if frames {
            let _ = SetTimer(Some(hwnd), FRAME_TIMER, GLIDE_MS, None);
        }
        if visualizer {
            let _ = SetTimer(
                Some(hwnd),
                VISUALIZER_TIMER,
                level.visualizer_ms(),
                None,
            );
        }
    }
}

/// Every few seconds: if Wallflex is over its memory budget, drops the
/// downloaded pictures and hands unused memory back to Windows.
pub(super) fn check_memory() {
    let Some(private) = usage::private_bytes() else {
        return;
    };
    if private <= MEMORY_BUDGET {
        return;
    }
    log!(
        "memory: {} MB is over the budget; freeing pictures",
        private / (1024 * 1024)
    );
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.dashboard.clear_images();
        }
    });
    usage::trim_working_set();
}

/// Every so often, and whenever a window comes to the front, is moved or
/// is minimised: stops drawing the widgets other windows cover, draws the
/// ones that can be seen again, and gives way to a game. While no widget
/// can be seen, Wallflex sleeps.
pub(super) fn check_cover(hwnd: HWND) {
    check_game(hwnd);
    let (sleep, wake) = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return (false, false);
        };
        let State {
            surfaces,
            dashboard,
            players,
            ..
        } = &mut *state;
        for surface in surfaces.iter_mut().filter(|s| s.has_widgets()) {
            surface.hide_covered(dashboard, cover::is_covered);
        }
        for player in players {
            let hidden = cover::is_covered(player.area());
            player.set_hidden(hidden);
        }
        let mut shown = surfaces.iter().filter(|s| s.has_widgets()).peekable();
        let hidden = shown.peek().is_some() && shown.all(Surface::all_hidden);
        if !hidden {
            state.quiet.hidden_since = None;
        } else if state.quiet.hidden_since.is_none() {
            state.quiet.hidden_since = Some(Instant::now());
        }
        // Not at once, as windows come and go.
        let since = state.quiet.hidden_since.map(|since| since.elapsed());
        let long = since.is_some_and(|since| since >= SLEEP_AFTER);
        let asleep = state.sleep == Sleep::Asleep;
        let sleep = hidden && (long || state.quiet.game);
        (sleep && !asleep, !hidden && asleep)
    });
    if sleep {
        fall_asleep(hwnd);
    } else if wake {
        wake_up(hwnd);
    }
    check_sound(hwnd);
    check_flow(hwnd);
}

/// Starts or stops the lava lamps' frames: they flow while one that's on
/// can be seen, unless a game is being played or the level is Light.
pub(super) fn check_flow(hwnd: HWND) {
    let change = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        let every = current_level_of(state.governor.as_ref()).flow_ms();
        let awake = state.sleep == Sleep::Awake && !state.quiet.game;
        let mut surfaces = state.surfaces.iter();
        let seen = surfaces.any(|s| s.shows_flow(&state.dashboard));
        let every = every.filter(|_| awake && seen);
        if every.is_some() == state.flow_frame.is_some() {
            return None;
        }
        state.flow_frame = every.map(|_| Instant::now());
        Some(every)
    });
    // SAFETY: our own window and timer; no callback, so WM_TIMER is
    // posted. If it can't start the lava keeps still, and stopping only
    // fails if it was already gone.
    unsafe {
        match change {
            Some(Some(every)) => {
                let _ = SetTimer(Some(hwnd), FLOW_TIMER, every, None);
            }
            Some(None) => {
                let _ = KillTimer(Some(hwnd), FLOW_TIMER);
            }
            None => {}
        }
    }
}

/// One frame of the lava lamps.
pub(super) fn on_flow_frame(hwnd: HWND) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let Some(last) = state.flow_frame else {
            return;
        };
        let now = Instant::now();
        state.flow_frame = Some(now);
        state.dashboard.props.flow(now.duration_since(last));
        for surface in &state.surfaces {
            surface.invalidate_flow(&state.dashboard);
        }
    });
    // The last one may have been switched off.
    check_flow(hwnd);
}

/// Notes whether a game fills the screen, and gives way to it: as light
/// as it gets, no visualizer, and no mouse hook, which every move of the
/// mouse goes through.
pub(super) fn check_game(hwnd: HWND) {
    let playing = cover::is_game_in_front();
    let changed = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        if !playing {
            state.quiet.game_since = None;
        } else if state.quiet.game_since.is_none() {
            state.quiet.game_since = Some(Instant::now());
        }
        // Windows' own screens can flash by.
        let since = state.quiet.game_since.map(|since| since.elapsed());
        let game = since.is_some_and(|since| since >= GAME_AFTER);
        if game == state.quiet.game {
            return None;
        }
        state.quiet.game = game;
        set_mouse_hook(&mut state);
        set_audio(&mut state);
        Some((game, state.governor.as_mut()?.set_game(game)))
    });
    let Some((game, level)) = changed else {
        return;
    };
    log!(
        "{}",
        if game {
            "a game: giving way"
        } else {
            "the game ended"
        }
    );
    usage::give_way(game);
    if game {
        usage::trim_working_set();
    }
    let asleep = STATE.with(|state| {
        state.try_borrow().is_ok_and(|s| s.sleep == Sleep::Asleep)
    });
    if let Some(level) = level.filter(|_| !asleep) {
        apply_level(hwnd, level);
    }
}

/// Every widget is hidden: stops the sensors, frames and sound, frees
/// the pictures and hands memory back to Windows, and checks once a
/// second for a widget to come back into view (a window coming or going
/// is noticed at once).
pub(super) fn fall_asleep(hwnd: HWND) {
    // SAFETY: our own timers; failure only means one was already gone.
    unsafe {
        let _ = KillTimer(Some(hwnd), SENSOR_TIMER);
        let _ = KillTimer(Some(hwnd), FRAME_TIMER);
        let _ = KillTimer(Some(hwnd), VISUALIZER_TIMER);
    }
    let threads = STATE.with(|state| {
        let mut state = state.try_borrow_mut().ok()?;
        state.sleep = Sleep::Asleep;
        state.visualizer_running = false;
        state.dashboard.rest_visualizer();
        // They'd have to be downloaded again.
        if state.quiet.game {
            state.dashboard.clear_images();
        }
        Some((state.audio.take(), state.media.take()))
    });
    // Stops the capture and media threads, outside the borrow.
    drop(threads);
    usage::trim_working_set();
    log!("asleep: other windows cover every widget");
    // SAFETY: our own window; no callback, so WM_TIMER is posted.
    if unsafe { SetTimer(Some(hwnd), WAKE_TIMER, WAKE_CHECK_MS, None) } == 0 {
        // Without the check nothing would wake it: stay awake instead.
        wake_up(hwnd);
    }
}

/// A widget is visible again: takes a fresh reading and restarts the
/// sensors, sound and pictures.
pub(super) fn wake_up(hwnd: HWND) {
    // SAFETY: our own timer; failure only means it was already gone.
    let _ = unsafe { KillTimer(Some(hwnd), WAKE_TIMER) };
    STATE.with(|state| {
        if let Ok(mut state) = state.try_borrow_mut() {
            state.sleep = Sleep::Awake;
            let State {
                dashboard, images, ..
            } = &mut *state;
            fetch_wanted_images(dashboard, images.as_mut());
        }
    });
    log!("awake");
    apply_audio_settings();
    let (reload, _) = on_sensor_tick();
    if reload {
        rebuild();
    }
    let level = current_level();
    // SAFETY: our own window; no callback, so WM_TIMER is posted.
    if unsafe { SetTimer(Some(hwnd), SENSOR_TIMER, level.sensor_ms(), None) }
        == 0
    {
        log!("couldn't restart the sensor timer");
    }
}

/// Starts the glide frames if the last reading set the bars and rings
/// moving.
pub(super) fn start_frames(hwnd: HWND) {
    let moving = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return false;
        };
        state.last_frame = Some(Instant::now());
        state.dashboard.is_moving()
    });
    if moving {
        // SAFETY: our own window; no callback, so WM_TIMER is posted. A
        // failure only means the bars jump instead of gliding.
        let _ = unsafe { SetTimer(Some(hwnd), FRAME_TIMER, GLIDE_MS, None) };
    }
}

/// One glide frame: moves the bars and rings on and repaints just them,
/// stopping the frames once they've arrived.
pub(super) fn on_frame(hwnd: HWND) {
    let moving = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return true;
        };
        let State {
            dashboard,
            surfaces,
            last_frame,
            ..
        } = &mut *state;
        let now = Instant::now();
        let elapsed = last_frame
            .map_or_else(Default::default, |last| now.duration_since(last));
        *last_frame = Some(now);
        let moving = dashboard.advance(elapsed);
        for surface in surfaces.iter() {
            surface.invalidate_moving(dashboard);
        }
        moving
    });
    if !moving {
        // SAFETY: our own timer; failure only means it was already gone.
        let _ = unsafe { KillTimer(Some(hwnd), FRAME_TIMER) };
    }
}
