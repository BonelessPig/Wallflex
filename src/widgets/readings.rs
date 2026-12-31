//! Draws the PC's readings: the CPU's threads, the network graph, the
//! graphics cards' rings, and the memory and drives.

use super::{
    Align, BODY_TOP, COLUMN_GAP, COLUMN_W, CPU_CORE_GAP, CPU_FILL_INSET,
    CPU_LABEL_GAP, CPU_LABEL_SIZE, CPU_PAIR_GAP, Dashboard, FAN_MAX_FALLBACK,
    GRID, HEAD_BASELINE, HEAD_SIZE, INK, KBPS_PER_MBPS, KEY_GAP, KEY_W,
    LEGEND_COL_GAP, LEGEND_GAP, LEGEND_LABEL_W, LEGEND_ROW_H, MISSING,
    MODEL_BASELINE, MODEL_SIZE, NET_CURVE_MAX_STEPS, NET_CURVE_STEP,
    NET_DOWN_FILL, NET_GRAPH_H, NET_H, NET_META_SIZE, NET_SLOT_W, NET_TEXT,
    NET_TOP, NET_UP_COLOR, NET_UP_FILL, Pen, QUIET, RAM_BAR_GAP, RAM_BAR_H,
    RAM_BAR_TOP, RING_GAP, RING_OUTER_R, RING_SIZE, RING_VIEW, Ring,
    SERIES_BASELINE, SERIES_SIZE, STICK_COLORS, TEMP_MAX_FALLBACK, TEMP_MIN,
    THREADS_PER_CORE, TRACK, WEIGHT, WHOLE_MBPS_FROM, count_to_f64,
    cpu_column_height, gpu_chart_area, gpu_grid_spot, gpu_rings, visualizer,
};
use crate::canvas::{Area, Paint};
use crate::sensors::{BYTES_PER_GB, Gpu, Network, PERCENT_MAX, u64_to_f64};

impl Dashboard {
    /// The CPU thread columns, at the top left.
    pub(super) fn draw_cpu(&self, pen: &mut Pen<'_, '_>) {
        let cpu = &self.snapshot.cpu;
        pen.text(
            (0.0, HEAD_BASELINE),
            HEAD_SIZE,
            1.0,
            Align::Left,
            "CPU THREADS",
        );
        let threads = cpu.per_core.len();
        if threads == 0 {
            pen.text(
                (COLUMN_W, HEAD_BASELINE),
                HEAD_SIZE,
                QUIET,
                Align::Right,
                "NO DATA",
            );
            return;
        }
        let layout = core_layout(&cpu.cores, threads);
        let cores = layout.len();
        let clock = cpu
            .clock_ghz
            .map_or_else(String::new, |ghz| format!("{ghz:.2} GHZ · "));
        let meta = format!("{clock}{cores}C / {threads}T");
        pen.text(
            (COLUMN_W, HEAD_BASELINE),
            HEAD_SIZE,
            QUIET,
            Align::Right,
            &meta,
        );

        let levels = self.shown();
        let core_n = count_to_f64(cores);
        let core_w = (COLUMN_W - CPU_CORE_GAP * (core_n - 1.0)) / core_n;
        let col_h = cpu_column_height();

        for (core, group) in (1_u32..).zip(&layout) {
            let core_x = (f64::from(core) - 1.0) * (core_w + CPU_CORE_GAP);
            let per_core_n = count_to_f64(group.len());
            let col_w =
                (core_w - CPU_PAIR_GAP * (per_core_n - 1.0)) / per_core_n;
            for (thread, &index) in (0_u32..).zip(group) {
                let load = levels.cores.get(index).copied().unwrap_or(0.0);
                let x = core_x + f64::from(thread) * (col_w + CPU_PAIR_GAP);
                let column = Area {
                    x0: x,
                    y0: BODY_TOP,
                    x1: x + col_w,
                    y1: BODY_TOP + col_h,
                };
                pen.stroke(column, TRACK);
                let fill_h =
                    (col_h - 2.0 * CPU_FILL_INSET) * load / PERCENT_MAX;
                let bottom = column.y1 - CPU_FILL_INSET;
                let fill = Area {
                    x0: column.x0 + CPU_FILL_INSET,
                    y0: bottom - fill_h,
                    x1: column.x1 - CPU_FILL_INSET,
                    y1: bottom,
                };
                pen.fill(
                    fill,
                    Paint {
                        color: INK,
                        alpha: 1.0,
                    },
                );
            }
            let label_y = BODY_TOP + col_h + CPU_LABEL_GAP + CPU_LABEL_SIZE;
            let centre = core_x + core_w / 2.0;
            pen.text(
                (centre, label_y),
                CPU_LABEL_SIZE,
                QUIET,
                Align::Center,
                &format!("C{core}"),
            );
        }
    }

