# Measuring accuracy

How accuracy gets measured, so that two results can be compared. `crates/bench` shows the targets, reads a tracker's output and prints the result. There is no tracker in this repository yet, so it needs one from outside.

## Error

- The error is the angle at the eye between the target and the measured gaze point: `atan2(|(t - e) x (g - e)|, (t - e) . (g - e))`, with target `t`, gaze point `g` and eye position `e` as 3D points in cm. At 65 cm, 1 degree is 1.13 cm in the middle of the screen.
- The common shortcut `2 * atan((offset / 2) / distance)` only holds straight ahead. In the corner of a 27 inch screen at 65 cm it reads a sideways offset about 25% too high.
- Say how the eye position was measured. With a moving head it changes during the run.

## What to report

- The median and the 95th percentile of the error, over all samples that count.
- The median error per screen region. The screen is split into 3 by 3 regions, and the position of the target decides which one a sample belongs to. A region holds only 1 to 4 of the 20 targets, so its median from one session is rough.
- Precision as both RMS-S2S and SD, [as defined by Niehorster 2020](https://pmc.ncbi.nlm.nih.gov/articles/PMC7725698/): the root mean square of the angle from one sample to the next, and of the angle to the mean gaze point. Both are worked out per target, and the median over the targets is reported. Two samples with a lost one between them are not neighbours, so that jump is left out of RMS-S2S.
- The two can rank trackers differently, and heavy smoothing makes RMS-S2S look good. RMS-S2S also depends on the frame rate, so it only compares trackers that run at the same one.
- Lost samples, filtering, viewing distance, screen size, camera, and whether the head was free.

[Dunn 2023](https://par.nsf.gov/servlets/purl/10504457) lists what a gaze study should report.

## What a tracker sends

Any tracker can be measured if it writes one line of text per sample: `time_ms,x_px,y_px`.

```
81234.5,1280,720
81251.2,,
81267.9,1291.5,716
```

- `time_ms` is the Windows performance counter in milliseconds, in Python `time.perf_counter() * 1000`. It may repeat but never run backwards.
- `x_px` and `y_px` are physical pixels from the top left corner of the screen. A point outside the screen is fine.
- A lost sample keeps its time and leaves the other two empty, as in the second line. Leaving the whole line out hides the loss.
- Anything else stops the run with the line number: a header, a space, an empty line, NaN, or only one coordinate.

The eye is assumed to stay straight in front of the screen centre at the given distance. Samples outside the time that counts are ignored, lost ones included. A target without a single gaze point is counted and shown above the error, because the error cannot include it.

## Running a session

```
<tracker> | cargo run -p openfovea-bench -- <screen> <width_cm> <height_cm> <distance_cm>
```

Without the four numbers it lists the screens. The targets appear once the tracker has sent its first sample. A session has 20 of them and takes about 41 seconds. Esc ends it without a result, and so does a click into another window.

- Show each target for 2 seconds and use the samples from 800 to 1800 ms.
- The time a target appeared is the first refresh of its screen after Windows picked up the picture. It can be one refresh off, and the delay of the monitor itself is not included.
- Validate on points that were not used for calibration, edges and corners included.
- Cover a still head, head turns, 10 cm shifts, a camera bump, glasses, dim light and side light, and check again after 3, 10 and 30 minutes without recalibrating.

## Comparing two trackers

- Same person, camera and screen, alternating, at least five sessions each.
- Set the pass mark before the first run, and keep some sessions aside for one final check.

One session is not enough. In a simulation of a 1.2 against a 1.5 degree tracker with 20 targets, the worse one won 16-29% of single sessions, and 3-16% after five.
