# Measurements

What was measured, and what it taught. Newest last.

Milestone 1 (23 Oct 2026, release build, both monitors):

| Render mode | Working set | Private | CPU | Threads |
| --- | --- | --- | --- | --- |
| GDI | 6.9 MB | 1.1 MB | 0% | 1 |
| Direct2D, CPU | 115.5 MB | 106 MB | 0% | 15 |
| Direct2D, GPU | 34.7 MB | 107 MB | 0% | 34 |

Direct2D keeps a buffer the size of each monitor, so it must not be used
for full-monitor windows. Paint backgrounds with GDI; draw widgets in
windows (or buffers) sized to the widget. The Direct2D modes were removed
in milestone 2.

Milestone 2 (23 Oct 2026, release build, 60 s, sensors every second):
13.5 MB working set, 6.4 MB private, 0.07% of the CPU (0.86% of one
core), 3 threads, no GPU driver. The PDH libraries account for most of
the growth from milestone 1. Readings match the old PerformanceMonitor
service (GPU, SSD, RAM, network exactly; CPU within a few points, since
the two can't sample the same instant).

Milestone 3 (23 Oct 2026, release build, 60 s, widgets on both
monitors): 15.8 MB working set (just over the 15 MB target), 8.5 MB
private, 0.07% CPU (0.81% of one core), 3 threads, no GPU driver. The
widget buffers are ~3 MB (2 MB at 4K); most of the rest is the PDH
libraries. The first version cost 0.25% CPU until polylines only
visited pixels near each segment and arcs only their band.

Milestone 4 (23 Oct 2026, release build, 60 s, default config): 16.0 MB
working set, 8.8 MB private, 0.08% CPU, exe 417 KB (was 240 KB; serde +
toml). Anchors, live reload and error reporting were tested on the
upper monitor with a test config; plugging monitors in and out hasn't
been tested on real hardware yet (it goes through the same
WM_DISPLAYCHANGE rebuild).

Milestone 5 (23 Oct 2026, release build, 60 s, Discord + bot in 9
servers following 34 friends): 17.6 MB working set, 8.9 MB private,
0.1% CPU, exe 760 KB. Tested live: sign-in with a stored token, tabs and
clicks, the server list and a server's channels, FRIENDS with real
presences and avatars. Not yet tested live: being in a call (speaking
rings, camera badges) and opening a notification, since that needs a
call or a message to arrive.

Milestone 6 (23 Oct 2026, release build): the tray icon adds about
1.2 MB working set and 0.4-0.8 MB private (shell32's notification-area
DLLs). Default config: 18.7 MB working set, 9.6 MB private, 0.07% CPU.
With Discord + bot while in a call: 28.1 MB working set, 12.8 MB
private, 0.12% CPU; the milestone 5 build measured 27 MB / 12 MB under
the same conditions, so the call, not the tray, is most of that (to
look into). Exe 768 KB, release zip 397 KB. Tested live: tray menu,
Start with Windows on and off (Run value written and removed), Quit.

After milestone 6 (23 Oct 2026, release build, 60 s, panel on both
monitors, no Discord): repainting everything 30 times a second cost
0.79% CPU (60: 1.7%) against 0.17% at once a second, with no RAM
change. With the 0.3 s glide (about 9 frames per reading) and
update-region repaints: 0.28% CPU, 18.7 MB working set. The RAM bar
has a section per stick, counted from SMBIOS type 17 entries.

CPU and network twice a second (23 Oct 2026, same setup): 0.31% CPU
against 0.20% for everything once a second, measured back to back.
Reading everything twice a second cost 0.82%.

Visualizer (24 Oct 2026, release build, 45 s runs, PC locked so the
numbers are noisy): panel only 0.43-0.49% CPU; panel + visualizer in
silence 0.40% (no frames, audio thread asleep); panel + a test build
feeding fake music every frame 0.34-0.58%, so the bars cost about 0.1%
or less. Memory +3.5 MB working set, +1 MB private (Windows audio DLLs,
3 more threads). Not yet watched live with real music.

Where animation time goes (24 Oct 2026, release build, 4K at size
0.9, panel + visualizer + Discord, music playing): 130-250 ms of
main-thread time a second, almost all of it `WM_PAINT`. A shared
timer for the glide and visualizer was tried and dropped: it halved
the paints (~125 to ~68 a second) but not the time, measured back to
back, since the cost is pixels drawn, not paints. Per part of a glide
frame (`cargo test --release bench_glide -- --ignored --nocapture`):
CPU columns 315 us, network graph 113, each GPU's rings ~200, RAM
bar 72; an empty-clip draw is 2 us, so it's pixel work, ~7 ns a
pixel. Skipping panel blocks outside the clip (`Pen::reaches`) gave
9%, and writing opaque fully-covered pixels straight in
(`Canvas::fill_rect`) took the CPU columns to 236 us: 965 to 820 us a
frame overall. Then rectangles were snapped to whole pixels
(`snap_area`; line weights rounded to whole pixels) so they have no
partly covered pixels, and `fill_rect` reuses its last blend when the
pixel underneath and the strength repeat (translucent outlines over
the background): CPU columns 57 us, RAM bar 11, 572 us a frame. Edges
round independently, so at 1080 columns and gaps can differ by a
pixel. What's left: the rings' arcs (~200 us per GPU, smoothed by
nature, ~16 fps) and the network graph (~100 us, ~32 fps).

CPU spikes that weren't (24 Oct 2026): Task Manager and the governor
showed Wallflex jumping to 3-5% every few minutes, and the governor
kept stepping down to normal for 10-20 s. Per-thread times said the
main thread, but no message handler, sent or posted, was busy then.
`GetProcessTimes`/`GetThreadTimes` (and Task Manager) charge a whole
15.6 ms clock tick to the thread running when it lands, and the frame
timers wake Wallflex right on the ticks. Side by side with
`QueryThreadCycleTime`: busy seconds read 270-390 ms sampled against
92-102 ms of cycles. `CpuMeter` now divides `QueryProcessCycleTime` by
the timestamp counter (`_rdtsc`; Windows counts thread cycles in its
units). To measure Wallflex from outside, use cycle counts (Process
Explorer) rather than Task Manager's CPU column.

Transparent and picture backgrounds (24 Oct 2026, release build, 45 s,
panel + visualizer on the 4K monitor, music playing): colour 32.2 MB
working set, 12.3 MB private, 0.60% CPU; transparent 37 MB, 12.1 MB
private, 0.38% CPU (noisy; no worse). A picture adds almost nothing
once painted (peak private while decoding stayed under 13 MB).

Smoother smooth mode (24 Oct 2026): CPU and network four times a
second, CPU glides lasting until the next reading, ring/RAM glides a
full second, and the network graph sliding between readings with its
scale easing. First try cost 3.4-3.9% CPU once the graph filled (the
governor kept stepping down): `Canvas::polyline` visits the line's
whole bounding box, so the graph now uses `graph_line` (per column);
and each group repaints at its own rate (`Pace`: columns ~64 fps,
graph ~32, rings/RAM ~16) and only while it moves. Result: 1.02% CPU
over 75 s with a full graph, no step-downs. Profile repaints by timing
`render` per part when this needs revisiting.

Lighter (30 Dec 2026, release build): the user's neon setup (two
monitors, visualizer player, hologram TV) used 23% of one core. The cost
was blending pixels in `canvas.rs`, not the number of paints: `f64`
rounding, `hypot`, bilinear sampling in floats, and `opt-level = "s"`.
With integer sampling, solid spans filled directly, text kept between
frames and `opt-level = 3`, a sound frame went from 4.2 to 1.4 ms, and
from 64 to 32 a second. Measure with `WALLFLEX_BENCH=<config.toml> cargo
test --release --bin wallflex bench_setup -- --ignored --nocapture`. The
player, hidden: GPU 1.5% to 0, private memory 547 to 436 MB, CPU 14.6%
to 10.9% of a core, still playing.