    /// The network graph and its heading.
    pub(super) fn draw_net(&self, pen: &mut Pen<'_, '_>) {
        let left = 0.0;
        pen.text(
            (left, HEAD_BASELINE),
            HEAD_SIZE,
            1.0,
            Align::Left,
            "NETWORK",
        );
        let latest = self.snapshot.network;
        let slots = [
            ("DN", visualizer::shade(0.0), latest.map(|n| n.down_kbps)),
            ("UP", NET_UP_COLOR, latest.map(|n| n.up_kbps)),
        ];
        let first_slot = left + COLUMN_W - NET_SLOT_W * 2.0;
        for (slot, (name, color, kbps)) in (0_u32..).zip(slots) {
            let x = first_slot + f64::from(slot) * NET_SLOT_W;
            let key_y = HEAD_BASELINE - HEAD_SIZE * 0.35;
            pen.fill(
                Area {
                    x0: x,
                    y0: key_y - WEIGHT / 2.0,
                    x1: x + KEY_W,
                    y1: key_y + WEIGHT / 2.0,
                },
                Paint { color, alpha: 1.0 },
            );
            let value = kbps.map_or_else(|| MISSING.to_owned(), format_rate);
            pen.text(
                (x + KEY_W + KEY_GAP, HEAD_BASELINE),
                NET_META_SIZE,
                QUIET,
                Align::Left,
                &format!("{name} {value}"),
            );
        }
        self.draw_net_graph(pen);
    }

