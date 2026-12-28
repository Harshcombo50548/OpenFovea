# Gaze accuracy: what the papers say

Collected 26.12.26. **[P]** published, **[I]** own inference. Check a figure at its source before quoting it.

**Bottom line:** no published RGB result found is reliably better than about 1 deg at desktop distance. A realistic aim is 1.0-1.5 deg that survives head movement. On a 27 inch 2560x1440 screen at 65 cm, 1 deg = 1.13 cm = 48 px.

## 1. Accuracy limits

| System | Result |
|---|---|
| [Google phone, 2020](https://pmc.ncbi.nlm.nih.gov/articles/PMC7486382) | 1.92 cm falls to 0.46 cm (0.6-1 deg at 25-40 cm), about 100 frames, under 30 s, SVR [P] |
| [Labvanced webcam](https://www.ncbi.nlm.nih.gov/pmc/articles/PMC11289017/) | 1.4 deg accuracy, 1.1 deg precision [P] |
| [Chiasm, N=505](https://arxiv.org/abs/2611.04946) | 2.28 deg at 60 cm; WebGazer about twice the error [P] |
| [OpenGaze study, 1080p](https://ar5iv.labs.arxiv.org/html/1901.10906) | 2.3-3.1 deg over 30-180 cm; Tobii EyeX 0.8 at 75 cm [P] |
| [FAZE](https://arxiv.org/abs/1905.01941v1) | 3.18 deg with 3 samples [P] |
| [EVE](https://ait.ethz.ch/eve) | 2.49 deg [P] |
| [SPAZE](https://ar5iv.arxiv.org/html/1807.00664) | 0.79 deg on high-resolution infrared, about 2.5-2.8 on MPIIGaze webcam images [P] |

**What limits it**

- **Kappa** (the angle between the eye's optical and visual axis) varies by about 1.8 deg per axis between people, so uncalibrated methods plateau near [2.0 deg](https://ar5iv.labs.arxiv.org/html/2106.14183) [P].
- **Eyelids:** error grows toward the [bottom of the screen](https://pmc.ncbi.nlm.nih.gov/articles/PMC7486382) as the eyes close [P].
- **Vertical axis:** precision is [worse vertically](https://arxiv.org/html/2611.04946) [P].

**Pixel geometry [I]:** 12 mm x sin(1 deg) = 0.21 mm of iris shift per degree. Assumes an 11.7 mm iris at 65 cm.

| Camera | Iris width | Shift per 1 deg | Jitter at 0.2 px iris noise |
|---|---|---|---|
| 720p webcam | 16 px | 0.29 px | 0.7 deg |
| 1080p webcam | 25 px | 0.44 px | 0.45 deg |
| 12 MP phone camera | 55 px | 0.98 px | 0.2 deg |
| Same at 50 cm | 71 px | 1.27 px | 0.16 deg |

This is jitter only. Bias from head pose and calibration comes on top and usually dominates. The 0.2 px figure is back-calculated from one paper.

## 2. Eyeball model, neural net, or both

- **Pure eyeball fitting is weakest:** 3.8-12.1 deg against 2.3-3.1 for the CNN, in the [same test](https://ar5iv.labs.arxiv.org/html/1901.10906) [P].
- **Landmarks learn faster:** landmarks plus SVR reached [4.6 deg with 20 samples](https://arxiv.org/pdf/1805.04771); CNN features needed over 100 to match [P].
- **Hybrid screen mapping holds under movement:** with noise-free gaze vectors and moving heads, error was [22.5 mm geometric, 8.6 mm ML, 2.4 mm hybrid](https://arxiv.org/pdf/2009.01270) [P]. With predicted vectors it was 102, 83 and 86 mm, so gaze noise dominates.
- **Training on synthetic eyes alone is weak for gaze:** [11.2 deg on real webcam pictures, 7.8 after adapting with unlabelled real ones](https://arxiv.org/pdf/1612.07828) [P]. It works better for points on the eye: with 20 personal samples on top, 4.6 deg (same landmark paper as above) [P].
- **The same shows in this project** (26.12.28, one person): a small network taught only on rendered eyes misses by 0.9 to 1.1 deg on made-up people it never saw and by 1.5 to 2.2 deg on real eyes with the head still. 900 made-up people instead of 375 and more training made it better on made-up people (moving 1.96 to 1.68 deg) and not on real eyes. Real recordings of the same person did (head moving 3.8 to 1.25-1.6 deg). Part of the gap may be the lids: rendered ones moved about twice as far with the gaze as the real ones.
- **Input size and network design go together:** both matter for the error, and how much [depends on how good the picture is](https://arxiv.org/abs/2308.09593) [P]. So a model made for small pictures says little about what a larger one would gain.
- **Eyes against the whole face:** uncalibrated, [6.2 deg from two eyes, 4.8 from the full face](https://arxiv.org/pdf/1611.08860) [P].

## 3. Head and camera movement

- **Plain regression collapses:** ridge went from 3.8 deg still to 31 posed; a pose-aware model went from [2.9 to 6.4](https://arxiv.org/html/2603.12388v1) at about 100 cm [P].
- **Normalisation:** rotating without scaling the gaze vector improved results by [9.5-32.7%](https://mpi-inf.mpg.de/departments/computer-vision-and-machine-learning/research/gaze-based-human-computer-interaction/revisiting-data-normalization-for-appearance-based-gaze-estimation) [P].
- **Screen pose can be learned:** six parameters from [10 samples](https://arxiv.org/html/2502.04074v1), but error was still 43 mm on EVE [P].
- **Clicks are biased labels:** gaze-to-cursor distance is lowest [250 ms before the click (74 px), then 89 px at the click](https://microsoft.com/en-us/research/wp-content/uploads/2016/02/petmei2014-eye-mouse-cameraready-copyright.pdf) [P].
- **Filtering decides success:** raw events hovered near 8 deg; validated events reached [2.56 deg after about 1,500 events](https://ira.lib.polyu.edu.hk/bitstream/10397/64378/1/Huang_Building_Personalized_Auto-Calibrating.pdf) [P].
- **Clicks do not replace calibration:** [2.81 cm against 1.89 cm explicit](https://arxiv.org/html/2409.19554v4) [P].
- **Camera bump:** no published measurement found. From the face alone a bump looks like a head movement. Background motion or the phone gyroscope can separate them [I].
- **A gyroscope only sees turning.** A 10 mm camera shift alone costs 0.88 deg at 65 cm, and 0.3 deg is 3.4 mm. The shift has to come from the eyes in the picture. Webcams have no gyroscope and need the background for the turning too [I].
- **Head angles from one picture are rough:** 6DRepNet is off by [3.5-4 deg on average](https://arxiv.org/pdf/2202.12555) [P]. A bump only needs the change, where a fixed error cancels. No source found for that smaller error.

## 4. Calibration

- **Pose variety beats more points:** moving during calibration cut error from [1.52 to 1.10 cm at 6 points](https://arxiv.org/html/2508.10268v1) (phones) [P].
- **Too few points can hurt:** 13 points helped by up to 20%, while [4 points were worse than none](https://arxiv.org/pdf/1807.00664) (SVR overfitting) [P].
- **More data from one person levels off early:** the same method on webcam pictures reached [4.12 deg with 1 sample, 2.94 with 9, 2.82 with 20 and 2.76 with 2,500](https://arxiv.org/pdf/1807.00664) (table 1). A network trained on 2,500 pictures of one person got 2.5. On high-resolution infrared the method reached 0.79, so on webcams the picture looks like the limit, not the amount of data [P].
- **Keep corrections small:** little gain beyond [3 parameters per eye](https://ar5iv.arxiv.org/html/1807.00664) [P].
- **Following a moving dot works:** on an infrared tracker, 2-4 s circles gave [0.38-0.96 deg with offset or linear fits, against 1.7-7.5 with homography](https://www.medien.ifi.lmu.de/pubdb/publications/pub/drewes2019etra/drewes2019etra.pdf) [P].
- **Wide screens:** no dedicated study found. Predictions [shrink toward the centre](https://arxiv.org/html/2611.04946) at the edges [P], so calibrate edges and corners.

## 5. Filtering

- **Best:** saccade-aware weighted windows. [Kalman and Savitzky-Golay were clear outliers](https://homepages.tuni.fi/oleg.spakov/publications/Spakov_ETRA_12.pdf) [P].
- **One Euro:** two parameters trade [jitter against lag](https://cristal.univ-lille.fr/~casiez/1euro) [P].
- **High fps:** no measured gain found. Averaging 12 frames (100 ms at 120 fps) would cut independent noise about 3.5x [I].
- **Super-resolution:** some models [do not preserve gaze direction](https://arxiv.org/abs/2303.10151v1) [P]. Avoid generative ones.

## 6. Light and glasses

- **Glasses:** [2.8 rises to 4.5 deg](https://ar5iv.labs.arxiv.org/html/1901.10906) for the CNN [P].
- **Augmentation helps:** glasses error fell from [78.2 to 46.6 mm, side-lit from 46.2 to 37.0 mm](https://arxiv.org/html/2603.26945v2) [P].
- **Low light:** [18.0 mm against 15.8 mm](https://arxiv.org/html/2506.11932v3) in bright light [P].
- **Exposure:** meter on the eye crop, cap exposure time to limit blur, raise gain first [I].

## 7. Data and licences

**Not shippable in a permissive project (own reading, not legal advice)**

- [GazeCapture](https://raw.githubusercontent.com/CSAILVision/GazeCapture/master/LICENSE.md) and [Gaze360](https://raw.githubusercontent.com/erkil1452/gaze360/master/LICENSE.md) bar models trained on them from commercial use.
- [ETH-XGaze](https://ait.ethz.ch/xgaze), [EVE](https://ait.ethz.ch/eve), [MPIIFaceGaze](https://perceptualui.org/research/datasets/MPIIFaceGaze) and [GazeGene](https://phi-ai.buaa.edu.cn/project/GazeGene/index.htm) are CC BY-NC-SA.
- [UnityEyes](https://www.cl.cam.ac.uk/research/rainbow/projects/unityeyes/) states no licence. NVGaze's could not be confirmed.

- [WEyeDS](https://robbinslab.github.io/weyeds) (54 people, webcam) states no licence and is given out on request. The [WebGazer recordings](https://webgazer.cs.brown.edu/data) (51 people, webcam with an infrared tracker) sit on a page under GPLv3, which does not say whether that covers the recordings.

No recordings of real eyes with a webcam and a clearly permissive licence were found. Last searched 26.12.27.

**Clean options**

- [Google GNM v4](https://huggingface.co/google/gnm-v4): Apache-2.0 head model with rotatable eyeballs, iris, pupil and cornea. No mention of bundled textures found.
- [SyntheticEyes](https://github.com/aryankalra404/SyntheticEyes) (MIT) renders the GNM head in Blender with CC0 skins and shows how to set it up. All its skins also use pore detail from a CC BY 3.0 head scan, which needs a credit. Not run.
- [Poly Haven](https://www.polyhaven.com/license) lighting (CC0) and [MakeHuman core assets](https://static.makehumancommunity.org/about/license.html) (CC0).

## 8. Limits of the eye picture

**One crop per eye**, the first limit in `crates/core` and since replaced by the strip, tried with a 30x20 mm box around the eye that shrinks sideways as the head turns. The limits follow the distance between the eyes in the picture, and that shrinks too, while the height of the eye does not.

| Head tilt | Box refused past a turn of |
|---|---|
| 0 deg | 37 deg |
| 5 deg | 29 deg |
| 8 deg | 20 deg |
| 10 deg | 11 deg |
| 12 deg | never fits |

Where those limits came from, as shares of the distance between the eyes (about 63 mm):

- 0.6 wide is about 38 mm. An eye opening is about 30 mm wide, so this shows one eye with room to move, never two.
- 0.4 high is about 25 mm: the eye and its lids, not the nose or the mouth.
- The centre lies within 0.15 of its eye, so a crop cannot be pointed elsewhere.
- The eyes may be at most half the picture's shorter side apart. This one still holds for the strip. A face that fills the picture reaches about 0.45. Anything wider is a wrong detection, such as the eyes of two people.

**One strip across both eyes**, with the [limits in the decisions](../DECISIONS.md#limits-of-the-eye-strip), tried on MediaPipe's [standard 3D face](https://github.com/google-ai-edge/mediapipe/blob/master/mediapipe/modules/face_geometry/data/canonical_face_model.obj) scaled to 63 mm between the eyes, with a level strip cut the way SaccadeJS does it from a 1080p picture:

- It fits up to a turn of 35 degrees at 65 cm and 50 degrees at 45 cm. Tilt no longer matters, since the strip is level with the eyes.
- Its centre stays within 0.11 sideways and 0.05 up or down of the midpoint between the eyes, so the limits of 0.15 and 0.05 leave it room.
- Its lowest edge can be 0.30 of the eye distance below the eyes. The tip of the nose is 0.63 below them facing the camera, but comes up as the camera looks up at the face: it enters past about 24 degrees, or 22 with the head turned as well. The upper lip stays at 0.59 or lower up to 35 degrees. Real faces differ from the standard one.
- A camera 20 cm below eye level already looks up at 17 degrees from 65 cm and 22 from 50 cm, so a camera under the screen gets there in normal use. One above the screen does not.
- That is the limit, not the usual cut. SaccadeJS's own cut ends about 0.18 below the eyes or higher, so the tip of the nose stays out until about 35 degrees.
- Its highest edge can be 0.30 above the eyes. The lowest points of the forehead are 0.48 above them facing the camera, and stay out up to 35 degrees of looking up or down at the face. The eyebrows and the skin between them can be in it.
- A strip of this size turned upright would reach 1.05 below the eyes, past the upper lip at 1.00. So its angle must come from the line between the eyes.

**Turning the strip level** means working out new pixels between the camera's own. Tried on a generated picture of two eyes 130 px apart, against the same scene drawn level. The error is RMS in grey levels out of 255. "Sharp" is the mean of seven angles from 2 to 45 degrees, "softer" adds blur and camera noise and is the mean of 5, 12 and 30 degrees.

| Method | Error, sharp | Fine detail kept, sharp | Error, softer |
|---|---|---|---|
| Nearest pixel | 5.47 | 117%, jagged edges | 3.95 |
| Bilinear | 3.12 | 50% | 1.96 |
| Catmull-Rom | 2.40 | 75% | 1.85 |
| Lanczos, 3 px | 2.19 | 90% | 1.96 |

Catmull-Rom it is: it loses half as much detail as bilinear, and on the softer picture it is no worse than Lanczos, which took about 8 times as long in a plain version of both. One strip of the full size from a 1920x1080 picture takes about 0.6 ms with the eyes 126 px apart (65 cm) and 0.95 ms at 182 px (45 cm), on a Ryzen 5 5600X. About 0.3 ms of that is wiping the picture. The largest strip the limits allow, with the eyes 540 px apart, takes about 6.4 ms, but a face that size fills the picture.

## Accuracy targets

All inference, for a calibrated user without glasses at about 65 cm.

| Camera | Head fairly still | Free movement |
|---|---|---|
| 720p webcam | 1.5-2.0 deg | 2-3 deg |
| 1080p webcam | 1.0-1.5 deg | 1.5-2 deg |
| Phone rear camera, full-resolution crop | 0.7-1.0 deg | 1.0-1.5 deg |

Under 0.5 deg is not promised; no RGB evidence for it was found. No published study with a phone's rear camera on a desk was found either, so that row is the least certain.
