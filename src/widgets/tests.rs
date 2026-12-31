//! Tests of the panel and its parts.

use super::readings::{format_rate, ring_reading, split_gpu_name};
use super::{Content, Dashboard, Glass, Parts, Ring, Widget};
use crate::canvas::Canvas;
use crate::color::Rgb;
use crate::sensors::{Cpu, DiskTemp, Gpu, Memory, Network, Snapshot};

/// A busy reading, varied by `step`, with something in every part
/// of the panel.
fn busy(step: u32) -> Snapshot {
    let gpu = |name: &str, use_: f64| Gpu {
        name: name.into(),
        usage: Some(use_),
        temp_c: Some(61.0),
        temp_max_c: Some(90.0),
        fan_rpm: Some(1400),
        fan_max_rpm: Some(3000),
        power_percent: Some(48.0),
        vram_used_bytes: Some(3_000_000_000),
        vram_total_bytes: Some(8_000_000_000),
    };
    let shift = f64::from(step) * 13.0;
    Snapshot {
        cpu: Cpu {
            total: Some(37.0),
            per_core: (0_u32..16)
                .map(|c| (f64::from(c) * 17.0 + shift) % 100.0)
                .collect(),
            cores: Vec::new(),
            clock_ghz: Some(4.25),
        },
        memory: Some(Memory {
            used_bytes: 12_000_000_000,
            total_bytes: 32_000_000_000,
            modules: 2,
        }),
        network: Some(Network {
            down_kbps: 2_000.0 + shift * 900.0,
            up_kbps: 300.0 + shift * 40.0,
            link_kbps: Some(1_000_000.0),
        }),
        gpus: vec![
            gpu("NVIDIA GeForce GTX 1070 Ti", 30.0 + shift),
            gpu("NVIDIA GeForce RTX 2080", 70.0),
        ],
        disks: vec![DiskTemp {
            disk: 0,
            name: None,
            temp_c: 41,
        }],
    }
}

/// Draws `widget` as a repaint does (background, then the widget),
/// clipped to `clip` if given. Returns the pixels and the text.
fn paint(
    dashboard: &Dashboard,
    widget: Widget,
    clip: Option<(std::ops::Range<usize>, std::ops::Range<usize>)>,
) -> (Vec<u32>, Vec<super::Label>) {
    let mut pixels = vec![0_u32; CANVAS.0.saturating_mul(CANVAS.1)];
    let drawing = {
        let mut canvas = Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
        if let Some((x, y)) = clip {
            canvas.set_clip(x, y);
        }
        canvas.fill(Rgb::BLACK);
        dashboard.draw(widget, &mut canvas, SCALE, Rgb::BLACK)
    };
    (pixels, drawing.labels)
}

/// Room for the panel at `SCALE` (433 x 249 units).
const CANVAS: (usize, usize) = (860, 500);
/// About a 4K monitor at size 0.9.
const SCALE: f64 = 1.94;

/// Pixel columns and rows that `area` (units) covers at `SCALE`.
fn pixels_of(
    area: super::Area,
) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let px = |v: f64| -> usize {
        format!("{:.0}", (v * SCALE).max(0.0)).parse().unwrap()
    };
    (px(area.x0)..px(area.x1), px(area.y0)..px(area.y1))
}

