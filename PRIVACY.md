# Privacy

OpenFovea looks at eyes. It does not record faces.

## The rules

1. **No face is ever recorded**, by any part, in any form. That includes face pictures, video, thumbnails, debug dumps and full face point maps.
2. **The full camera picture lives in memory only**, for as long as it takes to find the eyes. Then it is wiped.
3. **With a phone, the face never leaves the phone.** Only a narrow picture of the eyes and a few numbers cross the cable.
4. **Recording is off by default.** If you switch it on, it stores a narrow strip across both eyes, points around the eyes, head position numbers and gaze points, on your own disk. There is a size limit and a delete command.
5. **Nothing is sent anywhere.** The app has no network code and no telemetry.

## Being honest about it

- The software does have to look at the wider picture for a moment, to find the eyes and work out head position. It cannot do that from nothing.
- **The strip shows more than the eyes.** The lids, the skin around them and the bridge of the nose are in it, and the eyebrows may be partly. Only the strip for the gaze network leaves the middle of the bridge black, about a third of the distance between the eyes wide. The mouth and the forehead are not. The tip of the nose is normally not either, but it can show when the camera looks up at the face at more than about 22 degrees, for example from below the screen. The exact limits are in [docs/DECISIONS.md](docs/DECISIONS.md#limits-of-the-eye-strip).
- **Eye pictures can identify a person**, because the iris is unique. "Only eyes" is not anonymous. Treat recordings as personal data and do not share them.
- Wiping covers the memory OpenFovea controls. The camera driver, Windows and other camera apps keep their own buffers, and Windows can move memory to the page file.

## How it is enforced

| Rule | Check |
|---|---|
| Full pictures cannot be copied, printed or read by other code | The `FullFrame` type in `crates/core` has no way to do it. The build stops if it gains one |
| One picture gives at most one level strip across both eyes, and shows at most two more while the eyes are followed | `FullFrame::into_eye_strip` and `FullFrame::into_eye_strip_after_two_looks` use the picture up and wipe it, whether a strip is accepted or refused. The two eye positions set the angle of a strip, and the [limits](docs/DECISIONS.md#limits-of-the-eye-strip) for its size and centre. Every strip is wiped after use as well |
| No file writing, picture saving or starting other programs outside the approved files | `cargo test` scans the Rust, Java and Kotlin source and refuses C and C++, see `crates/privacy-check` |
| No network code | Same scan, plus a ban on known network crates in `deny.toml` |

What these checks cannot do:

- They catch mistakes, not someone determined to get around them. Review still matters.
- The code that receives a picture from the camera holds it raw for a moment, before it becomes a `FullFrame`. That code is reviewed by hand.
- **The strip trusts the eye finder.** The code gets two points and cannot tell whether they are two eyes of one person. With wrong points the strip lands somewhere else: upright over the nose and the mouth, for example, or across the whole face of someone further from the camera. The most a strip can ever show is as long as the shorter side of the picture and a quarter as high, and one picture can show [three of them](docs/DECISIONS.md#what-one-frame-can-show).
- **The limits hold for one strip at a time.** Nothing compares a strip with the one before. Code that moved the eye positions on purpose could collect a face from the three strips of one picture, or from several pictures.
- The scan and the ban list know common names, not every possible one. Every new dependency is read by a person. Known gaps: a picture written to standard output, Windows' own calls such as `WriteFile` and `WSAStartup`, and Gradle scripts.
- Nothing looks inside a DLL yet. None ships today. The first one comes with a check of what it loads.
- The ban list covers Rust crates only. An Android library is not checked by any of this.

A change to any of these needs its own PR and an entry in [docs/DECISIONS.md](docs/DECISIONS.md).

Recording, the phone link and the delete command are not built yet. These rules apply to them from their first commit.