    /// The network graph's plot: download (shaded green to red by speed)
    /// and upload (blue), as rounded lines over filled areas.
    pub(super) fn draw_net_graph(&self, pen: &mut Pen<'_, '_>) {
        let left = 0.0;
        let top = BODY_TOP + NET_TOP;
        let base = top + NET_H;
        let right = left + COLUMN_W;
        pen.dashed((left, right), top + NET_H / 2.0, GRID);
        pen.fill(
            Area {
                x0: left,
                y0: base - WEIGHT / 2.0,
                x1: right,
                y1: base + WEIGHT / 2.0,
            },
            Paint {
                color: INK,
                alpha: TRACK,
            },
        );

        let peak = self.net_peak_shown();
        // Newest sample at the right edge; the line grows in from there.
        // While sliding, everything sits up to a step to the right and the
        // line is cut at the graph's edges.
        let span = count_to_f64(self.net_span().saturating_sub(1));
        let step = COLUMN_W / span;
        let slide = (1.0 - self.net_phase.clamp(0.0, 1.0)) * step;
        let newest = count_to_f64(self.net.len().saturating_sub(1));
        let point = |i: u32, kbps: f64| {
            let x = right - (newest - f64::from(i)) * step + slide;
            let height = (kbps / peak).clamp(0.0, 1.0);
            (x, top + NET_H * (1.0 - height))
        };
        let steps = curve_steps(step);
        let line = |pick: fn(&Network) -> f64| -> Vec<(f64, f64)> {
            let points: Vec<(f64, f64)> = (0_u32..)
                .zip(&self.net)
                .map(|(i, n)| point(i, pick(n)))
                .collect();
            clip_x(&round_line(&points, steps), left, right)
        };
        let down = line(|n| n.down_kbps);
        let up = line(|n| n.up_kbps);
        // Download is shaded by speed: green when idle, red at the
        // adapter's (or plan's) maximum; relative to the graph's height
        // when neither is known.
        let max = self.net_max_kbps();
        let color_at = |y: f64| {
            let height = ((base - y) / NET_H).clamp(0.0, 1.0);
            let share = max.map_or(height, |max| height * peak / max);
            visualizer::shade(share)
        };
        pen.area_under_shaded(&down, base, NET_DOWN_FILL, color_at);
        pen.area_under(
            &up,
            base,
            Paint {
                color: NET_UP_COLOR,
                alpha: NET_UP_FILL,
            },
        );
        pen.line_shaded(&down, color_at);
        pen.line(
            &up,
            Paint {
                color: NET_UP_COLOR,
                alpha: 1.0,
            },
        );

        pen.text(
            (right, top + NET_TEXT - 1.0),
            NET_TEXT,
            QUIET,
            Align::Right,
            &format_rate(peak),
        );
        let labels_y = BODY_TOP + NET_GRAPH_H - 3.0;
        let since = format!("-{}S", self.net_seconds());
        pen.text((left, labels_y), NET_TEXT, QUIET, Align::Left, &since);
        pen.text((right, labels_y), NET_TEXT, QUIET, Align::Right, "NOW");
    }

    /// One ring chart per GPU, two per row; charts a clipped repaint
    /// doesn't reach are skipped.
    pub(super) fn draw_gpus(&self, pen: &mut Pen<'_, '_>) {
        let levels = self.shown();
        for (spot, index) in self.shown_gpus().into_iter().enumerate() {
            if !pen.reaches(gpu_chart_area(gpu_grid_spot(spot))) {
                continue;
            }
            if let Some(gpu) = self.snapshot.gpus.get(index) {
                let rings = gpu_rings(&levels.rings, index);
                draw_ring_chart(pen, gpu_grid_spot(spot), gpu, rings);
            }
        }
    }

    /// RAM use and SSD temperatures, on one line.
    pub(super) fn draw_info(&self, pen: &mut Pen<'_, '_>) {
        let memory = self
            .snapshot
            .memory
            .filter(|m| self.parts.ram && m.total_bytes > 0);
        if let Some(memory) = memory {
            let used = u64_to_f64(memory.used_bytes);
            let total = u64_to_f64(memory.total_bytes);
            let text = format!(
                "RAM {:.0}%  {:.1}/{:.1} GB",
                used / total * PERCENT_MAX,
                used / BYTES_PER_GB,
                total / BYTES_PER_GB
            );
            let at = (0.0, HEAD_BASELINE);
            pen.text(at, HEAD_SIZE, QUIET, Align::Left, &text);
            draw_ram_bar(pen, self.shown().ram, memory.modules);
        }
        let disks: Vec<String> = self
            .snapshot
            .disks
            .iter()
            .map(|disk| format!("SSD{} {} °C", disk.disk, disk.temp_c))
            .collect();
        if self.parts.ssd {
            let text = disks.join("     ");
            // In the right column beside the RAM, or on the left alone.
            let x = if self.parts.ram {
                COLUMN_W + COLUMN_GAP
            } else {
                0.0
            };
            pen.text((x, HEAD_BASELINE), HEAD_SIZE, QUIET, Align::Left, &text);
        }
    }
}