/// Times a glide frame of the panel as a repaint draws it: each
/// moving part (CPU columns, network graph, each GPU's rings, the RAM
/// bar) drawn on its own, clipped. Run with
/// `cargo test --release bench_glide -- --ignored --nocapture`.
#[test]
#[ignore = "a benchmark, not a check"]
fn bench_glide_frames() {
    use super::{
        cpu_columns_area, gpu_grid_spot, net_plot_area, ram_bar_area,
        ring_area, shift, shift_x,
    };
    let mut dashboard = Dashboard::default();
    for step in 0..6 {
        dashboard.update(busy(step));
    }
    dashboard.settle();
    let layout = dashboard.panel_layout();
    let mut parts = Vec::new();
    parts.extend(layout.cpu.map(|x| shift_x(cpu_columns_area(), x)));
    parts.extend(layout.network.map(|x| shift_x(net_plot_area(), x)));
    for spot in 0..layout.gpus.len() {
        let rings = ring_area(gpu_grid_spot(spot));
        parts.push(shift(rings, layout.gpus_top));
    }
    parts.extend(layout.info_top.map(|top| shift(ram_bar_area(), top)));
    let clips: Vec<_> = parts.into_iter().map(pixels_of).collect();
    let frames = 2_000_u32;
    let mut pixels = vec![0_u32; CANVAS.0.saturating_mul(CANVAS.1)];
    let start = std::time::Instant::now();
    for _ in 0..frames {
        for (x, y) in &clips {
            let mut canvas =
                Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
            canvas.set_clip(x.clone(), y.clone());
            canvas.fill(Rgb::BLACK);
            let drawing = dashboard.draw(
                Widget::Panel(0),
                &mut canvas,
                SCALE,
                Rgb::BLACK,
            );
            std::hint::black_box(drawing);
        }
    }
    let per_frame = start.elapsed() / frames;
    for (x, y) in &clips {
        let one = std::time::Instant::now();
        for _ in 0..frames {
            let mut canvas =
                Canvas::new(CANVAS.0, CANVAS.1, &mut pixels).unwrap();
            canvas.set_clip(x.clone(), y.clone());
            canvas.fill(Rgb::BLACK);
            let drawing = dashboard.draw(
                Widget::Panel(0),
                &mut canvas,
                SCALE,
                Rgb::BLACK,
            );
            std::hint::black_box(drawing);
        }
        println!(
            "  part {x:?} x {y:?}: {} us",
            (one.elapsed() / frames).as_micros()
        );
    }
    let columns = shift(shift_x(cpu_columns_area(), 20.0), 20.0);
    for (widget, area) in [
        (Widget::Cpu, cpu_columns_area()),
        (Widget::Pane(Content::Cpu, Glass::Hologram), columns),
    ] {
        let clip = pixels_of(area);
        let one = std::time::Instant::now();
        for _ in 0..frames {
            let clip = Some(clip.clone());
            std::hint::black_box(paint(&dashboard, widget, clip));
        }
        let each = (one.elapsed() / frames).as_micros();
        println!("  {widget:?} alone, a new buffer included: {each} us");
    }
    println!(
        "panel glide frame ({} parts): {} us",
        clips.len(),
        per_frame.as_micros()
    );
}

#[test]
fn snaps_areas_to_whole_pixels() {
    use super::{Area, snap_area};
    let area = |x0, y0, x1, y1| Area { x0, y0, x1, y1 };
    assert_eq!(
        snap_area(area(1.3, 2.6, 7.5, 9.49)),
        area(1.0, 3.0, 8.0, 9.0)
    );
    // Neighbours sharing an edge still meet.
    let (left, right) = (area(0.0, 0.0, 4.4, 1.0), area(4.4, 0.0, 9.0, 1.0));
    assert_eq!(snap_area(left).x1, snap_area(right).x0);
    // A thin line keeps a pixel; a sliver less than half doesn't.
    assert_eq!(snap_area(area(3.6, 0.0, 4.2, 1.0)).x1, 5.0);
    assert_eq!(snap_area(area(3.6, 0.0, 3.9, 1.0)).x1, 4.0);
    let empty = snap_area(area(3.6, 0.0, 3.9, 1.0));
    assert!(empty.x1 <= empty.x0);
}

#[test]
fn panel_rectangles_are_solid() {
    // At a fractional scale, the CPU block's columns and bars are
    // drawn without partly covered pixels: every pixel is the
    // background, solid ink or the track's one blend of the two.
    let mut dashboard = Dashboard::default();
    dashboard.update(busy(1));
    dashboard.settle();
    let (pixels, _) = paint(&dashboard, Widget::Cpu, None);
    let colours: std::collections::BTreeSet<u32> = pixels
        .chunks(CANVAS.0)
        .take(170)
        .skip(46)
        .flat_map(|row| row.iter().take(370).copied())
        .collect();
    assert!(
        colours.len() <= 3,
        "{} colours: {colours:x?}",
        colours.len()
    );
}

