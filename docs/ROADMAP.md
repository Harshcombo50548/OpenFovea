# Roadmap

**Now:** the benchmark can run a session. Next is comparing existing gaze models with it. Nothing tracks an eye yet.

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
| 3. Stays accurate | Calibration with head movement, recovery after a camera bump, small corrections while in use | It beats every tracker from stage 1 with free head movement, and recovers from a bump within 2 seconds |
| 4. More cameras | Other places for the phone, such as on top of the screen, then 1080p webcams | The error is measured for each of them, with the same person and screen |
| 5. Every setup | 720p webcams, difficult light, glasses, several monitors, slower PCs | Results from at least five people, then a stable release |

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
