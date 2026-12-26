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
