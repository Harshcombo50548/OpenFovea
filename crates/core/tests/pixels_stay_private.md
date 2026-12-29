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

To follow the eyes, one frame can show two strips on the way to the one it gives. A look only borrows its strip:

```
use openfovea_core::{EyePair, FullFrame, StripArea, StripError};

fn f(frame: FullFrame, eyes: EyePair, area: StripArea) {
    let mut rows = 0;
    let _ = frame.into_eye_strip_after_two_looks(eyes, area, |strip| {
        rows += strip.area().height;
        Ok::<_, StripError>((eyes, area))
    });
}
```

Keeping the strip of a look fails to compile:

```compile_fail
use openfovea_core::{EyePair, FullFrame, StripArea, StripError};

fn f(frame: FullFrame, eyes: EyePair, area: StripArea) {
    let mut kept = None;
    let _ = frame.into_eye_strip_after_two_looks(eyes, area, |strip| {
        kept = Some(strip);
        Ok::<_, StripError>((eyes, area))
    });
}
```

The frame is used up here too:

```compile_fail
use openfovea_core::{EyePair, FullFrame, StripArea, StripError};

fn f(frame: FullFrame, eyes: EyePair, area: StripArea) {
    let look = |_: &_| Ok::<_, StripError>((eyes, area));
    let _ = frame.into_eye_strip_after_two_looks(eyes, area, look);
    let _ = frame.into_eye_strip(eyes, area);
}
```
