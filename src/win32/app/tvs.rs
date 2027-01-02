//! The TVs: what a click on one does, their players, and turning them on
//! and off.

use super::{
    Action, AppCommand, Button, CAMERA_OFF, CONTROLLER, Command, Duration,
    Follow, HWND, InHand, Instant, KillTimer, Knob, Level, NO_MIRROR,
    NO_PLAYER, NOT_A_LINK, Notify, Ordering, PCWSTR, POINT, POWER_TIMER, Place,
    Player, Press, Pressed, Rect, Report, Role, STATE, SW_SHOWNORMAL, SetTimer,
    ShellExecuteW, Source, State, TUNING_TIMER, Target, Turn, WM_GUIDE,
    WM_PLAYER, WM_PLAYER_REPORT, WM_REMOTE, WM_SEARCH, Widget, check_sound,
    clipboard, fetch_thumbnail, guide, log, open_window,
    pace::current_level_of, refresh_weather, remember_tuned, repaint_all,
    repaint_youtube, search, set_audio, source, w,
};

/// Handles a click at `point` on something that works the TVs. Returns
/// whether `action` was that.
pub(super) fn on_youtube_click(
    state: &mut State,
    action: &Action,
    point: POINT,
) -> bool {
    match action {
        &Action::PlayerButton(look, button) => {
            press_button(state, look, button);
            // After, so that starting the TV doesn't cut it short.
            state.dashboard.press_button(look, button);
        }
        &Action::Record(look) => {
            if state.dashboard.record_ejects(look) {
                eject(state, look);
            }
        }
        Action::Camera => switch_camera(state),
        action => {
            let on_tv = youtube_spot_at(state, point);
            if !on_tv.is_some_and(|tv| on_tv_click(state, action, tv)) {
                return false;
            }
        }
    }
    sync_players(state);
    repaint_youtube(state);
    true
}

/// Handles a click on one of TV number `tv`'s own buttons. Returns whether
/// `action` was one.
pub(super) fn on_tv_click(
    state: &mut State,
    action: &Action,
    tv: usize,
) -> bool {
    match action {
        Action::YoutubePlay => play_on(state, tv),
        Action::YoutubePaste => {
            let owner = CONTROLLER.load(Ordering::Acquire);
            let owner = HWND(std::ptr::with_exposed_provenance_mut(owner));
            let link = clipboard::text(owner).and_then(|t| Source::parse(&t));
            if let Some(link) = link {
                watch(state, tv, link);
            } else {
                state.dashboard.tvs.at_mut(tv).set_note(Some(NOT_A_LINK));
            }
        }
        Action::YoutubeSearch => open_search(state, tv),
        Action::YoutubeGuide => switch_guide(state, tv),
        Action::YoutubeRemote => switch_remote(state, tv),
        Action::YoutubeMute => {
            let tv = state.dashboard.tvs.acts_on(tv);
            state.dashboard.tvs.at_mut(tv).switch_mute();
            after_turn(state, tv, Knob::Volume);
        }
        Action::YoutubeBrowse => {
            open_shelf(state, tv, source::YOUTUBE.to_owned());
        }
        Action::YoutubeBack => {
            let tv = state.dashboard.tvs.acts_on(tv);
            if state.dashboard.tvs.at(tv).is_on_stream() {
                // Its front page, however many streams ago that was.
                play_on(state, tv);
            } else {
                tell_player(state, tv, &Command::Back);
            }
        }
        Action::YoutubeClose => stop_video(state, tv),
        Action::YoutubePower => switch_power(state, tv),
        Action::YoutubeMirror => {
            state.dashboard.tvs.press_mirror(tv);
            state.dashboard.tvs.follow_along();
            play_waiting(state);
            remember_tuned(state);
            fetch_thumbnail(state);
        }
        Action::YoutubeSignIn => {
            let tv = state.dashboard.tvs.at_mut(tv);
            if let Some(Err(error)) = tv.source().map(open_window) {
                log!("can't open the sign-in window: {error}");
                tv.set_note(Some(NO_PLAYER));
            }
        }
        &Action::YoutubeTurn(knob, turn) => {
            turn_knob(state, tv, (knob, turn), 1);
        }
        _ => return false,
    }
    true
}