#[test]
fn a_monitor_goes_round_the_panel() {
    let mut dashboard = Dashboard::default();
    dashboard.update(busy(1));
    let (plain, areas) = (
        dashboard.size(Widget::Panel(0)),
        dashboard.quick_areas(Widget::Panel(0)),
    );
    let choice = crate::skin::Choice::named("crt");
    let spec = crate::crt::load(&choice).unwrap().spec;
    let (x, y) = spec.spot();
    let images = Vec::new();
    dashboard.set_monitor(Some(crate::crt::Monitor { spec, images }));
    let round = dashboard.size(Widget::Panel(0));
    assert!(round.0 > plain.0 + x && round.1 > plain.1 + y);
    let moved = dashboard.quick_areas(Widget::Panel(0));
    assert_eq!(moved.len(), areas.len());
    for (from, to) in areas.iter().zip(&moved) {
        assert!((to.x0 - from.x0 - x).abs() < 0.001);
        assert!((to.y1 - from.y1 - y).abs() < 0.001);
    }
}

#[test]
fn the_monitors_button_turns_the_panel_off() {
    use super::Action;
    use std::time::Duration;

    let mut dashboard = Dashboard::default();
    dashboard.update(busy(1));
    let places = ["A", "B"].map(str::to_owned);
    dashboard.screens.set_places(places.to_vec());
    let choice = crate::skin::Choice::named("crt");
    let spec = crate::crt::load(&choice).unwrap().spec;
    let images = Vec::new();
    dashboard.set_monitor(Some(crate::crt::Monitor { spec, images }));
    let draw = |dashboard: &Dashboard, at| {
        let (w, h) = dashboard.size(Widget::Panel(at));
        assert!(w <= 700.0 && h <= 700.0);
        let mut pixels = vec![0; 700 * 700];
        let mut canvas = Canvas::new(700, 700, &mut pixels).unwrap();
        canvas.fill(Rgb::BLACK);
        let widget = Widget::Panel(at);
        let drawn = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
        (drawn.labels.len(), drawn.hits[0].action.clone(), pixels)
    };
    let on = draw(&dashboard, 1);
    assert!(on.0 > 0);
    assert_eq!(on.1, Action::PanelPower(1));
    dashboard.screens.switch(1);
    assert_eq!(dashboard.panel_power_areas(Widget::Panel(1)).len(), 3);
    assert_eq!(dashboard.panel_power_areas(Widget::Panel(0)).len(), 0);
    assert!(!dashboard.advance_power(Duration::MAX));
    let off = draw(&dashboard, 1);
    assert_eq!((off.0, off.1), (0, Action::PanelPower(1)));
    assert!(
        off.2.iter().all(|pixel| pixel.trailing_zeros() >= 24),
        "dark"
    );
    assert_eq!(dashboard.quick_areas(Widget::Panel(1)).len(), 0);
    assert_eq!(draw(&dashboard, 0).0, on.0, "the other stays on");
    // A look without a button is always on.
    dashboard.set_monitor(None);
    assert!(dashboard.shows_data(Widget::Panel(1)));
}

#[test]
fn the_weather_shows_on_the_panel_and_the_tv() {
    let mut dashboard = Dashboard {
        weather: crate::weather::Weather::sample(),
        ..Dashboard::default()
    };
    dashboard.update(busy(1));
    let choice = crate::skin::Choice::named("crt");
    let spec = crate::crt::load(&choice).unwrap().spec;
    let images = Vec::new();
    let monitor = crate::crt::Monitor { spec, images };
    dashboard.set_monitor(Some(monitor));
    dashboard.screens.set_places(vec!["A".to_owned()]);
    let says = |dashboard: &Dashboard, widget: Widget| {
        let mut pixels = vec![0; 900 * 900];
        let mut canvas = Canvas::new(900, 900, &mut pixels).unwrap();
        let drawing = dashboard.draw(widget, &mut canvas, 1.0, Rgb::BLACK);
        drawing.labels.iter().any(|l| l.text == "SPRINGFIELD")
    };
    let (panel, tv) = (Widget::Panel(0), Widget::Youtube(400, 0));
    assert!(!dashboard.shows_weather(panel) && !says(&dashboard, panel));
    dashboard.screens.turn_page(0);
    assert!(dashboard.shows_weather(panel) && says(&dashboard, panel));
    assert!(!dashboard.shows_data(panel), "readings change nothing");
    assert!(!dashboard.shows_weather(tv) && !says(&dashboard, tv));
    let weather = crate::source::Source::Weather;
    dashboard.tvs.at_mut(0).set_source(Some(weather));
    assert!(dashboard.shows_weather(tv) && says(&dashboard, tv));
}

