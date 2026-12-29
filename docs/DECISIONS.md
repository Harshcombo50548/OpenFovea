# Decisions

What is settled and why, and what still has to be proven. Reopening a settled decision takes new evidence, in an issue.

## Settled

| Topic | Decision | Why |
|---|---|---|
| Licence | Apache-2.0 with a [NOTICE](../NOTICE) file | Easy to adopt, and the project's name and link travel with the code. MIT as a second choice would let people skip the NOTICE. The costs: a company can use it in a closed product, and it [does not mix with GPLv2-only code](https://www.gnu.org/licenses/license-list.html#apache2) |
| Language | Rust for everything that runs live, Python only for training | Speed, one small program, no runtime to install |
| Faces | No face is recorded in any form, by any part | The core promise of the project |
| Recording | Off by default, on the local disk only, no upload feature | Eye pictures can identify a person, so they are personal data |
| Network | No network code in the app. Every DLL that ships counts as part of it | A program can check it. Some builds of common libraries, ONNX Runtime included, [send telemetry by default](research/stack.md#2-inference) |
| Overlay | A separate window. Never inject into, hook or open a game process | Anti-cheat safety |
| Frames | 8-bit grey. A full frame is used up when the eyes are taken from it | Cameras deliver brightness on its own, and it is a third of the size of RGB. Using the frame up limits what can be pieced together from it, see [below](#what-one-frame-can-show) |
| Eye picture | One level strip across both eyes, with the limits [below](#limits-of-the-eye-strip) | One crop per eye [fails with a small head tilt](research/gaze-science.md#8-limits-of-the-eye-picture), and the best open models expect a strip |
| Running the eye network | Written out by hand in `crates/vision`, about 290 lines, instead of a runtime library | Gives PyTorch's numbers to 2e-6 and takes about 3 ms a picture on one thread of a Ryzen 5 5600X, against 4 ms with [tract](research/stack.md#2-inference), which would bring over 100 packages. The cost: a network with other kinds of layers needs new code here |
| Parts | Capture, vision, gaze and overlay never use each other, only the app puts them together. The benchmark may use the overlay to show its targets. Types they share live in `crates/core`, and `deny.toml` enforces it | Each part can be tested and replaced on its own |
| First camera | A phone over USB, used as a plain camera. Webcams follow once there is a good version | It is the camera at hand, and it shows more detail. The cost: results with a phone say nothing about webcams, so none are claimed for webcams until one is tested |
| Model weights | Only weights that allow commercial use. If the training data is non-commercial, its owner has to be the maker of the weights and confirm commercial use in writing | Anything else would undo the project's licence |
| Commercial trackers | Not run, automated or copied where their licence bars use for a competing product. Beam Eye Tracker is one of them | Respect for their terms. Accuracy is compared with fixed targets and open trackers |
| Accuracy claims | At least five alternating sessions per tracker, and a pass mark set before the run | One session [picks the worse tracker 16-29% of the time](BENCHMARK.md#comparing-two-trackers) |
| Bigger changes | Need an issue with the `accepted` label first | A person has said yes before anyone spends time on it |

## Still to be proven

These guide the work until a measurement says otherwise.

| Assumption | What would reverse it |
|---|---|
| A neural network plus 3D geometry beats either one alone. The network's numbers give a direction, which is followed in space from where the eyes are now to the screen. The network sees the eyes level, so the tilt of the head is carried along. [Better on both days so far](ROADMAP.md#what-each-step-adds), with one person | Plain regression on the same network is as good with head movement, over at least five sessions |
| The gaze should be steadied while the eyes rest. [Lowers the error in most checks so far](ROADMAP.md#what-each-step-adds) | It trails a moving target by more than it steadies a resting one |
| An existing open model is good enough to start from | None gets under 3 degrees with the head still |
| The CPU is fast enough | Finding the eyes and the gaze takes over 5 ms a frame. The own eye network needs about 4 ms with cutting. Finding the eyes still takes [9.7 ms](research/stack.md#2-inference) with borrowed models, so that needs a smaller one too |
| Grey pictures are enough | A colour model wins on the same recordings |
| More pixels across the iris give more accuracy | A model trained on a larger strip gains nothing |

## Limits of the eye strip

All sizes are shares of the distance between the eyes in the picture.

- At most 2.0 wide along the line between the eyes and 0.5 high across it.
- Its centre lies within 0.15 along that line and 0.05 across it, measured from the midpoint between the eyes.
- `crates/core` works out the angle from the eye positions. The caller cannot set it.
- The strip keeps the scale of the camera picture. It is turned level with Catmull-Rom interpolation, which [keeps more detail than bilinear and costs less than Lanczos](research/gaze-science.md#8-limits-of-the-eye-picture).
- A strip that needs pixels from outside the picture is refused. Nothing is filled in. The interpolation reads up to about two pixels past the strip, so those have to be in the picture too.

This keeps the mouth and the forehead out. The tip of the nose can show when the camera looks up at the face at more than about 22 degrees. What it cannot prevent is in [PRIVACY.md](../PRIVACY.md#how-it-is-enforced).

## What one frame can show

One frame used to give one strip and was gone. Now `FullFrame::into_eye_strip_after_two_looks` can show up to three strips of the same frame, one after the other, and the code that looks at one says where the next is cut. Following the eyes needs that, because they move between two frames: a first look around the last known corners, a second one around what the first look found, and then the strip for the gaze.

What stays the same:

- Each of the three keeps to the limits above, around the eye positions given for it. None of those has changed.
- The number is fixed in `crates/core`. No caller can ask for a fourth strip.
- The frame is used up by the call and wiped when it ends, also when a strip is refused or a look finds nothing.
- The first two strips are only lent, and each is wiped before the next is cut. Only the last one is handed out.

What is new:

- With eye positions that are right, the three lie almost on top of each other. They show little more than one strip does.
- With wrong ones they can lie anywhere in the frame, since nothing compares one place with the next. Below each other, and with the distance of a real pair of eyes, they cover 1.5 eye distances in height, enough for the eyes, the nose and the mouth of one frame. That took three frames before.
- With two points that are no pair of eyes they can show more, because the code cannot tell. The largest strip it allows is as long as the shorter side of the picture and a quarter as high. Three of them cover that length and three quarters of it in height, about 1080 by 810 pixels of a picture with 1080 by 1920. A whole face fits into that unless it is larger.
- A look can end the call when it finds nothing, but nothing makes it. Following the eyes takes the second look even when the first one is unsure, because the first may start from a guess that is far off. So a frame without any eyes can show two strips before the answer is that they are lost.
- A limit on how far one strip may be from the one before would narrow this. There is none: code that moves the eyes on purpose can still use several frames, and a new limit could cost eyes that moved fast.