/// Turns the PC's camera on or off: the TVs that are on its channel show
/// it, or close, which lets go of it.
pub(super) fn switch_camera(state: &mut State) {
    let tvs = &mut state.dashboard.tvs;
    tvs.switch_camera();
    if tvs.camera_is_on() {
        for tv in 0..tvs.count() {
            let tvs = &state.dashboard.tvs;
            let shows = tvs.at(tv).source() == Some(&Source::Camera);
            if shows && tvs.at(tv).is_ready() {
                play_on(state, tv);
            }
        }
    }
    repaint_all(state, |widget| matches!(widget, Widget::Camera(_)));
}

/// Has TV number `tv` play `source` from now on.
pub(super) fn watch(state: &mut State, tv: usize, source: Source) {
    state.dashboard.tvs.at_mut(tv).set_source(Some(source));
    play_on(state, tv);
    remember_tuned(state);
    fetch_thumbnail(state);
}

/// The player on TV number `tv`, if it has one.
pub(super) fn player_on(state: &mut State, tv: usize) -> Option<&mut Player> {
    state.players.iter_mut().find(|p| p.spot() == tv)
}

/// Sends `command` to the player on TV number `tv`, if it has one.
pub(super) fn tell_player(state: &mut State, tv: usize, command: &Command) {
    if let Some(player) = player_on(state, tv) {
        player.send(command);
    }
}

/// Has the music app do `command`.
pub(super) fn tell_app(state: &State, command: AppCommand) {
    if let Some(media) = &state.media {
        media.send(command);
    }
}

/// Stops what TV number `tv` shows, wherever that's from: the still
/// picture shows again.
pub(super) fn stop_video(state: &mut State, tv: usize) {
    let tv = state.dashboard.tvs.acts_on(tv);
    state.players.retain(|p| p.spot() != tv);
    state.dashboard.tvs.at_mut(tv).set_playing(false);
}

/// Takes the tape or record out of the player numbered `look`, or puts it
/// back, which is when it needs the sound again.
pub(super) fn eject(state: &mut State, look: u8) {
    state.dashboard.eject(look);
    set_audio(state);
}

/// Works the TV or the music app, whichever it is now, for a button of
/// the record or tape player numbered `look`.
pub(super) fn press_button(state: &mut State, look: u8, button: Button) {
    let loaded = state.dashboard.is_loaded(look);
    let button = match button {
        Button::Eject => {
            eject(state, look);
            return;
        }
        // Playing puts the tape or record back first.
        Button::Play | Button::PlayStop if !loaded => {
            eject(state, look);
            Button::Play
        }
        // There's nothing in it to wind.
        Button::Rewind | Button::Forward if !loaded => return,
        button => button,
    };
    let controls = state.settings.controls;
    state.dashboard.note_targets();
    if state.dashboard.target_for(look) == Target::App {
        let playing = state.dashboard.app_plays();
        if let Some(command) = AppCommand::of(button, controls, playing) {
            tell_app(state, command);
            state.dashboard.expect_app(command);
        }
        return;
    }
    if state.dashboard.tvs.count() == 0 {
        return;
    }
    let tv = state.dashboard.tv_for(look);
    match state.dashboard.tvs.at_mut(tv).press(button, controls) {
        Press::Nothing => {}
        Press::Stop => stop_video(state, tv),
        Press::Tell(command) => tell_player(state, tv, &command),
        Press::Play => play_on(state, tv),
        Press::TurnOn => switch_power(state, tv),
    }
}

/// Turns one of TV number `tv`'s dials `steps` steps. A video that's
/// playing follows; the TV isn't turned on.
pub(super) fn turn_knob(
    state: &mut State,
    tv: usize,
    (knob, turn): (Knob, Turn),
    steps: u8,
) {
    if state.dashboard.tvs.at_mut(tv).turn(knob, turn, steps) {
        after_turn(state, tv, knob);
    }
}

