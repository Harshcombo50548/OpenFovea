<p align="center">
  <img src="docs/images/banner.svg" width="100%" alt="OpenFovea, open source eye tracking: a dithered eye looks around next to the name">
</p>

**Open source eye tracking for the camera you already have.** OpenFovea works out where you look on your screen and shows it as an overlay on top of your games and apps.

> [!NOTE]
> **Early stage.** The privacy checks, the benchmark and the calibration that follows the head are in place. The app cannot track an eye yet. The first numbers from a test setup and what comes next are in the [roadmap](docs/ROADMAP.md).

## Goals

- **Accurate, also after you move.** Most webcam trackers lose their calibration when the head turns or the camera gets bumped. OpenFovea is designed to track the eyes, the head and the camera position in 3D, so it can correct itself.
- **Fast.** Rust and small neural networks on the CPU, so the graphics card stays free for games.
- **Eyes only.** No face is ever recorded, and the app has no network code. See [PRIVACY.md](PRIVACY.md).
- **Ordinary cameras.** No infrared hardware needed.

## How it will work

```
camera frame, in memory only
  -> find the eyes and the head position
  -> keep a narrow strip across the eyes, wipe the rest
  -> neural network: gaze direction
  -> 3D geometry of eye, head and screen: point on the screen
  -> smoothing that tells a quick jump from a steady look
  -> overlay
```

## What to expect

No published result with an ordinary camera at desk distance is reliably better than about 1 degree. That is about 1.1 cm on a screen 65 cm away. The aim is to get close to it and stay there while you move. Every accuracy claim here comes with a measurement or is marked as a target.

## Build

Windows 10 or 11 and Rust 1.90 or newer:

```
cargo build --workspace
cargo test --workspace
```

## Documentation

- [Roadmap](docs/ROADMAP.md): stages, targets and known limits
- [Decisions](docs/DECISIONS.md): what is settled, and what still has to be proven
- [Measuring accuracy](docs/BENCHMARK.md): how results are compared
- [Research](docs/research/): other trackers, published accuracy and the technical options, with sources

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md) first. Never post pictures of faces or eyes, your own included.

## Using it in your project

Use the code in anything, paid products included. Pass on the [licence](LICENSE) and the [NOTICE](NOTICE) file with it.

A visible line in an about screen, the credits or a README is not required, but very welcome:

```
Eye tracking by OpenFovea - https://github.com/Harshcombo50548/OpenFovea
```

## Licence

[Apache-2.0](LICENSE)