#[test]
fn a_pane_shifts_what_is_on_it() {
    let mut dashboard = Dashboard::default();
    dashboard.update(busy(0));
    dashboard.update(busy(1));
    for content in [Content::Cpu, Content::Network, Content::Gpu(0)] {
        let bare = content.widget();
        let pane = Widget::Pane(content, Glass::Hologram);
        assert_eq!(pane.bare(), bare);
        let round = super::pane::PAD * 2.0;
        let (width, height) = dashboard.size(bare);
        assert_eq!(dashboard.size(pane), (width + round, height + round));
        let areas = |widget| {
            let mut areas = dashboard.quick_areas(widget);
            areas.extend(dashboard.moving_areas(widget));
            areas
        };
        let (from, to) = (areas(bare), areas(pane));
        assert_eq!(from.len(), to.len());
        for (from, to) in from.iter().zip(&to) {
            assert!((to.x0 - from.x0 - round / 2.0).abs() < 0.001);
            assert!((to.y1 - from.y1 - round / 2.0).abs() < 0.001);
        }
    }
    let none = Widget::Pane(Content::Gpu(9), Glass::Hologram);
    assert_eq!(dashboard.size(none), (0.0, 0.0));
}

#[test]
fn clipped_repaints_match_the_full_panel() {
    let mut dashboard = Dashboard::default();
    for step in 0..6 {
        dashboard.update(busy(step));
    }
    dashboard.settle();
    clipped_repaints_match(&dashboard, Widget::Panel(0));
    for glass in Glass::all() {
        let pane = Widget::Pane(Content::Gpu(0), glass);
        clipped_repaints_match(&dashboard, pane);
    }
}

/// Checks that repainting any part of `widget` draws what drawing all
/// of it does.
fn clipped_repaints_match(dashboard: &Dashboard, widget: Widget) {
    let (full, labels) = paint(dashboard, widget, None);
    // Small windows all over the panel, as glide frames repaint.
    let (w, h) = (61, 29);
    for top in (0..CANVAS.1).step_by(23) {
        for left in (0..CANVAS.0).step_by(47) {
            let (right, bottom) =
                (left.saturating_add(w), top.saturating_add(h));
            let clip = (left..right.min(CANVAS.0), top..bottom.min(CANVAS.1));
            let (part, part_labels) =
                paint(dashboard, widget, Some(clip.clone()));
            for y in clip.1.clone() {
                for x in clip.0.clone() {
                    let at = y.saturating_mul(CANVAS.0).saturating_add(x);
                    assert_eq!(
                        part[at], full[at],
                        "pixel ({x}, {y}) differs when clipped to {clip:?}"
                    );
                }
            }
            // Text anchored in or next to the window must be there.
            for label in &labels {
                let near_x = label.x + label.size
                    >= f64::from(u32::try_from(left).unwrap())
                    && label.x - label.size
                        <= f64::from(u32::try_from(right).unwrap());
                let near_y = label.y + label.size
                    >= f64::from(u32::try_from(top).unwrap())
                    && label.y - label.size
                        <= f64::from(u32::try_from(bottom).unwrap());
                if near_x && near_y {
                    assert!(
                        part_labels.contains(label),
                        "'{}' missing when clipped to {clip:?}",
                        label.text
                    );
                }
            }
        }
    }
}

fn split(name: &str) -> (String, String) {
    split_gpu_name(name)
}

#[test]
fn splits_gpu_names() {
    assert_eq!(
        split("NVIDIA GeForce GTX 1070 Ti"),
        ("GTX".into(), "1070 Ti".into())
    );
    assert_eq!(
        split("NVIDIA GeForce RTX 2080"),
        ("RTX".into(), "2080".into())
    );
    assert_eq!(
        split("AMD Radeon RX 7900 XTX"),
        ("RX".into(), "7900 XTX".into())
    );
    assert_eq!(split("Intel(R) Arc A770"), ("ARC".into(), "A770".into()));
    assert_eq!(
        split("Intel(R) UHD Graphics"),
        (String::new(), "UHD Graphics".into())
    );
    assert_eq!(split("RTX"), (String::new(), "RTX".into()));
}

#[test]
fn formats_rates() {
    assert_eq!(format_rate(400.0), "<1 MBPS");
    assert_eq!(format_rate(5_830.1), "5.8 MBPS");
    assert_eq!(format_rate(250_000.0), "250 MBPS");
}