/// One of TV number `tv`'s dials was turned: tells the player, and keeps
/// it for next time.
pub(super) fn after_turn(state: &mut State, tv: usize, knob: Knob) {
    match knob {
        Knob::Volume => send_volume(state, tv),
        Knob::Channel => {
            guide::close_guide();
            let tvs = &mut state.dashboard.tvs;
            let ui = tvs.at(tv);
            let on = ui.is_playing() || (ui.is_waiting() && ui.is_ready());
            if on && !ui.is_mirror() {
                let card = ui.card();
                if let Some(card) = card.filter(|_| !tvs.lacks_camera(tv)) {
                    tell_player(state, tv, &Command::Card(card));
                }
                play_on(state, tv);
            }
            sync_players(state);
            refresh_weather(state);
        }
    }
    remember_tuned(state);
    fetch_thumbnail(state);
}

/// TV number `tv`'s volume was changed: has the ones that show the same
/// take it on, and tells their players.
pub(super) fn send_volume(state: &mut State, tv: usize) {
    let tvs = &mut state.dashboard.tvs;
    tvs.share_volume(tv);
    let volume = tvs.at(tv).volume();
    let first = tvs.acts_on(tv);
    for player in &mut state.players {
        if tvs.acts_on(player.spot()) == first {
            player.send(&Command::Volume(volume));
        }
    }
}

/// Starts the frames of the TV's dials gliding and a new channel's logo,
/// if anything is to move and they aren't running.
pub(super) fn start_tuning_frames(state: &State) {
    if state.tuning_frame.get().is_some() || !state.dashboard.is_tuning() {
        return;
    }
    let level = current_level_of(state.governor.as_ref());
    let address = CONTROLLER.load(Ordering::Acquire);
    let hwnd = HWND(std::ptr::with_exposed_provenance_mut(address));
    // SAFETY: our own window; no callback, so WM_TIMER is posted.
    let timer =
        unsafe { SetTimer(Some(hwnd), TUNING_TIMER, level.frame_ms(), None) };
    // Without a timer, the next repaint tries again.
    state.tuning_frame.set((timer != 0).then(Instant::now));
}

/// One frame of the TV's dials gliding or a new channel's logo.
pub(super) fn on_tuning_frame(hwnd: HWND) {
    let moving = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return true;
        };
        // Before moving on, so what just stopped is drawn once more.
        for surface in &state.surfaces {
            surface.invalidate_tuning(&state.dashboard);
        }
        let now = Instant::now();
        let last = state.tuning_frame.replace(Some(now)).unwrap_or(now);
        let glides = current_level_of(state.governor.as_ref()) != Level::Light;
        let dashboard = &mut state.dashboard;
        dashboard.advance_tuning(now.duration_since(last), glides);
        let moving = dashboard.is_tuning();
        if !moving {
            state.tuning_frame.set(None);
            // A record that's off doesn't need the sound.
            set_audio(&mut state);
        }
        moving
    });
    if !moving {
        check_sound(hwnd);
        // SAFETY: our own timer; failure only means it was already gone.
        let _ = unsafe { KillTimer(Some(hwnd), TUNING_TIMER) };
    }
}

/// Every `YouTube` widget, monitor by monitor: all of it, and the part
/// the video covers, in desktop pixels.
pub(super) fn youtube_spots(state: &State) -> Vec<(Rect, Rect)> {
    state
        .surfaces
        .iter()
        .flat_map(|surface| surface.youtube_rects(&state.dashboard))
        .collect()
}

/// The number of the `YouTube` widget at `point`.
pub(super) fn youtube_spot_at(state: &State, point: POINT) -> Option<usize> {
    youtube_spots(state)
        .iter()
        .position(|(whole, _)| whole.contains(point.x, point.y))
}

