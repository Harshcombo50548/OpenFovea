# Open source eye trackers

Collected 26.12.26 from READMEs, issues and papers. None of these projects was run. Figures use different datasets and units, so the table is not a ranking. The problems listed are there to learn from: all of these projects are worth a look.

**Main finding:** BullsEye and SaccadeJS come with MIT weights and are the best starting point found. Neither holds up well under head movement and both run in a browser only. That is the gap: accuracy while moving, in a native overlay.

"NC data" means the code is open but the weights were trained on non-commercial data. `*` means not checked.

| Project | Method | Accuracy | Speed | Code / weights | Last push | Problems |
|---|---|---|---|---|---|---|
| [BullsEye](https://github.com/bigspinai/bullseye) | 5.19M-weight net on an eye strip + 3D geometry | [2-3 cm upright, 4-8 cm with head movement](https://arxiv.org/abs/2612.35215), self-reported | Not found | MIT / MIT, started from SaccadeJS | 26.12.22 | Browser only, more error away from upright |
| [SaccadeJS](https://github.com/jspsych/saccadejs) | 5.13M-weight net on an eye strip + ridge | [About 4% of the screen diagonal, N=200](https://github.com/jspsych/saccadejs-paper), about 2.4 deg if 27 inch at 65 cm | Real time for about a third of that study's participants | MIT / MIT, see [below](#bullseye-and-saccadejs) | 26.11.06 | Browser only, weaker with a tilted head |
| [WebGazer](https://github.com/brownhci/WebGazer) | Eye patches + ridge | 7.79 cm drifting to 11.62 ([paper](https://arxiv.org/html/2508.19544v1)) | 28-44 ms | GPLv3 | 26.02.24 | Head motion #2 (open since 2016), slows with clicks #354 |
| [GazeTracking](https://github.com/antoinelame/GazeTracking) | dlib + threshold* | None found | - | MIT / dlib model unchecked | 26.04.27 | Vertical #16, right gaze #49, no screen point #14 |
| [EyeTrax](https://github.com/ck-zhang/EyeTrax) | Landmarks + regression | [EMC-Gaze](https://arxiv.org/html/2603.12388v1): 2.92 deg still, 5.79 overall | 9.3 ms GPU | MIT / EMC weights not confirmed released | 26.02.24 | Drift after moving #19, jitter #7 |
| [EyeGestures](https://github.com/NativeSensors/EyeGestures) | Landmarks + regression | 100-190 px fresh, about 600 px in later sessions (#80) | - | GPL-3.0 | 26.10.12 | Calibration loss #80 |
| [WebEyeTrack](https://github.com/RedForestAI/WebEyeTrack) | Tiny CNN, up to 9 shots | 2.32 cm (GazeCapture) | 0.88 ms CPU | MIT / NC data | 26.12.16 | Preprocessing bug #5 |
| [GazeFollower](https://github.com/GanchengZhu/GazeFollower) | CNN, 32M images | [1.11 cm, N=31](https://doi.org/10.1145/3729410) | - | CC BY-NC-SA | 26.12.07 | Shipped model is the smaller 7M one |
| [OpenFace 2](https://github.com/TadasBaltrusaitis/OpenFace) / [3](https://github.com/CMU-MultiComp-Lab/OpenFace-3.0) | Eye landmarks* / multitask CNN | [9.10 / 2.56 deg](https://arxiv.org/html/2506.02891) MPIIGaze | v3: 38 ms CPU | v3 non-commercial; v2 text not read | 24.06.01 / 25.06.10 | Looking down flips #1031, weak vertical #969 |
| [L2CS-Net](https://github.com/Ahmednull/L2CS-Net) | ResNet50 | [3.92 deg MPIIGaze, 10.41 Gaze360](https://arxiv.org/abs/2203.03339) | 3-30 fps GPU (#34) | MIT / NC data | 24.02.02 | Demo preprocessing mismatch #21 |
| [UniGaze](https://github.com/ut-vision/UniGaze) | ViT | 5.40 deg claimed, 5.72 reproduced (#9) | See eyetrack | NC on both | 26.03.10 | Reproducibility #8 |
| [GazeTR](https://github.com/yihuacheng/GazeTR) | Transformer | Not verified | - | CC BY-NC-SA | 24.05.30 | No screen point #4 |
| [ptgaze](https://github.com/hysts/pytorch_mpiigaze_demo) | CNNs | 4.83-6.52 deg | - | MIT / NC data | 26.09.18 | About 20 deg pitch offset, yaw leak #19 |
| [MediaPipe](https://github.com/google-ai-edge/mediapipe) | 478 landmarks incl. iris | No gaze output | 3-5 ms CPU | Apache-2.0 / Apache-2.0 | 26.12.25 | Iris motion shifts face landmarks #1786, noisy iris #5210, jitter #4130 |
| [OpenSeeFace](https://github.com/emilianavt/OpenSeeFace) | MobileNetV3 landmarks | Eyes weaker than MediaPipe (README) | 44-68 fps on one core | BSD-2, gaze used MPIIGaze | 26.09.18 | - |
| [opentrack NeuralNet](https://github.com/opentrack/opentrack) | Head pose only | - | about 10 ms | ISC / NC data | 26.12.24 | Glasses #1490, yaw leaks into pitch #1634, filter lag #2152 |
| [eyeLike](https://github.com/trishume/eyeLike) | Image gradients | None | - | MIT | 19.03.31 | Closed eyes match brows and lashes #2 |

**Near-eye trackers (a different problem):** [pye3d](https://github.com/pupil-labs/pye3d-detector) LGPL-3.0, [DeepVOG](https://github.com/pydsgz/DeepVOG) GPL-3.0, [OpenIris](https://github.com/ocular-motor-lab/OpenIris) AGPL-3.0, [EyeTrackVR](https://github.com/EyeTrackVR/EyeTrackVR) and [Baballonia](https://github.com/Project-Babble/Baballonia) non-commercial copyleft. Pupil Labs Neon reports [1.8 deg uncalibrated, 1.3 with offset](https://pupil-labs.com/blog/eye-tracker-accuracy).

## BullsEye and SaccadeJS

- **Input:** one grey strip across both eyes, 144x36 px, contrast-equalised. SaccadeJS cuts it straight from the picture, from just outside one eye to just outside the other. BullsEye turns a virtual camera first, which takes out head roll. A level strip cut the way SaccadeJS does it [fits the limits in `crates/core`](gaze-science.md#8-limits-of-the-eye-picture) for ordinary head turns.
- **Detail is thrown away:** in 144 px across both eyes the iris is about 14 px wide, from a 1080p webcam or a 12 MP phone alike (own estimate). The strip before shrinking is about 218 px wide from a 1080p webcam at 65 cm, 257 px with SaccadeJS's padding, and about 390 px at 40 cm. More camera pixels only help with a model that takes a larger strip.
- **BullsEye's geometry:** head position from face points, then the gaze ray meets the screen, with 13 personal numbers fitted from as few as 5 dots. Fine-tuned on about 20 minutes of video of one person, then on small updates from volunteers.
- **Measured on the same recording** (one person, dark room, camera about 36 degrees below the eyes): SaccadeJS 1.8 deg with the head still and 2.9 moving, BullsEye 3.2 and 5.4 to 5.9. BullsEye was ported for this and gives the same numbers as its original. The steep camera and the dark are far from what it was made for, so this says little about it at eye height.
- **Licence:** SaccadeJS was trained on the lab's own recordings of 2,003 people. The weights are MIT, the recordings are CC BY-NC-SA with a non-commercial research agreement. Commercial use of the weights has to be confirmed by the authors before any of them ship here. BullsEye started from those weights, and its [paper](https://arxiv.org/abs/2612.35215) says its own training used data that allows commercial use, so the same answer covers both.

## Closest projects

- **[OpenGazeLink](https://github.com/hoangmaiwaxyz2772-max/OpenGazeLink)** (Apache-2.0, Python + Android, 26.07 to 26.09). Phone camera to Windows, 120 fps mode, personal eye-appearance model, saccade-aware stability, shared-memory output. Streams the whole face over the network, needs the camera position typed in by hand, and needs a new calibration after any camera change. Its MediaPipe model file ships in the repo. Read its README for calibration and latency ideas.
- **[jnavb/eyetrack](https://github.com/jnavb/eyetrack)** (MIT, Rust, macOS, UniGaze weights which are non-commercial). 2.07 deg after calibration, 8.6 ms per frame, self-measured. By head turn: 2.3 deg (0-10), 3.0 (10-20), 4.9 (20-30), 9.9 (over 30).
- **[eye-tracking-mouse](https://github.com/tsuyoshi-otake/eye-tracking-mouse)** (Apache-2.0, Rust, Windows, MediaPipe through Windows ML). About 100 px or 3 deg, one person. Best error analysis found in any README.
- **[eye-fellow](https://github.com/Ariannocode/eye-fellow)** (README says MIT, Windows, `ort`), no accuracy figure. [yet-rs](https://github.com/schmettow/yet-rs) is GPL-3.0. [fulsomenko/eye](https://github.com/fulsomenko/eye) is pre-alpha.

## Reuse

- SaccadeJS and BullsEye weights, once the authors have confirmed commercial use.
- MediaPipe Face Mesh V2 weights, Apache-2.0 on the [model card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Face%20Mesh%20V2.pdf). The [Blendshape V2 card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20Blendshape%20V2.pdf) says Apache-2.0 too. It has eye direction outputs, with no accuracy given.
- [Google GLR v4](https://huggingface.co/google/glr-v4), small version: 729 face points, Apache-2.0, 33 MB. A second fallback next to MediaPipe. Not tested. It wants a 448x448 colour picture of the face, and the card gives no speed and does not mention the iris.
- [YuNet](https://github.com/opencv/opencv_zoo/tree/main/models/face_detection_yunet) face detector, MIT.
- [OpenVINO gaze-estimation-adas-0002](https://github.com/openvinotoolkit/open_model_zoo/tree/master/models/intel/gaze-estimation-adas-0002): Apache-2.0, trained on Intel internal data, 0.139 GFLOPs, takes two eye crops plus head pose. 6.95 deg, measured on two people, so a fallback at most.
- Order of work from eyetrack: rigid head pose, normalised crop, gaze angles, small per-person correction, screen ray.

## Avoid

1. **Iris landmarks plus regression, calibrated with a still head.** Ridge went from 3.78 to 27.28 deg overall once heads moved (EMC-Gaze). One posture cannot teach the head coefficients.
2. **Restoring an old calibration without re-anchoring** (EyeGestures #80).
3. **Ignoring vertical error.** Fewer iris pixels and eyelid cover (OpenFace #969). A half-pixel crop shift moved vertical gaze about 50 px in eye-tracking-mouse. Calibrating top to bottom teaches lid drift as "looking down", so shuffle the targets.
4. **Generic gaze networks with no calibration.**
5. **Hiding noise with heavy smoothing** (opentrack #2152, Baballonia #232).
6. **Threshold or gradient pupil finding** on webcam images.
7. **Timestamping at output instead of capture.** Latency then [reads about 0 ms](https://arxiv.org/abs/2608.11566); the real figure was 22-34 ms.
8. **Unbounded calibration samples** (WebGazer #354) and **remote-hosted models** (WebGazer #366).

## Not verified

- Whether non-commercial dataset terms bind trained weights. Legally unsettled, so treated as unsafe.
- Licence of the separate MediaPipe Iris model.
- Rust project figures are self-reported on one setup.
