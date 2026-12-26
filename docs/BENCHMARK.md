# Measuring accuracy

How accuracy gets measured, so that two results can be compared. The benchmark itself is not built yet. This is what it follows.

## Error

- The error is the angle at the eye between the target and the measured gaze point: `atan2(|(t - e) x (g - e)|, (t - e) . (g - e))`, with target `t`, gaze point `g` and eye position `e` as 3D points in cm. At 65 cm, 1 degree is 1.13 cm in the middle of the screen.
- The common shortcut `2 * atan((offset / 2) / distance)` only holds straight ahead. In the corner of a 27 inch screen at 65 cm it reads a sideways offset about 25% too high.
- Say how the eye position was measured. With a moving head it changes during the run.

## What to report

- The median, the 95th percentile and the error per screen region.
- Precision as both RMS-S2S and SD. They can rank trackers differently, and heavy smoothing makes RMS-S2S look good.
- Lost samples, filtering, viewing distance, screen size, camera, and whether the head was free.

[Dunn 2023](https://par.nsf.gov/servlets/purl/10504457) lists what a gaze study should report.

## Running a session

- Show each target for 2 seconds and use the samples from 800 to 1800 ms.
- Validate on points that were not used for calibration, edges and corners included.
- Cover a still head, head turns, 10 cm shifts, a camera bump, glasses, dim light and side light, and check again after 3, 10 and 30 minutes without recalibrating.

## Comparing two trackers

- Same person, camera and screen, alternating, at least five sessions each.
- Set the pass mark before the first run, and keep some sessions aside for one final check.

One session is not enough. In a simulation of a 1.2 against a 1.5 degree tracker with 20 targets, the worse one won 16-29% of single sessions, and 3-16% after five.