/// Opens the box to type a search in over TV number `spot`.
pub(super) fn open_search(state: &mut State, spot: usize) {
    let Some(&(_, video)) = youtube_spots(state).get(spot) else {
        return;
    };
    state.search_spot = spot;
    let owner = CONTROLLER.load(Ordering::Acquire);
    let owner = HWND(std::ptr::with_exposed_provenance_mut(owner));
    let accent = state.dashboard.tvs.at(spot).accent();
    if let Err(error) = search::open(video, accent, (owner, WM_SEARCH)) {
        log!("can't open the search box: {error}");
    }
}

/// Opens the channel guide over TV number `tv`, or closes it.
pub(super) fn switch_guide(state: &mut State, tv: usize) {
    if guide::is_guide_open() {
        guide::close();
    } else if !guide::was_just_left()
        && let Some(guide) = state.dashboard.tvs.at_mut(tv).guide()
    {
        hold_up(state, tv, InHand::Guide(guide), WM_GUIDE);
    }
}

/// Takes out the remote of TV number `tv`, or puts it back.
pub(super) fn switch_remote(state: &mut State, tv: usize) {
    if guide::is_remote_out() {
        guide::close();
    } else if !guide::was_just_left()
        && let Some(remote) = state.dashboard.tvs.at(tv).remote()
    {
        let out = hold_up(state, tv, InHand::Remote(remote), WM_REMOTE);
        state.dashboard.tvs.at_mut(tv).set_remote_out(out);
    }
}

/// Shows `held` over TV number `tv`; `message` tells of clicks on it.
/// Returns whether it could.
pub(super) fn hold_up(
    state: &State,
    tv: usize,
    held: InHand,
    message: u32,
) -> bool {
    let Some(&(_, video)) = youtube_spots(state).get(tv) else {
        return false;
    };
    let owner = CONTROLLER.load(Ordering::Acquire);
    let notify = Notify {
        window: HWND(std::ptr::with_exposed_provenance_mut(owner)),
        message,
        tv,
    };
    let slides = current_level_of(state.governor.as_ref()) != Level::Light;
    let look = (slides, state.settings.hand);
    guide::open(held, video, notify, look)
        .inspect_err(|error| {
            log!("can't open the channel guide or the remote: {error}");
        })
        .is_ok()
}

/// A button on the remote of TV number `tv` was pressed, or it was put
/// back, as `what` says.
pub(super) fn on_remote(what: usize, tv: usize) {
    if what == guide::PUT_BACK {
        STATE.with(|state| {
            if let Ok(mut state) = state.try_borrow_mut() {
                state.dashboard.tvs.at_mut(tv).set_remote_out(false);
                repaint_youtube(&state);
            }
        });
        return;
    }
    let Some(key) = guide::take_key() else {
        return;
    };
    let pressed = STATE.with(|state| {
        let state = state.try_borrow().ok()?;
        state.dashboard.tvs.at(tv).press_key(key)
    });
    match pressed {
        Some(Pressed::Channel(at)) => on_guide(at, tv),
        Some(Pressed::Click(action)) => STATE.with(|state| {
            if let Ok(mut state) = state.try_borrow_mut() {
                on_tv_click(&mut state, &action, tv);
                sync_players(&mut state);
                repaint_youtube(&state);
            }
        }),
        None => {}
    }
}

/// Channel `at` was picked in the guide for TV number `tv`: does what
/// turning the dial there does.
pub(super) fn on_guide(at: usize, tv: usize) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let ui = state.dashboard.tvs.at_mut(tv);
        // It may have been turned off meanwhile.
        if ui.is_ready() && ui.pick_channel(at) {
            after_turn(&mut state, tv, Knob::Channel);
        }
        repaint_youtube(&state);
    });
}

/// Something was typed in the search box: plays it if it's a link, else
/// shows `YouTube`'s results for it on the TV.
pub(super) fn on_search() {
    let Some(text) = search::take() else {
        return;
    };
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let spot = state.search_spot;
        // The TV may have been turned off meanwhile.
        if state.dashboard.tvs.at(spot).is_off() {
            return;
        }
        if let Some(source) = Source::parse(&text) {
            watch(&mut state, spot, source);
        } else {
            open_shelf(&mut state, spot, source::search_url(&text));
        }
        sync_players(&mut state);
        repaint_youtube(&state);
    });
}

