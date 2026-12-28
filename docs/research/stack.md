# Technical stack

What the options for capture, inference and the overlay can and cannot do on Windows. Collected 26.12.26. "(s)" marks a claim seen only in a search summary. Sums are own estimates.

## 1. Windows camera capture

- **nokhwa** 0.10.11 (26.05.15): its Media Foundation backend does a blocking `ReadSample`, copies each frame and passes `None` for the timestamp ([source](https://github.com/l1npengtul/nokhwa/blob/senpai/nokhwa-bindings-windows/src/lib.rs)). Not suitable for low latency.
- **Cap's `cap-camera*` crates** are the best reference: MIT inside an AGPL repo, with callbacks, sample timestamps and a DirectShow path ([repo](https://github.com/CapSoftware/Cap)). Check the licence file of each crate before copying.
- `MFSampleExtension_DeviceTimestamp` is the driver timestamp ([docs](https://learn.microsoft.com/en-us/windows/win32/medfound/mfsampleextension-devicetimestamp)).
- Exposure is set in log2 seconds ([docs](https://learn.microsoft.com/en-us/windows/win32/api/strmif/ne-strmif-cameracontrolproperty)). Turn auto-exposure priority off, or low light lowers the frame rate ([docs](https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/ksproperty-cameracontrol-auto-exposure-priority)).
- H.264/H.265: D3D11 device manager. MJPEG: libjpeg-turbo can decode only the eye region ([docs](https://github.com/libjpeg-turbo/libjpeg-turbo/blob/main/doc/libjpeg.txt)).
- **Virtual cameras:** OBS's shows up in DirectShow only ([issue](https://github.com/obsproject/obs-studio/issues/13439)). DroidCam says its current driver works through Media Foundation ([page](https://obsproject.com/forum/resources/droidcam-virtual-output.1580/)). Untested.

## 2. Inference

- **DirectML is in maintenance mode** ([Microsoft](https://learn.microsoft.com/en-us/windows/ai/new-windows-ml/webgpu-ep)). **Windows ML** is the successor; its vendor providers need Windows 11 24H2 ([docs](https://learn.microsoft.com/en-us/windows/ai/new-windows-ml/supported-execution-providers)).
- **`ort`** is active but still a release candidate (rc.15, 26.10.19), which fixed 30+ undefined-behaviour bugs ([release](https://github.com/pykeio/ort/releases/tag/v2.0.0-rc.15)). Pin it exactly. It needs Rust 1.92, newer than the 1.90 this repo is on. Its default features pull in `ureq` and `native-tls` to download ONNX Runtime while building, and `cargo deny check` refuses both. With `default-features = false` and `load-dynamic` the bans pass. Nothing has been run with it yet.
- **`gaze-estimation-adas-0002`** takes two 3-channel 60x60 eye pictures and the head angles ([model](https://github.com/openvinotoolkit/open_model_zoo/blob/master/models/intel/gaze-estimation-adas-0002/README.md)). Its demo cuts a square 1.8 times the corner-to-corner width of the eye ([source](https://github.com/openvinotoolkit/open_model_zoo/blob/master/demos/gaze_estimation_demo/cpp/include/eye_state_estimator.hpp)).
- **ONNX Runtime sends telemetry.** Official Windows builds of 1.31 and 1.32 have it on by default and upload over HTTPS to Microsoft. In 1.30 and before, Windows builds used the system's own event log ([Privacy.md](https://github.com/microsoft/onnxruntime/blob/v1.32.0/docs/Privacy.md), [code](https://github.com/microsoft/onnxruntime/blob/v1.32.0/onnxruntime/core/platform/telemetry_1ds.cc)). Loading Microsoft's zip through `load-dynamic` would bring it in, and neither `deny.toml` nor the source scan would notice. Ways out: a build made with `--no_telemetry`, or tract. `ort`'s own builds pass no telemetry option and the CMake default is off, so they are probably clean, not checked.
- **A check that would notice:** the DLL names in a program's import tables. A small program that opens a socket names `ws2_32.dll`, the current app names no network DLL. Every DLL shipped with the app needs the same check.
  - There are two tables, standard and delay-load. `mfplat.dll` from Windows names `ws2_32.dll` only in the second, so reading just the first has a gap.
  - Neither shows a DLL loaded by name while running.
  - Looking at a running program instead is less clear-cut, since Windows' own DLLs can bring network DLLs in. In a test with Media Foundation and a D3D11 device started, but no camera opened, none were loaded.
- **MediaPipe's library has usage reporting too.** The Windows build of 1.5.0 contains Google's Clearcut uploader and names `WININET.dll` in its import table. Found by reading the file, not by watching it send. Its model files do not need the library: OpenCV 5.1 runs the face finder in 2.4 ms and the 478 face points in 7.3 ms, with 4 threads.
- **Windows has its own `onnxruntime.dll`** in System32, version 1.10 on the Windows 11 PC checked. Load the shipped one by full path, or the old one may be picked up.
- **tract, candle, burn** are active. tract 0.22.7, the newest that builds with Rust 1.90, ran a small eye network (516,000 weights) in 4.0 ms on one thread, equal to PyTorch to within 2.1e-7. It could not load SaccadeJS's model. It brings over 100 packages, and `cargo deny check` refuses it for one licence outside the list and one unmaintained package (checked 26.12.28).
- **The same network written out by hand** in Rust: 2.9 to 3.3 ms on one thread, equal to PyTorch to within 1.9e-6, no added package. Built for AVX2 it takes 1.9 to 2.4 ms, but that build does not start on a processor without it.
- **SaccadeJS's model is far over the 5 ms target on a CPU.** Measured on a Ryzen 5 5600X with generated strips: 40 ms on 1 thread, 18 ms on 4, 15 ms on 6 with ONNX Runtime 1.32. OpenCV 5.1 gives the same output to within 1e-6 and takes about as long. BullsEye is heavier still. Its authors report [71 ms with 4 threads](https://github.com/bigspinai/bullseye/blob/main/docs/inference.md), in a browser on another machine.
- No trustworthy latency figure found for 1-5 M parameter models. Nearest: OpenSeeFace at 44-68 fps on one CPU core.
- ONNX Runtime 1.32 x64 zip is 92 MB, the CUDA zips 306-441 MB.

## 3. Overlay and hotkey

- `WS_EX_LAYERED | WS_EX_TRANSPARENT` gives click-through (s). wgpu's default DX12 swapchain has no transparency; `Dx12SwapchainKind::DxgiFromVisual` (DirectComposition) does ([source](https://github.com/gfx-rs/wgpu/blob/trunk/wgpu-types/src/backend.rs)).
- Borderless works, and so do games under Fullscreen Optimizations ([Microsoft](https://devblogs.microsoft.com/directx/demystifying-full-screen-optimizations/)). True exclusive fullscreen would need injection, so it is not supported.
- **Anti-cheat:** no official rule found on separate overlay windows. Never inject, hook or open game processes.
- `RegisterHotKey` normally fails if another app holds the combination ([docs](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey)), and takes the combination away from every other app. So it must be changeable, with a visible conflict message.
- **Discord:** Go Live on Windows 11 is moving to Windows Graphics Capture ([Discord](https://support.discord.com/hc/en-us/articles/9410427556375--Windows-Capturing-Application-Window-for-Screen-Share-and-Go-Live)). A whole-screen share should include the overlay window, a single-window share does not. Untested.

## 4. Phone as a camera

- scrcpy's server runs through `app_process` with no install. Camera mode needs Android 12+ ([docs](https://github.com/Genymobile/scrcpy/blob/master/doc/camera.md)).
- scrcpy's [camera code](https://github.com/Genymobile/scrcpy/blob/master/server/src/main/java/com/genymobile/scrcpy/video/CameraCapture.java) sets only fps, torch and zoom: no exposure, focus, OIS or stabilisation control. Crop is fixed at start, and the protocol is officially internal.
- **Warning:** one user measured 300-500 ms on a Pixel 4a rear camera against about 50 ms on the front ([#6628](https://github.com/Genymobile/scrcpy/issues/6628)). Measure this first.
- **Measured on an Android phone from 2021** with a covered lens, from the start of the exposure to the picture being ready on the PC. Medians, except scrcpy, which is a mean:

  | Way | Exposure | Delay | Pictures a second |
  |---|---|---|---|
  | scrcpy, H.264, 4K | 8 ms | 76 ms | 30 |
  | Own program, raw 4K through an `ImageReader` | automatic | 131 ms | 30 |
  | Own program, raw 1080p through an `ImageReader` | 30 / 8 ms | 67 / 45 ms | 30 |
  | Own program, 120 a second asked for, cut on the GPU | 8 ms | 38 ms | 58 |
  | The same with 240 asked for | 4 ms | 30 ms | not counted |

  The last two cut a strip across the eyes in full detail and a shrunk face, and send both without video coding. Over 5 minutes it stayed below 40 ms in the middle and 45 in 99% of the pictures, 14 stalls of half a second left no pile-up, and the phone reached 31 C.
- The clocks of phone and PC drift apart, here by about 17 millionths or 5 ms in 5 minutes, so they have to be compared all the time.
- With `CENTER_ONLY` cropping an off-centre crop is moved back to the centre ([docs](https://developer.android.com/reference/android/hardware/camera2/CameraCharacteristics#SCALER_CROPPING_TYPE)). The crop has to happen in software or on the phone GPU.
- High-speed modes (120 fps and up) accept only one or two surfaces in the `PRIVATE` format, for preview or a hardware video encoder. A surface the CPU reads often is refused ([source](https://android.googlesource.com/platform/frameworks/base/+/refs/heads/main/core/java/android/hardware/camera2/utils/SurfaceUtils.java)). So no plain `YUV_420_888` reader: the frames have to go through the GPU.
- UVC webcam mode needs manufacturer support and tops out at 720p30 uncompressed on USB 2.0 ([AOSP](https://source.android.com/docs/core/camera/webcam)).

**USB 2.0 budget** (adb shows about 35 MiB/s pull on a Pixel 8, [link](https://android.googlesource.com/platform/packages/modules/adb/+/f487f473/docs/dev/internals.md)):

| Stream | MB/s |
|---|---|
| Two 320x240 8-bit crops, 60 fps | 9.2 |
| Two 512x384 crops, 30 / 60 fps | 11.8 / 23.6 |
| 1080p luma, 30 fps | 62 (too much) |
| 12 MP luma, 30 fps | 360 (impossible) |

A raw eye strip fits, so no video encoder is needed. The crops in this table are larger than what is allowed: `crates/core` caps the strip at 2.0 x 0.5 of the distance between the eyes. On a 12 MP phone camera that is about 587x147 px at 65 cm and 765x191 at 50 cm, so at 30 fps it comes to about 2.6 and 4.4 MB/s.

## 5. Phone heat

- Camera sensors are not energy-proportional, so lower fps saves less than expected ([MobiSys 13](https://www.microsoft.com/en-us/research/?p=164977)) (s).
- Poll `getThermalHeadroom` at most every 10 s and step down from 0.85 ([docs](https://developer.android.com/games/optimize/adpf/thermal)).

## Not verified

Full-resolution frame rate, latency, USB throughput and power draw of a phone camera · whether 2x zoom reads real pixels or upscales · whether Windows decodes webcam MJPEG on the GPU · any anti-cheat vendor's position on external overlays.
