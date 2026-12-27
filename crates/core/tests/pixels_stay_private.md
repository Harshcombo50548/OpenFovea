The size of a frame can be read:

```
fn f(frame: openfovea_core::FullFrame) {
    let _ = &frame.width();
}
```

Its pixels cannot. The same code fails to compile:

```compile_fail
fn f(frame: openfovea_core::FullFrame) {
    let _ = &frame.pixels;
}
```

One frame gives one strip:

```
use openfovea_core::{EyePair, FullFrame, StripArea};

fn f(frame: FullFrame, eyes: EyePair, area: StripArea) {
    let _ = frame.into_eye_strip(eyes, area);
}
```

It is used up by then, accepted or not. Asking twice fails to compile:

```compile_fail
use openfovea_core::{EyePair, FullFrame, StripArea};

fn f(frame: FullFrame, eyes: EyePair, area: StripArea) {
    let _ = frame.into_eye_strip(eyes, area);
    let _ = frame.into_eye_strip(eyes, area);
}
```