/// Shows the page of `YouTube`'s at `address`, to choose a video, on TV
/// number `tv`. One that mirrors another doesn't any more.
pub(super) fn open_shelf(state: &mut State, tv: usize, address: String) {
    let ui = state.dashboard.tvs.at_mut(tv);
    if ui.is_mirror() {
        ui.go_back();
        remember_tuned(state);
    }
    if show_on(state, tv, address) {
        state.dashboard.tvs.at_mut(tv).open_shelf();
    }
}

/// Plays what TV number `tv` is set to, or if it mirrors another, what
/// that is.
pub(super) fn play_on(state: &mut State, tv: usize) {
    let tvs = &mut state.dashboard.tvs;
    let on = tvs.acts_on(tv);
    let ui = tvs.at(on);
    let note = if ui.is_mirror() || (on != tv && !ui.is_ready()) {
        Some(NO_MIRROR)
    } else if tvs.lacks_camera(on) {
        Some(CAMERA_OFF)
    } else {
        None
    };
    if note.is_some() {
        tvs.at_mut(tv).set_note(note);
    } else if ui.is_weather() {
        // Wallflex draws it, so the player goes; the next channel plays
        // if this one was on.
        state.players.retain(|p| p.spot() != on);
        tvs.at_mut(on).play_later();
    } else if let Some(address) = ui.source().map(Source::play_url) {
        show_on(state, on, address);
    }
}

/// Plays on every TV that was to as soon as it's on, and is.
pub(super) fn play_waiting(state: &mut State) {
    for tv in 0..state.dashboard.tvs.count() {
        let ui = state.dashboard.tvs.at(tv);
        if !ui.is_waiting() || !ui.is_ready() {
            continue;
        }
        play_on(state, tv);
        let ui = state.dashboard.tvs.at_mut(tv);
        if ui.is_waiting() && !ui.is_weather() {
            // It couldn't.
            ui.set_playing(false);
        }
    }
}

/// Shows `address` on TV number `tv`, starting a player there if it has
/// none. Returns whether it could.
pub(super) fn show_on(state: &mut State, tv: usize, address: String) -> bool {
    // It has its own volume back if it's no mirror any more.
    state.dashboard.tvs.follow_along();
    if !has_player(state, tv) {
        let ui = state.dashboard.tvs.at_mut(tv);
        ui.set_note(Some(NO_PLAYER));
        ui.set_playing(false);
        return false;
    }
    let volume = state.dashboard.tvs.at(tv).volume();
    let place = Place::of(&address);
    if let Some(player) = player_on(state, tv) {
        // [`sync_players`] tells it if others follow it.
        player.set_role(Role::Alone);
        player.send(&Command::Volume(volume));
        player.play(address);
    }
    let tvs = &mut state.dashboard.tvs;
    tvs.note_used(tv);
    tvs.at_mut(tv).set_note(None);
    tvs.at_mut(tv).set_playing(true);
    // So the ones that mirror it don't go there too.
    if let Some(place @ (Place::Shelf | Place::Streams)) = place {
        tvs.at_mut(tv).arrive(place);
    }
    true
}

/// Starts a player on TV number `tv` unless it has one. Returns whether it
/// has one now.
pub(super) fn has_player(state: &mut State, tv: usize) -> bool {
    state
        .players
        .retain_mut(|p| p.spot() != tv || !p.has_ended());
    if player_on(state, tv).is_some() {
        return true;
    }
    let shape = state.dashboard.tvs.shape();
    let area = youtube_spots(state).get(tv).map(|&(_, video)| video);
    let (Some(area), Some(host)) = (area, state.host) else {
        return false;
    };
    let address = CONTROLLER.load(Ordering::Acquire);
    let notify = HWND(std::ptr::with_exposed_provenance_mut(address));
    let messages = (notify, WM_PLAYER, WM_PLAYER_REPORT);
    match Player::start(&host, (tv, area, shape), messages) {
        Ok(player) => {
            state.players.push(player);
            true
        }
        Err(error) => {
            log!("can't start the video player: {error}");
            false
        }
    }
}

