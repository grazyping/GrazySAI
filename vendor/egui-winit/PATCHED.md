# egui-winit 0.29.1 patch

`State::pointer_touch_id` now stores the original `(TouchDeviceId, TouchId)`
pair instead of only the numeric touch id. Android pointer ids are unique only
within one input device, so a Wacom and a touchscreen can both report id `0`.
Starting, ending or cancelling the second device's contact must not start a
second pointer press or release the pointer owned by the first touch.

The original device hash is captured before the application retags pen touches
to its synthetic egui touch device.

Applied only to Android builds: `scripts/build-android.ps1` injects the
`[patch.crates-io]` path entry temporarily and restores `Cargo.toml` /
`Cargo.lock` afterwards. Desktop and Flatpak builds keep the registry version,
so the lockfile and Flatpak source list do not need changes for this patch.