Lava lamp (31 Dec 2026, release build): 1.7 ms a frame for two lamps, one
on a 4K and one on an ultrawide monitor, so at 16 frames a second about 3%
of one core while both are lit and seen, and nothing otherwise
(`bench_setup`, "lava").

Every widget alone (2 Jan 2027, release build, 4K, size 1, Smooth, 12
threads; `bench_widgets`, drawing only), in percent of one core:

| Widget | Plain | Other looks |
| --- | --- | --- |
| CPU | 0.35 | 5.2 (hologram) to 12.4 (jelly) |
| Network | 0.32 | 5.9 to 14.1 |
| Two GPUs | 0.57 | 3.4 to 7.4 |
| Panel | 1.07 | 2.6 to 3.1 |
| Visualizer, with sound | 0.32 | 0.6 to 9.2 (turntable, deco and wood) |
| Clock | | 0.01 to 0.59 |
| Lava lamp, lit | | 1.9 |

The look costs far more than the widget: a pane is drawn again under every
glide frame. Keeping it between frames, as the panel's monitors keep their
picture, would be the next thing to save. A full reading took 3.0 ms and a
quick one 0.6 ms, about 0.5% of a core altogether, once for all widgets.

Players that work music apps (2 Jan 2027, release builds, the user's setup:
two monitors, pictures, 15 widgets; 25 s each, Apple Music open): no
measurable cost. Private memory 37.7 MB before and 36.8 after, working set
99 and 112 MB, CPU 0.45% and 0.26% of the whole. One sample each, and the
CPU depends on what's playing, so the differences are noise.