/// Turns TV number `tv` on or off; the others stay as they are. Turning it
/// off closes its player, and turning it on again carries on with what was
/// playing. If others show the same, one of them takes over.
pub(super) fn switch_power(state: &mut State, tv: usize) {
    search::close();
    guide::close_guide();
    let tvs = &mut state.dashboard.tvs;
    tvs.at_mut(tv).switch_power();
    let mut waits = false;
    if tvs.at(tv).is_off() {
        if tvs.at(tv).is_playing() {
            if tvs.at(tv).is_mirror() {
                tvs.at_mut(tv).set_playing(false);
            } else if let Some(heir) = tvs.hand_over(tv) {
                take_over(state, heir);
            } else {
                tvs.at_mut(tv).play_later();
            }
        }
        // The screen is under the player's window until it has closed.
        if let Some(id) = player_on(state, tv).map(|p| p.id()) {
            state.players.retain(|p| p.spot() != tv);
            state.power.closing.push((id, tv));
            state.dashboard.tvs.at_mut(tv).wait(true);
            waits = true;
        }
    }
    sync_players(state);
    remember_tuned(state);
    set_audio(state);
    if !waits {
        start_power_frames(state);
    }
}

/// The player on TV number `tv` followed another, which closes: it has the
/// sound from now on, and plays on if that did.
pub(super) fn take_over(state: &mut State, tv: usize) {
    state.dashboard.tvs.follow_along();
    let ui = state.dashboard.tvs.at(tv);
    let (volume, plays) = (ui.volume(), ui.running().plays);
    if let Some(player) = player_on(state, tv) {
        player.set_role(Role::Alone);
        player.send(&Command::Volume(volume));
        if plays {
            player.send(&Command::Resume);
        }
    }
}

/// Brings the players in line with what the TVs are set to: each one that
/// mirrors another has a silent player that follows it, and nothing else
/// that isn't playing has one.
pub(super) fn sync_players(state: &mut State) {
    let tvs = &mut state.dashboard.tvs;
    let count = tvs.count();
    for tv in 0..count {
        if tvs.lacks_camera(tv) && tvs.at(tv).is_playing() {
            tvs.at_mut(tv).set_playing(false);
            tvs.at_mut(tv).set_note(Some(CAMERA_OFF));
        }
    }
    tvs.follow_along();
    for tv in 0..count {
        let tvs = &mut state.dashboard.tvs;
        if tvs.at(tv).is_mirror() {
            let first = tvs.leader(tv).filter(|_| tvs.at(tv).is_ready());
            let address = first.and_then(|n| tvs.at(n).mirrored_address());
            if address.is_some_and(|address| follow_on(state, tv, address)) {
                continue;
            }
            let ui = state.dashboard.tvs.at_mut(tv);
            if ui.is_playing() {
                ui.set_playing(false);
            }
        }
        let tvs = &state.dashboard.tvs;
        if tvs.at(tv).is_playing() {
            let mut mirrors = tvs.mirrors(tv).into_iter();
            let leads = mirrors.any(|n| tvs.at(n).is_ready());
            if let Some(player) = player_on(state, tv) {
                player.set_role(if leads { Role::Lead } else { Role::Alone });
            }
        } else {
            state.players.retain(|p| p.spot() != tv);
        }
    }
}

/// Has the player on TV number `tv` show `address`, silently, along with
/// the one it follows. Returns whether it could.
pub(super) fn follow_on(state: &mut State, tv: usize, address: String) -> bool {
    if !has_player(state, tv) {
        return false;
    }
    if let Some(player) = player_on(state, tv) {
        // Before it plays anything, so it's never heard.
        player.set_role(Role::Follow);
        if player.address() != address {
            player.play(address);
        }
    }
    let ui = state.dashboard.tvs.at_mut(tv);
    if !ui.is_playing() {
        ui.set_playing(true);
        ui.set_note(None);
    }
    true
}

