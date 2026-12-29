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
| Frames | 8-bit grey. A full frame is used up when the eyes are taken from it | Cameras deliver brightness on its own, and it is a third of the size of RGB. Using the frame up means a face cannot be pieced together from many crops |
| Eye picture | One level strip across both eyes, with the limits [below](#limits-of-the-eye-strip) | One crop per eye [fails with a small head tilt](research/gaze-science.md#8-limits-of-the-eye-picture), and the best open models expect a strip |
| Running the eye network | Written out by hand in `crates/vision`, about 620 lines, instead of a runtime library | Gives PyTorch's numbers to 2e-6 and takes about 3 ms a picture on one thread of a Ryzen 5 5600X, against 4 ms with [tract](research/stack.md#2-inference), which would bring over 100 packages. The cost: a network with other kinds of layers needs new code here |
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
- It can have a gap in its middle that is not cut out of the picture and stays black. The eye pictures never read what lies between them, so their strip has one: 0.36 wide, less 4 pixels.
- A strip that needs pixels from outside the picture is refused. Nothing is filled in. The interpolation reads up to about two pixels past the strip, so those have to be in the picture too.

This keeps the mouth and the forehead out. The tip of the nose can show when the camera looks up at the face at more than about 22 degrees. What it cannot prevent is in [PRIVACY.md](../PRIVACY.md#how-it-is-enforced).
