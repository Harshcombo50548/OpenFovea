# Roadmap

**Now:** a small gaze network of the project's own, which already runs in Rust and still needs more recordings to learn from, and a faster way from the phone to the PC. The app itself does not track anything yet.

## Goal

An eye tracker for ordinary cameras that stays accurate when the head moves or the camera gets bumped, runs fast enough to forget about, and shows up as an overlay on top of games and apps.

Small open trackers already do well with the head still. The best one found reports 2-3 cm of error upright and 4-8 cm with head movement ([comparison](research/open-source.md)). The second number is the one to beat.

## Stages

Each stage ends with a measured result, and the pass mark is written down before the first run.

| Stage | What gets built | Done when |
|---|---|---|
| 0. Foundation | Privacy rules enforced by types and tests, project structure, research | Done |
| 1. Benchmark | [Error measurement](BENCHMARK.md) and a comparison of existing gaze models on the same recordings | One model is picked, with a median error under 3 degrees and the head still |
| 2. First preview | Camera capture from a phone over USB, the picked model in Rust, one-minute calibration, gaze overlay | Someone else can run it, and its measured error is in the README |
| 3. Stays accurate | Calibration with head movement, a camera that can stand anywhere, recovery after a bump, small corrections while in use | It beats every tracker from stage 1 with free head movement, and recovers from a bump within 2 seconds |
| 4. Any camera | Other places for the phone, such as on top of the screen, then 1080p webcams, and settings the app finds by itself | The error is measured for each of them, with the same person and screen |
| 5. Every setup | 720p webcams, difficult light, glasses, several monitors, slower PCs | Results from at least five people, then version 1.0 |

## Checkpoints

Stage 2 ends with a preview. The first version, v0.1, is out when every box of stages 1 to 3 is ticked. Stage 3 goes on after that with recovery from a bump. Stages 4 and 5 lead to version 1.0.

Every step between the camera and the overlay ends up as the project's own code or network, as long as that makes it faster or more accurate. Something borrowed may stay where an own version would save less than 2 ms.

A box is ticked by a merged change or by a measurement on new recordings, and its pass mark is not moved to make it fit.

### Stage 1: Benchmark

- [x] Error in degrees, tested on generated gaze
- [x] A session with 20 targets, run from start to result
- [x] First gaze model measured
- [ ] Head angle from a low camera: within 3 degrees
- [x] Second gaze model measured on the same recordings
- [ ] Five sessions on different days, two of them kept aside for the final check
- [ ] One model picked
- [x] Own eye network: at most 0.2 degrees behind the borrowed one, in two new sittings

### Stage 2: First preview

- [x] Privacy limits for the eye picture
- [ ] Eye picture on the PC: at most 30 ms after it was taken, 60 times a second
- [ ] Gaze model in Rust: same numbers as the original, at most 3 ms a picture
- [ ] Own finder for the eye corners: keeps the eyes while the head moves, at most 3 ms a picture
- [ ] Taken to gaze known: at most 40 ms
- [ ] Calibration in under a minute
- [ ] Gaze overlay on top of windowed games
- [ ] App with a window: pick the camera, calibrate, turn the overlay on and off
- [ ] Installer, and a release someone else has run

### Stage 3: Stays accurate

- [ ] Head still: at most 1.0 degrees
- [ ] Head still in the dark: at most 1.5 degrees
- [ ] Head moving: at most 1.3 degrees
- [ ] Sitting to the side: at most 1.5 degrees
- [ ] At the very edge of the screen: at most 1.5 degrees
- [ ] New sitting without a new calibration: at most 3.0 degrees
- [ ] Camera moved, then five dots: at most 2.0 degrees
- [ ] Eyes lost in at most 1.2% of the pictures
- [ ] Following a moving dot: measured error and delay, with a goal set after the first five recordings

### Stage 4: Any camera

- [ ] The app works out the settings of a camera by itself: picture size, speed, zoom and exposure
- [ ] Phone below, on top of and beside the screen, with the error measured for each place
- [ ] Three phones and three webcams tested, with the results in a list others can add to
- [ ] Settings that worked for a camera ship with the app, so nobody has to find them twice

### Stage 5: Every setup

- [ ] Measured with five people
- [ ] App 1.0: installed, set up and in use without help
- [ ] Version 1.0, taken to gaze known: at most 20 ms, with a camera that gives 120 pictures a second
- [ ] Version 1.0, finding the eye corners: at most 1.7 ms a picture
- [ ] Version 1.0, head still: at most 0.5 degrees
- [ ] Version 1.0, head moving: at most 0.7 degrees
- [ ] Version 1.0, sitting to the side: at most 0.8 degrees
- [ ] Version 1.0, new sitting without a new calibration: at most 1.5 degrees