/// The player a click at `point` is for, and where on it. One on a TV that
/// mirrors another is for that one, which it then follows; but an advert
/// is only on the TV that shows it.
pub(super) fn player_at(
    state: &mut State,
    point: POINT,
) -> Option<(&mut Player, POINT)> {
    let on = |p: &&Player| p.area().contains(point.x, point.y);
    let over = state.players.iter().find(on)?;
    let first = state.dashboard.tvs.acts_on(over.spot());
    let mut meant = (over.id(), point);
    let first = state.players.iter().find(|p| p.spot() == first);
    if let Some(first) = first
        && !over.shows_advert()
        && !first.shows_advert()
    {
        let to = over.area().counterpart(point.x, point.y, first.area());
        meant = (first.id(), POINT { x: to.x, y: to.y });
    }
    let player = state.players.iter_mut().find(|p| p.id() == meant.0)?;
    Some((player, meant.1))
}

/// Starts the frames of the TVs and panels turning on or off, or in Light
/// jumps to the end.
pub(super) fn start_power_frames(state: &mut State) {
    state.power.frame = Some(Instant::now());
    let level = current_level_of(state.governor.as_ref());
    if level == Level::Light {
        state.dashboard.advance_power(Duration::MAX);
        finish_power(state);
        return;
    }
    repaint_youtube(state);
    let address = CONTROLLER.load(Ordering::Acquire);
    let hwnd = HWND(std::ptr::with_exposed_provenance_mut(address));
    // SAFETY: our own window; no callback, so WM_TIMER is posted.
    let timer =
        unsafe { SetTimer(Some(hwnd), POWER_TIMER, level.frame_ms(), None) };
    if timer == 0 {
        state.dashboard.advance_power(Duration::MAX);
        finish_power(state);
    }
}

/// One frame of the TV turning on or off.
pub(super) fn on_power_frame(hwnd: HWND) {
    let moving = STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return true;
        };
        let now = Instant::now();
        let last = state.power.frame.replace(now).unwrap_or(now);
        let elapsed = now.duration_since(last);
        // Before moving on, so one that just finished is drawn once more.
        for surface in &state.surfaces {
            surface.invalidate_power(&state.dashboard);
        }
        let moving = state.dashboard.advance_power(elapsed);
        if !moving {
            finish_power(&mut state);
        }
        moving
    });
    if !moving {
        // SAFETY: our own timer; failure only means it was already gone.
        let _ = unsafe { KillTimer(Some(hwnd), POWER_TIMER) };
    }
}

/// The TVs have finished turning on or off: brings back the buttons, and
/// what was playing on one that's on again.
pub(super) fn finish_power(state: &mut State) {
    set_audio(state);
    play_waiting(state);
    sync_players(state);
    repaint_youtube(state);
    // A panel shows its readings again.
    repaint_all(state, |widget| matches!(widget, Widget::Panel(_)));
}

/// Puts the players back over their TVs after the widgets moved. `moved`
/// gives a TV's new number from its last one; the players of those that
/// are gone close.
pub(super) fn place_players(
    state: &mut State,
    moved: impl Fn(usize) -> Option<usize>,
) {
    let spots = youtube_spots(state);
    let shape = state.dashboard.tvs.shape();
    state.power.closing.retain_mut(|(_, tv)| {
        let now = moved(*tv);
        *tv = now.unwrap_or(*tv);
        now.is_some()
    });
    state.players.retain_mut(|player| {
        let now = moved(player.spot());
        let area = now.and_then(|tv| Some((tv, spots.get(tv)?.1)));
        if let Some((tv, video)) = area {
            player.place((tv, video, shape));
        }
        area.is_some()
    });
    // One whose monitor is back plays on.
    play_waiting(state);
    sync_players(state);
}