#[test]
fn ring_readings() {
    let gpu = Gpu {
        usage: Some(58.5),
        temp_c: Some(51.5),
        temp_max_c: Some(83.0),
        fan_rpm: Some(1650),
        fan_max_rpm: None,
        power_percent: Some(150.0),
        vram_used_bytes: Some(1 << 30),
        vram_total_bytes: Some(8 << 30),
        ..Gpu::default()
    };
    assert_eq!(ring_reading(&gpu, Ring::Load), (Some(0.585), "58 %".into()));
    assert_eq!(ring_reading(&gpu, Ring::Temp), (Some(0.5), "52 °C".into()));
    assert_eq!(
        ring_reading(&gpu, Ring::Fan),
        (Some(0.55), "1650 rpm".into())
    );
    assert_eq!(ring_reading(&gpu, Ring::Power), (Some(1.0), "150 %".into()));
    assert_eq!(
        ring_reading(&gpu, Ring::Vram),
        (Some(0.125), "1.0/8.0 GB".into())
    );
    let unknown = Gpu::default();
    assert_eq!(ring_reading(&unknown, Ring::Load), (None, "--".into()));
}

/// Feeds `count` network readings, the `i`th downloading `i` kbit/s.
fn feed_network(dashboard: &mut Dashboard, count: u32) {
    for i in 0..count {
        dashboard.update(Snapshot {
            network: Some(Network {
                down_kbps: f64::from(i),
                up_kbps: 0.0,
                link_kbps: None,
            }),
            ..Snapshot::default()
        });
    }
}

#[test]
fn keeps_the_graphs_span_of_network_history() {
    let mut dashboard = Dashboard::default();
    // 30 s at four readings a second.
    assert_eq!(dashboard.net_span(), 120);
    feed_network(&mut dashboard, 160);
    // The span, plus one sample to slide in from the left edge.
    assert_eq!(dashboard.net.len(), 121);
    assert_eq!(dashboard.net.front().map(|n| n.down_kbps), Some(39.0));

    dashboard.set_net_seconds(60);
    feed_network(&mut dashboard, 300);
    assert_eq!(dashboard.net.len(), 241);
    dashboard.set_net_seconds(10);
    assert_eq!(dashboard.net.len(), 41);
    assert_eq!(dashboard.net.back().map(|n| n.down_kbps), Some(299.0));
}

#[test]
fn rounded_line_keeps_its_points_without_overshooting() {
    let points = [(0.0, 10.0), (1.0, 10.0), (2.0, 0.0), (3.0, 5.0)];
    let curve = super::readings::round_line(&points, 4);
    assert_eq!(curve.len(), 13);
    // Every fourth point is one of the originals.
    for (i, point) in points.iter().enumerate() {
        let (x, y) = curve[i * 4];
        assert!((x - point.0).abs() < 1e-9 && (y - point.1).abs() < 1e-9);
    }
    // Monotone: nothing above the peak or below the valley, and the
    // flat start stays flat.
    assert!(curve.iter().all(|&(_, y)| (0.0..=10.0).contains(&y)));
    assert!(curve[..5].iter().all(|&(_, y)| (y - 10.0).abs() < 1e-9));
    // In between it curves rather than running straight.
    let (_, quarter) = curve[5];
    assert!((quarter - 7.5).abs() > 0.5);
    assert_eq!(super::readings::round_line(&points[..1], 4), points[..1]);
}

#[test]
fn rounded_line_adds_points_by_spacing() {
    assert_eq!(super::readings::curve_steps(0.2), 1);
    assert_eq!(super::readings::curve_steps(1.6), 4);
    assert_eq!(super::readings::curve_steps(100.0), 8);
}

#[test]
fn cuts_lines_at_the_edges() {
    let points = [(-2.0, 0.0), (2.0, 4.0), (6.0, 0.0), (12.0, 6.0)];
    let cut = super::readings::clip_x(&points, 0.0, 10.0);
    assert_eq!(cut, vec![(0.0, 2.0), (2.0, 4.0), (6.0, 0.0), (10.0, 4.0)]);
    assert_eq!(super::readings::clip_x(&points, 20.0, 30.0), Vec::new());
}