All errors are medians, measured [this way](BENCHMARK.md). The goals are targets, not promises. They were tightened on 26.12.28, before any of them was reached, and those for speed and lost eyes again on 26.12.29.

The way to 40 ms is a sum of parts: 30 for the picture to reach the PC, 3 for finding the eyes and 3 for the project's own gaze network. The first two still have to be shown. The 20 ms of version 1.0 leave about 15 for the picture to reach the PC.

### First measurements

One person, one evening, a phone camera below the screen, a borrowed model taught with 13 dots and checked on 20 others. A first look, not a result about people in general.

The second column is the same model with its [direction followed in space](DECISIONS.md#still-to-be-proven) and steadied while the eyes rest. Both columns come from the same recordings. [New ones](#what-each-step-adds) point the same way.

| | Model alone | Followed in space | 95% within |
|---|---|---|---|
| Head still | 1.10 deg | 1.03 deg | 3.4 deg |
| Head moving | 1.74 deg | 1.25 deg | 4.6 deg |
| Sitting to the side | 2.87 deg | 1.99 deg | 5.4 deg |
| Head still in the dark | 1.78 deg | 1.36 deg | 3.4 deg |
| New sitting, old calibration | 9.4 deg | 9.1 deg | 10.8 deg |

From taking a picture to knowing the gaze: 131 ms on average. With a [faster link](research/stack.md#4-phone-as-a-camera) and the network in another runtime it should be about 63 ms. That is a sum of parts measured one by one. On real eyes it was 103 ms in a first run of 24 seconds, then 80 ms over one minute and 88 ms over five: 40 for the picture to reach the PC, 16 for finding the eyes and 31 for the borrowed gaze model.

### What each step adds

The borrowed model again, median error in degrees. The first day is where the steps were worked out, the second one was new to them:

| | Model alone | Followed in space | Steadied too |
|---|---|---|---|
| 26.12.27, head still, light and dark | 1.44 | 1.46 | 1.20 |
| 26.12.27, head moving | 1.74 | 1.56 | 1.25 |
| 26.12.27, sitting to the side | 2.87 | 2.04 | 1.99 |
| 26.12.28, head still | 3.38 | 2.72 | 2.71 |
| 26.12.28, head moving | 1.02 | 0.81 | 0.72 |
| 26.12.28, sitting to the side | 5.45 | 4.64 | 4.69 |
| 26.12.28, phone nudged | 3.10 | 2.38 | 2.27 |

The rows of 26.12.28 are means of two takes. In one of its two takes with the head still, the model alone was better (1.15 against 1.49). To the side and with the phone nudged the last column differs from the [first test](#first-test-on-new-recordings) of the same takes, 4.69 against a mean of 4.52 and 2.27 against 2.23, because that test was scored before the level direction for eyes off the middle was made exact.

Carrying the tilt of the head along was tested with the project's own network on 26.12.27: from 2.02 to 1.82 with the head moving and from 2.47 to 2.17 sitting to the side. That network had seen the same places on the screen in other sittings, so these errors may be too good, and it was another training run than the ones below. The borrowed network does better with the eyes turned back upright: 1.53 against 1.74 on dots left out of the calibration, 13 dots in each of five recordings of 26.12.27 with the head still.

### The project's own network

Small enough for the app: about 4 ms a picture on one thread, cutting included, against 40 ms for the borrowed one. It first learns from rendered eyes, then from the same person's other sittings. Tested on a sitting it never saw, in two training runs that differ only by chance:

| | Borrowed model | Own network |
|---|---|---|
| Head still | 1.03 deg | 1.03 and 1.20 deg |
| Head moving | 1.25 deg | 1.25 and 1.61 deg |
| Sitting to the side | 1.99 deg | 2.88 and 3.63 deg |
| Head still in the dark | 1.36 deg | 1.70 and 1.91 deg |

So it comes close when sitting in the middle and is still behind everywhere else. The targets were at the same places in every sitting. With half of the places kept out of the training, it missed them by 2.04 deg and the others by 1.95, so little of this is learned by heart. No model is picked yet. With it, taking a picture to knowing the gaze should be about 50 ms, again only a sum.

### First test on new recordings

26.12.28, the same person in daylight. Everything was fixed beforehand: both models, their settings and the pass marks. One sitting, every part twice, each with a calibration of its own:

| | Borrowed model | Own network |
|---|---|---|
| Head still | 3.86 and 1.57 deg | 2.49 and 0.82 deg |
| Head moving | 0.68 and 0.75 deg | 1.03 and 0.86 deg |
| Sitting to the side | 4.67 and 4.37 deg | 4.09 and 2.64 deg |
| Phone nudged, no new calibration | 1.83 and 2.62 deg | 2.38 and 2.91 deg |
| Mean of the four | 2.76 and 2.33 deg | 2.50 and 1.81 deg |

- With the head moving both stay under the goal, and the own network is ahead on average. A second sitting has to confirm it before a box is ticked.
- Most of the error is one shift for the whole recording. Head still, first time: the head was held 12 degrees further up or down than in the calibration. To the side: 17 to 19 cm away from it, about 0.2 degrees for every cm. That is what comes next.
- Teaching the own network with these recordings as well did not help on an older sitting it never saw (1.82 deg on the dots left out of the calibration, was 1.84).

### More new sittings

The same person and the same two models. Each sitting has a calibration of its own. The fifth and the sixth are from the next morning, in bright daylight. There every part was recorded twice, each time with a new calibration:

| | Borrowed model | Own network |
|---|---|---|
| Second sitting, head moving | 2.01 deg | 1.19 deg |
| Third sitting, head still | 1.37 deg | 1.40 deg |
| Fourth sitting, head still | 1.57 deg | 1.51 deg |
| Fifth sitting, head still | 3.17 and 0.69 deg | 1.20 and 0.70 deg |
| Sixth sitting, head still | 2.40 and 0.71 deg | 1.36 and 0.65 deg |
| Sixth sitting, head moving | 2.76 and 1.63 deg | 1.12 and 0.84 deg |
| Sixth sitting, to the side | 4.69 and 6.00 deg | 2.88 and 4.15 deg |
| Sixth sitting, phone nudged, no new calibration | 4.28 and 1.89 deg | 4.45 and 1.90 deg |

With the first sitting above, the own network is never more than 0.2 degrees behind on average, so that box is ticked. Following a slowly moving dot it is 0.19 degrees behind on average over four takes (1.56 against 1.37), following a fast one 0.07 over five (1.58 against 1.51). Other people are still missing, and so are more days.

Over the four parts of the sixth sitting the own network is at 2.45 and 1.88 degrees, the borrowed one at 3.53 and 2.56. In both sittings the second round was better than the first with the head still, 0.70 and 0.65 against 1.20 and 1.36, so the first calibration after sitting down is not yet as good as it could be.

The first version of this table gave 1.05 and 0.65 degrees for the first take of the fifth sitting. It had been scored with the calibration of the second round, which was recorded after it.

With nothing but calibrations from older sittings, the own network was 1.39 and 1.30 degrees off in the fifth sitting and 1.12 and 1.33 in the sixth. In the ones before it was 1.90 to 3.12 with the head still.

### Calibrating with a moving dot

Until now the calibration learned from resting dots only. A dot that moves over the whole screen gives a known target in every picture. Each such picture counts a third of a resting one, and the eye is taken to be 50 ms behind the dot. Own network, last three sittings:

| | Resting dots | Resting and moving |
|---|---|---|
| Checks, three takes | 1.35 deg | 1.23 deg |
| Following a fast dot, four takes | 1.62 deg | 1.29 deg |

No take got more than 0.15 degrees worse. The moving dot alone, 21 to 23 seconds of it, gave 1.59 degrees on the same checks.

The fifth and the sixth sitting were new to all of this:

| | Resting dots | Resting and moving |
|---|---|---|
| Head still or moving, six takes | 0.98 deg | 0.88 deg |
| Following a fast dot, four takes | 1.43 deg | 1.19 deg |
| To the side and phone nudged, four takes | 3.34 deg | 3.26 deg |

One take got 0.17 degrees worse. It hardly helps against a changed seat or a moved phone, which are the largest errors now.

## Targets

Estimates, not results. Calibrated, no glasses, about 65 cm from the screen:

| Camera | Head fairly still | Moving freely |
|---|---|---|
| 720p webcam | 1.5-2.0 deg | 2-3 deg |
| 1080p webcam | 1.0-1.5 deg | 1.5-2 deg |
| Phone main camera | 0.7-1.0 deg | 1.0-1.5 deg |

Speed: under 5 ms of processing per frame on the CPU.

## Known limits

- No published result with an ordinary camera at desk distance is reliably better than about 1 degree.
- Recovery from a camera bump has no published example to build on.
- The overlay works over windowed and borderless games, not exclusive fullscreen.
- Windows only at first.