/// Draws one GPU's rings, names and legend with its top-left at
/// `origin`.
/// One GPU's chart: rings filled to `rings` (its five fractions, in
/// ring order; missing ones draw empty), its name and the legend.
pub(super) fn draw_ring_chart(
    pen: &mut Pen<'_, '_>,
    (left, top): (f64, f64),
    gpu: &Gpu,
    rings: &[f64],
) {
    let to_units = RING_SIZE / RING_VIEW;
    let centre = (left + RING_SIZE / 2.0, top + RING_SIZE / 2.0);
    for ((index, ring), fraction) in (0_u32..)
        .zip(Ring::ALL)
        .zip(rings.iter().copied().chain(std::iter::repeat(0.0)))
    {
        let radius = (RING_OUTER_R - f64::from(index) * RING_GAP) * to_units;
        pen.arc(
            centre,
            radius,
            fraction,
            Paint {
                color: ring.color(),
                alpha: 1.0,
            },
        );
    }

    let (series, model) = split_gpu_name(&gpu.name);
    pen.text(
        (left, top + MODEL_BASELINE),
        MODEL_SIZE,
        1.0,
        Align::Left,
        &model,
    );
    pen.text(
        (left, top + SERIES_BASELINE),
        SERIES_SIZE,
        QUIET,
        Align::Left,
        &series,
    );

    let legend_x = left + RING_SIZE + LEGEND_GAP;
    let rows = count_to_f64(Ring::ALL.len());
    let legend_top = centre.1 - rows * LEGEND_ROW_H / 2.0;
    for (index, ring) in (0_u32..).zip(Ring::ALL) {
        let row_top = legend_top + f64::from(index) * LEGEND_ROW_H;
        let middle = row_top + LEGEND_ROW_H / 2.0;
        pen.fill(
            Area {
                x0: legend_x,
                y0: middle - WEIGHT / 2.0,
                x1: legend_x + KEY_W,
                y1: middle + WEIGHT / 2.0,
            },
            Paint {
                color: ring.color(),
                alpha: 1.0,
            },
        );
        let baseline = middle + HEAD_SIZE * 0.35;
        let label_x = legend_x + KEY_W + LEGEND_COL_GAP;
        pen.text(
            (label_x, baseline),
            HEAD_SIZE,
            QUIET,
            Align::Left,
            ring.label(),
        );
        let value_x = label_x + LEGEND_LABEL_W + LEGEND_COL_GAP;
        let (_, text) = ring_reading(gpu, ring);
        pen.text((value_x, baseline), HEAD_SIZE, 1.0, Align::Left, &text);
    }
}

/// One ring's fill (0.0 to 1.0, `None` if unknown) and legend text.
pub(super) fn ring_reading(gpu: &Gpu, ring: Ring) -> (Option<f64>, String) {
    let percent = |v: Option<f64>| v.map(|v| (v / PERCENT_MAX).clamp(0.0, 1.0));
    let whole = |v: Option<f64>, unit: &str| {
        v.map_or_else(|| MISSING.to_owned(), |v| format!("{v:.0} {unit}"))
    };
    match ring {
        Ring::Load => (percent(gpu.usage), whole(gpu.usage, "%")),
        Ring::Vram => {
            let used = gpu.vram_used_bytes.map(u64_to_f64);
            let total =
                gpu.vram_total_bytes.map(u64_to_f64).filter(|t| *t > 0.0);
            let fraction =
                used.zip(total).map(|(u, t)| (u / t).clamp(0.0, 1.0));
            let text = match (used, total) {
                (Some(u), Some(t)) => {
                    format!(
                        "{:.1}/{:.1} GB",
                        u / BYTES_PER_GB,
                        t / BYTES_PER_GB
                    )
                }
                _ => MISSING.to_owned(),
            };
            (fraction, text)
        }
        Ring::Temp => {
            let max = gpu.temp_max_c.unwrap_or(TEMP_MAX_FALLBACK);
            let fraction = gpu
                .temp_c
                .map(|t| ((t - TEMP_MIN) / (max - TEMP_MIN)).clamp(0.0, 1.0));
            (fraction, whole(gpu.temp_c, "°C"))
        }
        Ring::Power => {
            (percent(gpu.power_percent), whole(gpu.power_percent, "%"))
        }
        Ring::Fan => {
            let rpm = gpu.fan_rpm.map(f64::from);
            let max = gpu.fan_max_rpm.map_or(FAN_MAX_FALLBACK, f64::from);
            let fraction = rpm.map(|r| (r / max).clamp(0.0, 1.0));
            (fraction, whole(rpm, "rpm"))
        }
    }
}