#[test]
fn sizes_each_widget() {
    let mut dashboard = Dashboard::default();
    dashboard.update(Snapshot {
        gpus: vec![Gpu::default(); 3],
        ..Snapshot::default()
    });
    assert_eq!(dashboard.size(Widget::Cpu), (195.0, 98.0));
    assert_eq!(dashboard.size(Widget::Network), (195.0, 109.0));
    assert_eq!(dashboard.size(Widget::Gpu(2)), (195.0, 90.0));
    assert_eq!(dashboard.size(Widget::Gpu(3)), (0.0, 0.0), "no 4th GPU");
    // Three GPUs: two columns, two rows.
    assert_eq!(dashboard.size(Widget::Gpus), (432.5, 90.0 * 2.0 + 16.0));
    let (panel_w, _) = dashboard.size(Widget::Panel(0));
    assert!((panel_w - 432.5).abs() < f64::EPSILON);
}

#[test]
fn grows_a_row_per_two_gpus() {
    let mut dashboard = Dashboard::default();
    let (_, empty) = dashboard.size(Widget::Panel(0));
    dashboard.update(Snapshot {
        gpus: vec![Gpu::default(), Gpu::default()],
        ..Snapshot::default()
    });
    let (_, two) = dashboard.size(Widget::Panel(0));
    dashboard.update(Snapshot {
        gpus: vec![Gpu::default(); 3],
        ..Snapshot::default()
    });
    let (_, three) = dashboard.size(Widget::Panel(0));
    assert!(two > empty);
    assert!(three > two);
}

#[test]
fn draws_without_panicking_and_labels_everything() {
    let mut dashboard = Dashboard::default();
    dashboard.update(Snapshot {
        cpu: Cpu {
            total: Some(10.0),
            per_core: vec![10.0; 12],
            clock_ghz: Some(4.3),
            cores: Vec::new(),
        },
        gpus: vec![Gpu {
            name: "NVIDIA GeForce RTX 2080".into(),
            ..Gpu::default()
        }],
        ..Snapshot::default()
    });
    // 1440p scale; the widgets are about 623 x 380 pixels there.
    let scale = 1.44;
    let (w, h) = dashboard.size(Widget::Panel(0));
    assert!(w * scale < 700.0 && h * scale < 450.0);
    let mut buffer = vec![0_u32; 700 * 450];
    let labels = {
        let mut canvas = Canvas::new(700, 450, &mut buffer).unwrap();
        dashboard.draw(Widget::Panel(0), &mut canvas, scale, Rgb::BLACK)
    };
    let texts: Vec<&str> =
        labels.labels.iter().map(|l| l.text.as_str()).collect();
    assert!(texts.contains(&"CPU THREADS"));
    assert!(texts.contains(&"4.30 GHZ · 6C / 12T"));
    assert!(texts.contains(&"C6"));
    assert!(texts.contains(&"2080"));
    assert!(texts.contains(&"RTX"));
    assert!(texts.contains(&"NOW"));
    assert!(buffer.iter().any(|&p| p != 0), "something drawn");
}

#[test]
fn hidden_parts_leave_no_gap() {
    let mut dashboard = Dashboard::default();
    let gpu = |name: &str| Gpu {
        name: name.into(),
        ..Gpu::default()
    };
    dashboard.update(Snapshot {
        gpus: vec![gpu("GTX 1070 Ti"), gpu("RTX 2080")],
        ..Snapshot::default()
    });
    let (_, full) = dashboard.size(Widget::Panel(0));
    dashboard.set_parts(Parts {
        cpu: false,
        network: false,
        gpus: Some(vec![1]),
        ..Parts::default()
    });
    let (_, trimmed) = dashboard.size(Widget::Panel(0));
    assert!(trimmed < full / 2.0, "{trimmed} vs {full}");
    let mut buffer = vec![0_u32; 700 * 450];
    let drawing = {
        let mut canvas = Canvas::new(700, 450, &mut buffer).unwrap();
        dashboard.draw(Widget::Panel(0), &mut canvas, 1.44, Rgb::BLACK)
    };
    let texts: Vec<&str> =
        drawing.labels.iter().map(|l| l.text.as_str()).collect();
    assert!(texts.contains(&"2080"));
    assert!(!texts.contains(&"1070 Ti"));
    assert!(!texts.contains(&"CPU THREADS"));
    assert!(!texts.contains(&"NETWORK"));
}