/// The player with process id `id` ended (closed, crashed, or lost its
/// window to an Explorer restart): shows the still picture again.
pub(super) fn on_player_end(id: usize) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        // It may be an earlier player than the one running now.
        let ended = state.players.iter().find(|p| p.id() == id);
        if let Some(tv) = ended.map(Player::spot) {
            state.players.retain(|p| p.id() != id);
            let ui = state.dashboard.tvs.at_mut(tv);
            ui.set_playing(false);
            // One that followed another starts again with the next video,
            // not at once, or it could go on ending for ever.
            if !ui.is_mirror() {
                sync_players(&mut state);
            }
        }
        let mut closing = state.power.closing.iter();
        if let Some(at) = closing.position(|&(closed, _)| closed == id) {
            let (_, tv) = state.power.closing.remove(at);
            state.dashboard.tvs.at_mut(tv).wait(false);
            start_power_frames(&mut state);
        }
        repaint_youtube(&state);
    });
}

/// The player with process id `id` has something to tell.
pub(super) fn on_player_report(id: usize) {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let player = state.players.iter_mut().find(|p| p.id() == id);
        let Some((tv, reports)) = player.map(|p| (p.spot(), p.reports()))
        else {
            return;
        };
        if state.dashboard.tvs.at(tv).is_mirror() {
            // Whether it shows an advert is all that matters of it, and it
            // keeps that itself.
            return;
        }
        // The needle's frames show it; the TV itself doesn't.
        let only_track = reports.iter().all(|r| {
            matches!(r, Report::Track(_) | Report::Beat(_) | Report::Advert(_))
        });
        for report in reports {
            on_report(&mut state, tv, report);
        }
        if !only_track {
            sync_players(&mut state);
            repaint_youtube(&state);
        }
        // Fast forward comes out when it's over.
        start_tuning_frames(&state);
    });
}

/// The player on TV number `tv` told us this.
pub(super) fn on_report(state: &mut State, tv: usize, report: Report) {
    let tvs = &mut state.dashboard.tvs;
    match report {
        Report::Link(url) => follow_link(state, tv, &url),
        Report::At(url) => {
            let place = Place::of(&url);
            if place.is_some_and(|place| tvs.at_mut(tv).arrive(place)) {
                remember_tuned(state);
                fetch_thumbnail(state);
            }
        }
        Report::Search => open_search(state, tv),
        Report::Volume(percent) => {
            if tvs.at_mut(tv).set_volume(percent) {
                tvs.share_volume(tv);
                remember_tuned(state);
            }
        }
        Report::Track(track) => tvs.at_mut(tv).set_track(track),
        Report::Beat(beat) => {
            let mirrors = tvs.mirrors(tv);
            for player in &mut state.players {
                if mirrors.contains(&player.spot()) {
                    player.follow(beat);
                }
            }
        }
        // The player keeps that itself.
        Report::Advert(_) => {}
    }
}

/// A link was clicked on TV number `tv`: another video takes over there; a
/// link to another website opens in the browser.
pub(super) fn follow_link(state: &mut State, tv: usize, url: &str) {
    let on = state.dashboard.tvs.at(tv).source().cloned();
    // Without one, only `YouTube`'s own pages can be showing.
    let on = on.unwrap_or_else(|| Source::Site(source::YOUTUBE.to_owned()));
    let address = match on.follow(url) {
        Follow::Watch(source) => {
            let address = source.play_url();
            state.dashboard.tvs.at_mut(tv).set_source(Some(source));
            remember_tuned(state);
            fetch_thumbnail(state);
            address
        }
        Follow::Page(address) => address,
        Follow::Browser => {
            open_in_browser(url);
            return;
        }
    };
    if let Some(player) = player_on(state, tv) {
        player.play(address);
    }
}

/// Opens a link in the default browser. Only web links: anything else
/// could start a program.
pub(super) fn open_in_browser(url: &str) {
    if !url.starts_with("https://") {
        return;
    }
    // SAFETY: the strings outlive the call; the result only says whether
    // it worked, and there's nothing to do if it didn't.
    let _ = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &windows::core::HSTRING::from(url),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
}