/// `NVIDIA GeForce GTX 1070 Ti` → (`GTX`, `1070 Ti`). Names without a
/// known series come back as ("", the name minus its vendor).
pub fn split_gpu_name(name: &str) -> (String, String) {
    const VENDORS: [&str; 5] = [
        "NVIDIA GeForce ",
        "NVIDIA ",
        "AMD Radeon ",
        "AMD ",
        "Intel(R) ",
    ];
    const SERIES: [&str; 5] = ["RTX", "GTX", "GT", "RX", "Arc"];
    let short = VENDORS
        .iter()
        .find_map(|vendor| strip_prefix_ignore_case(name, vendor))
        .unwrap_or(name);
    if let Some((first, rest)) = short.split_once(' ')
        && SERIES.iter().any(|s| s.eq_ignore_ascii_case(first))
        && !rest.trim().is_empty()
    {
        return (first.to_ascii_uppercase(), rest.trim().to_owned());
    }
    (String::new(), short.to_owned())
}

/// `text` without `prefix`, compared ignoring ASCII case.
pub(super) fn strip_prefix_ignore_case<'a>(
    text: &'a str,
    prefix: &str,
) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| text.get(prefix.len()..))
        .flatten()
}

/// A network rate as the wallpaper shows it: "<1 MBPS" under 1 Mbps,
/// one decimal under 100 Mbps, whole numbers above.
pub fn format_rate(kbps: f64) -> String {
    let mbps = kbps / KBPS_PER_MBPS;
    if mbps < 1.0 {
        "<1 MBPS".to_owned()
    } else if mbps < WHOLE_MBPS_FROM {
        format!("{mbps:.1} MBPS")
    } else {
        format!("{mbps:.0} MBPS")
    }
}

/// How to group `threads` columns into cores: Windows' layout when it
/// fits the readings, else pairs (or singles for an odd count).
pub(super) fn core_layout(
    cores: &[Vec<usize>],
    threads: usize,
) -> Vec<Vec<usize>> {
    let fits = !cores.is_empty()
        && cores.iter().flatten().all(|&index| index < threads);
    if fits {
        return cores.to_vec();
    }
    let per_core = if threads.is_multiple_of(THREADS_PER_CORE) {
        THREADS_PER_CORE
    } else {
        1
    };
    (0..threads)
        .collect::<Vec<_>>()
        .chunks(per_core)
        .map(<[usize]>::to_vec)
        .collect()
}

/// Points the rounded graph line adds per reading when readings are
/// `step` units apart: enough for a smooth curve, at most
/// [`NET_CURVE_MAX_STEPS`].
pub(super) fn curve_steps(step: f64) -> u32 {
    let mut steps = 1;
    while steps < NET_CURVE_MAX_STEPS
        && step / f64::from(steps) > NET_CURVE_STEP
    {
        steps = steps.saturating_add(1);
    }
    steps
}

