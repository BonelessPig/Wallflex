//! Gives the widgets the looks the settings ask for, at the sizes they're
//! shown at.

use super::{
    BTreeSet, Prop, STATE, Settings, Spec, Widget, fetch_thumbnail, guide, log,
    monitor_info, monitors, youtube_file,
};
use crate::widgets::Colors;
use crate::win32::{images, paint};

/// Takes the config's channels and link (or what the TV was set to
/// since), when the config's have changed. A video that's playing carries on.
pub(super) fn apply_youtube_settings() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let layouts = state.settings.layouts.iter();
        let widgets: Vec<_> =
            layouts.flat_map(|l| &l.widgets).map(|p| p.widget).collect();
        let camera = widgets.iter().any(|w| matches!(w, Widget::Camera(_)));
        state.dashboard.tvs.set_camera_there(camera);
        if !widgets.iter().any(|w| matches!(w, Widget::Youtube(..))) {
            return;
        }
        let lineup = state.settings.lineup.clone();
        if state.lineup_applied.as_ref() != Some(&lineup) {
            let tuned = lineup.recall(youtube_file(&state).as_deref());
            let tvs = &mut state.dashboard.tvs;
            tvs.set_tunings(tuned);
            guide::close();
            tvs.set_channels(lineup.channels.clone());
            state.lineup_applied = Some(lineup);
        }
        let tv = state.settings.tv.as_ref().and_then(|choice| {
            images::load_tv(choice, |spec| tv_pixels(&state.settings, spec))
                .inspect_err(|error| log!("{error}; showing no TV"))
                .ok()
        });
        state.dashboard.tvs.set_tv(tv);
        fetch_thumbnail(&mut state);
    });
}

/// Gives the visualizers the record and tape players the settings ask
/// for.
pub(super) fn apply_visualizer_settings() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let settings = &state.settings;
        let players = (1_u8..).zip(&settings.players);
        let players = players.map(|(number, choice)| {
            let widget = Widget::Visualizer(number);
            images::load_deck(choice, |spec| {
                widths(settings, |w| (w == widget).then_some(spec.size.0))
            })
            .inspect_err(|error| log!("{error}; showing plain bars"))
            .ok()
        });
        let players = players.collect();
        state.dashboard.set_players(players);
    });
}

/// Loads the pictures of the things on the desk and shelf.
pub(super) fn apply_prop_settings() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let settings = &state.settings;
        let layouts = settings.layouts.iter();
        let mut props: Vec<(Prop, Colors)> = Vec::new();
        for place in layouts.flat_map(|layout| &layout.widgets) {
            if let Widget::Prop(prop, _) = place.widget
                && !props.contains(&(prop, place.colors))
            {
                props.push((prop, place.colors));
            }
        }
        // Those on no monitor have no widths, so nothing's decoded.
        let art = images::load_props(props, |prop, wide| {
            widths(settings, |widget| {
                matches!(widget, Widget::Prop(p, _) if p == prop)
                    .then_some(wide)
            })
        });
        state.dashboard.props.set_art(art);
    });
}

/// Puts the panel on the computer monitor the settings ask for.
pub(super) fn apply_panel_settings() {
    STATE.with(|state| {
        let Ok(mut state) = state.try_borrow_mut() else {
            return;
        };
        let settings = &state.settings;
        let monitor = settings.monitor.as_ref().and_then(|choice| {
            images::load_monitor(choice, |spec| {
                widths(settings, |widget| {
                    matches!(widget, Widget::Panel(_)).then_some(spec.width())
                })
            })
            .inspect_err(|error| log!("{error}; showing just the panel"))
            .ok()
        });
        // With no panel to show there's no picture to keep.
        let monitor = monitor.filter(|m| !m.images.is_empty());
        state.dashboard.set_monitor(monitor);
    });
}

/// How many pixels wide the TV described by `spec` is where it's shown
/// biggest.
pub(super) fn tv_pixels(settings: &Settings, spec: &Spec) -> u32 {
    widest(settings, |widget| match widget {
        Widget::Youtube(width, _) => Some(spec.units(width).0),
        _ => None,
    })
}

/// The most pixels wide any widget is shown, going by its width in units
/// from `units` (`None` for the ones that don't matter).
pub(super) fn widest(
    settings: &Settings,
    units: impl Fn(Widget) -> Option<f64>,
) -> u32 {
    widths(settings, units).last().copied().unwrap_or(0)
}

/// Every width in pixels those widgets are shown at, narrowest first.
pub(super) fn widths(
    settings: &Settings,
    units: impl Fn(Widget) -> Option<f64>,
) -> Vec<u32> {
    let mut widths = BTreeSet::new();
    for monitor in monitors::list() {
        let Some(layout) = settings.layout_for(&monitor_info(&monitor)) else {
            continue;
        };
        let height = monitor.rect.height();
        for place in &layout.widgets {
            if let Some(units) = units(place.widget) {
                let units = units * place.size * layout.size;
                widths.insert(paint::pixels(units, height));
            }
        }
    }
    widths.into_iter().collect()
}