/// A rounded line through `points` (sorted left to right), with `steps`
/// points per segment. The curve is monotone between neighbouring
/// points (Fritsch-Carlson tangents), so it never overshoots a peak or
/// dips below the baseline.
pub(super) fn round_line(points: &[(f64, f64)], steps: u32) -> Vec<(f64, f64)> {
    let slopes: Vec<f64> = points
        .windows(2)
        .map(|pair| match pair {
            [a, b] if b.0 - a.0 > f64::EPSILON => (b.1 - a.1) / (b.0 - a.0),
            _ => 0.0,
        })
        .collect();
    let (Some(&first), Some(&last)) = (slopes.first(), slopes.last()) else {
        return points.to_vec();
    };
    // A tangent per point: the harmonic mean of the slopes either side,
    // or flat at a peak or valley.
    let tangents: Vec<f64> = std::iter::once(first)
        .chain(slopes.windows(2).map(|pair| match pair {
            [a, b] if a * b > 0.0 => 2.0 * a * b / (a + b),
            _ => 0.0,
        }))
        .chain(std::iter::once(last))
        .collect();
    let per_segment = usize::try_from(steps).unwrap_or(1);
    let mut curve =
        Vec::with_capacity(points.len().saturating_mul(per_segment));
    curve.extend(points.first());
    for (pair, tangent) in points.windows(2).zip(tangents.windows(2)) {
        if let ([a, b], [ta, tb]) = (pair, tangent) {
            let h = b.0 - a.0;
            for i in 1..=steps {
                let t = f64::from(i) / f64::from(steps);
                let (t2, t3) = (t * t, t * t * t);
                let y = (2.0 * t3 - 3.0 * t2 + 1.0) * a.1
                    + (t3 - 2.0 * t2 + t) * h * ta
                    + (3.0 * t2 - 2.0 * t3) * b.1
                    + (t3 - t2) * h * tb;
                curve.push((a.0 + h * t, y));
            }
        }
    }
    curve
}

/// The part of `points` (sorted left to right) between `x0` and `x1`,
/// with points added where the line crosses each edge.
pub(super) fn clip_x(
    points: &[(f64, f64)],
    x0: f64,
    x1: f64,
) -> Vec<(f64, f64)> {
    let at = |a: (f64, f64), b: (f64, f64), x: f64| {
        let span = b.0 - a.0;
        let t = if span.abs() > f64::EPSILON {
            (x - a.0) / span
        } else {
            0.0
        };
        (x, a.1 + (b.1 - a.1) * t)
    };
    let mut out = Vec::with_capacity(points.len());
    for pair in points.windows(2) {
        let [a, b] = pair else {
            continue;
        };
        if b.0 < x0 || a.0 > x1 {
            continue;
        }
        if out.is_empty() {
            out.push(if a.0 < x0 { at(*a, *b, x0) } else { *a });
        }
        out.push(if b.0 > x1 { at(*a, *b, x1) } else { *b });
    }
    if points.len() == 1 {
        out.extend(points.iter().filter(|p| p.0 >= x0 && p.0 <= x1));
    }
    out
}

/// The RAM bar under the RAM text, a column wide: a dim track filled to
/// `fraction` (0 to 1), split into a section per stick in the
/// wallpaper's colours (one section when the count is unknown).
pub(super) fn draw_ram_bar(
    pen: &mut Pen<'_, '_>,
    fraction: f64,
    modules: usize,
) {
    let sections = modules.max(1);
    let count = count_to_f64(sections);
    let section_w = (COLUMN_W - RAM_BAR_GAP * (count - 1.0)) / count;
    let filled = fraction.clamp(0.0, 1.0) * COLUMN_W;
    let colors = STICK_COLORS.iter().cycle();
    for (index, color) in (0_u32..).zip(colors).take(sections) {
        let x0 = f64::from(index) * (section_w + RAM_BAR_GAP);
        let area = Area {
            x0,
            y0: RAM_BAR_TOP,
            x1: x0 + section_w,
            y1: RAM_BAR_TOP + RAM_BAR_H,
        };
        pen.fill(
            area,
            Paint {
                color: INK,
                alpha: TRACK,
            },
        );
        let fill_to = filled.min(area.x1);
        if fill_to > x0 {
            let fill = Area {
                x1: fill_to,
                ..area
            };
            pen.fill(
                fill,
                Paint {
                    color: *color,
                    alpha: 1.0,
                },
            );
        }
    }
}
