# GrazySAI Android Platform Portability Assessment Report

[English](android-portability-assessment.en.md) | [中文](android-portability-assessment.zh.md) | [Русский](android-portability-assessment.ru.md)

| Item | Content |
|---|---|
| Assessment target | GrazySAI 1.4.11 (Cargo workspace, repository root) |
| Report date | 2026-12-14 |
| Code size | 65,361 lines of Rust, 11 crates; editor `paint-app` approx. 26,904 lines |
| Assessment method | Static code review, Cargo dependency/feature verification, upstream platform API source verification |
| Conclusion | **The core engine has high portability; the application shell currently cannot be built directly as an Android application and requires a dedicated platform layer and mobile interaction layer.** |

> Note: This report did not complete build/run verification on an Android device or emulator. The local machine has Rust targets such as `aarch64-linux-android` and Android NDK 27/28 installed, but the current environment cannot access dependencies such as eframe/rfd in the crates.io cache, so no APK was produced. Compile-level conclusions come from `Cargo.toml`/`Cargo.lock` and upstream crate source; run-level conclusions are marked "Requires device verification".

---

## 0. Executive Summary

**One-sentence conclusion:** GrazySAI's drawing core (`paint-core`, `paint-brush`, `paint-formats`, `paint-3d`, `paint-plugin`) has almost no operating-system dependencies; the main cost of an Android port is concentrated in the `paint-app` layer: window entry point, stylus input, file access, fonts, lifecycle, and desktop-style UI.

Assessed "as-is":

| Dimension | Score (1–5) | Judgment |
|---|---:|---|
| Core engine (pixels/layers/brushes/filters/animation/puppet) | 5 | Pure Rust, only image codec dependencies; no Win32/X11/file dialog APIs |
| File formats (sai2/PSD/ORA/.clip/images) | 4 | Mostly pure Rust; font enumeration depends on `fc-list`/`fc-match`; Windows code page is behind `cfg` |
| 3D and model formats | 4 | Mainly CPU rendering; `ufbx` is a C library; no desktop window dependency |
| Plugin runtime | 4.5 | Luau/WASM sandbox; plugins cannot access files/network; the C++ build of `mlua` is the only risk |
| Window and UI framework | 2.5 | eframe/egui 0.29 is usable, but official Android support was only added in eframe 0.30; the UI uses a desktop layout |
| Pen/touch input | 2.5 | Pressure can come in via touch `force`; tilt, rotation, eraser end, pen side buttons, hover, and palm rejection are all missing |
| File open/save | 1.5 | `rfd` has no Android backend; `arboard` has no Android implementation; no SAF/Intent |
| Build and packaging | 1.5 | Only `[[bin]]`; no `cdylib`/`android_main`; no Android manifest/metadata |
| Lifecycle and data safety | 2 | No save-on-pause; Android killing background processes loses unsaved content |
| Graphics and performance | 3.5 | wgpu 22's Vulkan/GLES are usable, with CPU fallback; ARM has no dedicated NEON path |
| **Overall (current state)** | **2.8 / 5** | Not a port where you just "change a `--target` and it runs" |

**Stage assessment:**

- **Compiles, launches, and can draw one stroke**: about 1–3 weeks, provided `rfd`/`arboard` are removed and an Android entry point is added first.
- **Tablet + stylus usable for daily work (MVP)**: about 3–5 months (1 developer familiar with Rust/Android NDK), or about 2–3 months with 2 people. File access, fonts, stylus input, save-on-pause, and mobile layout are required.
- **Close to desktop feature completeness and releasable**: about 5–7 months or longer; the main cost is input compatibility, device testing, and UI rework.

**Recommended target platform:** Android tablet + stylus (Samsung Galaxy Tab S series, Lenovo Tab P11/P12, Xiaomi tablets, etc.), Android 10+ (API 29+), `arm64-v8a`, Vulkan preferred with GLES fallback retained. Do not make "phone + finger + full features" the v1 target.

---

## 1. Assessment Scope, Methodology, and Limitations

### 1.1 Scope

- `crates/paint-core`: 17,487 lines; pixels, tiles, layers, blending, brush engine, strokes, vector shapes, resampling, animation, puppet.
- `crates/paint-formats`: 11,338 lines; `.sai2`, PSD/PSB, OpenRaster, Clip Studio, image formats.
- `crates/paint-app`: 26,904 lines; egui editor window, panels, dialogs, input, settings, files, updates.
- `crates/paint-3d`: 3,985 lines; glTF/VRM/OBJ/FBX/PMX/DAE reading, pose, CPU rendering.
- `crates/paint-brush`: 1,653 lines; `paint-plugin`: 758 lines; the rest are desktop tools/test tools.

### 1.2 Methodology

1. Count crates, modules, dependencies, and platform conditional compilation.
2. Read `Cargo.toml`, `Cargo.lock`, `build.rs`, `.cargo/config.toml`, and `docs/`.
3. Inspect all usages of `cfg(windows)`, `cfg(xdg)`, `cfg(unix)`, `extern`, `Command`, `current_exe`, `temp_dir`, and `HOME`.
4. Verify against upstream source:
   - eframe 0.29.1 Android entry point support;
   - rfd 0.17.2 backend list;
   - arboard 3.6.1/3.7.0 platform modules;
   - winit 0.30.13 Android input and IME;
   - egui-winit 0.29.1 touch and clipboard handling;
   - wgpu 22.1 Android/Vulkan features.
5. Assign severities (P0 blocker, P1 high priority, P2 feature gap), effort estimates, and roadmap.

### 1.3 Limitations

- No Android cross-compilation was performed; Vulkan, touch, lifecycle, and file permissions were not verified on a device.
- Frame rate, peak memory, and pen latency on specific devices were not evaluated; these must be measured on 2–3 target tablets.
- Differences in distribution channels beyond Google Play policy were not evaluated; the text distinguishes "sideloading/F-Droid" and "Play Store".

### 1.4 Severity definitions

- **P0 (blocker)**: without fixing it, the app cannot build or cannot launch/save; must be done first.
- **P1 (high)**: the app launches but target users cannot use it normally (stylus, files, fonts, background saving, layout).
- **P2 (medium/low)**: feature gaps or experience issues that can be deferred or disabled as needed.

---

## 2. Repository Structure and Platform Assumptions

### 2.1 Crate overview

| Crate | Lines | Role | Android assessment |
|---|---:|---|---|
| `paint-core` | 17,487 | Drawing core, tiles, layers, blending, filters, animation, puppet | Portable; see 4.1 |
| `paint-formats` | 11,338 | `.sai2`/PSD/ORA/Clip/image read/write | Portable; font enumeration needs changes; see 4.2 |
| `paint-app` | 26,904 | egui editor, input, files, settings, updates | Currently not directly buildable; see 4.5/5 |
| `paint-3d` | 3,985 | 3D model reading, pose, CPU rendering | Portable; see 4.3 |
| `paint-brush` | 1,653 | Brush parameters, SAI 2/PS brush import | Portable |
| `paint-plugin` | 758 | Luau/WASM plugins | Portable; build risk see 4.4 |
| `paint-studio` | 1,060 | Brush/plugin workbench (standalone program) | Out of scope for this report; also depends on rfd |
| `paint-convert` | 509 | Batch converter (standalone program) | Out of scope; also depends on rfd |
| `paint-cli` | 408 | Command-line comparison/rendering tool | Portable, not required by the app |
| `pen-test` | 1,009 | Windows Ink/WinTab/X11 pen event recorder | Desktop only; not required by the app |
| `virtual-tablet` | 250 | Linux `/dev/uinput` virtual tablet | Linux only; not required by the app |

### 2.2 Platform-specific code distribution

| Location | Platform coupling | Impact on Android |
|---|---|---|
| [`pen.rs`](../../crates/paint-app/src/pen.rs) | Windows WinTab / X11 XInput 2 | Android has neither path; falls back to the generic empty `spawn` implementation and relies on touch `force` |
| [`virtual-tablet`](../../crates/virtual-tablet/src/main.rs) | Linux `uinput` | Not built, not used |
| [`pen-test`](../../crates/pen-test/src/main.rs) | Win32/X11 window | Not built, not used |
| [`files.rs`](../../crates/paint-app/src/files.rs) | `rfd` system file dialogs | **Cannot compile on Android**; see P0-1 |
| [`clip.rs`](../../crates/paint-app/src/clip.rs) | `arboard` system clipboard | **Cannot compile on Android**; see P0-2 |
| [`settings.rs`](../../crates/paint-app/src/settings.rs) | `%APPDATA%`/`XDG_CONFIG_HOME`/`HOME` | Android does not have these paths; settings/recovery/plugins/thumbnails all degrade |
| [`file_viewer.rs`](../../crates/paint-app/src/file_viewer.rs) | `/`, `HOME`, freedesktop Trash | Root directory cannot be browsed; no SAF; delete logic degrades to permanent deletion |
| [`update.rs`](../../crates/paint-app/src/update.rs) | `curl`, `tar`, `xdg-open`, replacing its own exe | Unavailable on Android; self-update must be disabled |
| [`i18n.rs`](../../crates/paint-app/src/i18n.rs) | Windows font directory, Linux `fc-match`, system locale environment variables | Chinese/Japanese/Korean UI may show tofu; automatic language selection fails |
| [`sai2_text.rs`](../../crates/paint-formats/src/sai2_text.rs) | `fc-list`/`fc-match` | Text layers cannot find fonts; existing `.sai2` text may not display |
| [`paint-app/build.rs`](../../crates/paint-app/build.rs) | Only sets `cfg(xdg)` on Linux/FreeBSD | Android does not set `xdg`; the code already has a `not(any(windows, xdg))` fallback, mostly safe |
| `.cargo/config.toml` | Only configures Windows gnullvm | Not applicable to Android and not harmful, but there is no Android configuration either |

### 2.3 Portability designs already present (bonus points)

The project has not entirely ignored non-desktop platforms; the following designs reduce the porting cost:

- `pen::spawn` has an empty implementation under `not(any(xdg, windows))`, indicating the input layer has an abstraction point ([`pen.rs:78`](../../crates/paint-app/src/pen.rs#L78)).
- `Clip::paste_pressed` has an egui fallback when the keyboard cannot be queried directly ([`clip.rs:117`](../../crates/paint-app/src/clip.rs#L117)).
- `file_viewer` is a complete custom-drawn file browser that does not rely on system dialogs and can serve as the basis for the Android file UI.
- The call sites of `show_viewport_immediate` handle `ViewportClass::Embedded`, falling back to an embedded window when the system does not support a second window ([`main.rs:4603`](../../crates/paint-app/src/main.rs#L4603), [`main.rs:9122`](../../crates/paint-app/src/main.rs#L9122)).
- `disk_use`/`memory_use` return empty values on non-Windows/non-xdg and will not crash ([`main.rs:13756`](../../crates/paint-app/src/main.rs#L13756)).
- Icons, translations, and the Phosphor font are all embedded into the binary via `include_bytes!`/`include_str!`; no runtime resource directory is needed.
- The core/formats/3D/plugin crates have no platform conditional compilation (except Windows code page/font enumeration).

---

## 3. Dependency and Build Portability

### 3.1 Key dependency matrix

| Dependency | Version (lock) | Purpose | Android | Notes |
|---|---|---|---|---|
| `eframe` | 0.29.1 | Window, event loop, renderer | **Conditionally usable** | Official Android support was added in 0.30; 0.29 requires manual `AndroidApp` integration via `event_loop_builder` |
| `egui` | 0.29.1 | UI | Usable | Pure Rust; touch/multi-touch are supported at the egui layer |
| `winit` | 0.30.13 | Window/events | Usable but limited | The Android backend only maps `MotionEvent` to `Touch`; no mouse hover/right/middle button, no pen type |
| `wgpu` | 22.1.0 | Vulkan/GLES rendering, GPU compositing/filters/3D | Usable (Vulkan/GLES) | Both Vulkan and GLES compile on Android; egui-wgpu 0.29 defaults to `PRIMARY | GL`, so GLES can be used when Vulkan is unavailable |
| `rfd` | 0.17.2 | System file dialogs | **Unavailable** | Officially supports only Windows/macOS/Linux&BSD/WASM; no Android backend implementation |
| `arboard` | 3.6.1 | System clipboard | **Unavailable** | `platform/mod.rs` only has linux/windows/osx; `Clipboard` unconditionally references `platform::Clipboard` |
| `x11rb` | 0.13 | X11 XInput 2 | Already excluded | Only a dependency under `cfg(any(linux, freebsd))` |
| `windows-sys` | 0.61/0.59 | Windows code page/pen testing | Already excluded | Only a dependency under `cfg(windows)` |
| `raw-window-handle` | 0.6 | Windows HWND | Already excluded | Only a dependency under `cfg(windows)` |
| `rusqlite` | 0.39 (bundled) | CSP brushes/`.clip` | Usable (NDK required) | Bundles SQLite C source, compiled with NDK clang |
| `mlua` | 0.12 (luau, vendored) | Luau plugins | Usable (with risk) | `luau0-src` is C++; requires NDK clang++/libc++ packaging |
| `ufbx` | 0.11 | FBX | Usable | C source, compiled with cc |
| `resvg`/`usvg` | 0.45 | SVG brush tips/shapes | Usable | Pure Rust |
| `zip`/`gif`/`png`/`tiff`/`zune` | — | Formats | Usable | Pure Rust or already cross-platform |
| `egui_dock` | 0.14 | Dockable panels | Usable | Matches egui 0.29; embedded windows on Android |
| `egui-phosphor` | 0.7.3 | Icon font | Usable | Matches egui 0.29 |

### 3.2 Why it currently cannot be built directly

Based on static dependency relationships, `cargo build --target aarch64-linux-android -p paint-app` will first hit two **compile-level blockers**:

1. **`rfd` has no Android backend**  
   `rfd`'s `backend.rs` uses `cfg(target_os = "linux"/"windows"/"macos"/wasm32)` to select the implementation; on Android, `FilePickerDialogImpl`/`FileSaveDialogImpl` have no implementation, while methods such as `FileDialog::pick_file` call these traits directly ([`file_dialog.rs:120-174`](https://docs.rs/rfd/0.17.2/src/rfd/file_dialog.rs.html)). Compilation therefore fails where the traits are unimplemented.

2. **`arboard` has no Android platform module**  
   `arboard 3.6.1`'s `platform/mod.rs` declares only `linux`, `windows`, `osx`; the `Clipboard` struct in `lib.rs` unconditionally includes `platform::Clipboard` ([`arboard platform/mod.rs`](https://docs.rs/arboard/3.6.1/src/arboard/platform/mod.rs.html)). Name resolution fails on Android and compilation does not pass.

Note: `egui-winit` itself already excludes `arboard` for Android (its `clipboard.rs` uses `cfg(all(feature = "arboard", not(target_os = "android")))`), so eframe itself can avoid this problem; the failure is `paint-app`'s direct dependency on `arboard`.

In addition, there are build structure issues:

- `paint-app` only has `[[bin]]`, no `[lib]`/`cdylib`. Android's `android-activity` requires the shared library to export `android_main`, which a pure bin cannot satisfy.
- There is no `[package.metadata.android]`, `AndroidManifest.xml`, Gradle project, or resource/permission configuration.
- There is no Android CI; `tools/` only has Linux/Windows/FreeBSD packaging scripts.

### 3.3 Android path for eframe 0.29

eframe 0.29.1's `NativeOptions` has no `android_app` field (added in 0.30), but the `event_loop_builder` hook already exists:

```rust
// Feasible approach for eframe 0.29 (not the officially recommended path)
let options = eframe::NativeOptions {
    event_loop_builder: Some(Box::new(move |builder| {
        builder.with_android_app(app);
    })),
    ..Default::default()
};
```

This comes from eframe's Android support PR #5318: before 0.30, `event_loop_builder` was already provided to hand `AndroidApp` to winit. **The 0.30 changelog explicitly says "Android support"**, and adds `NativeOptions::android_app`. Therefore:

- **Conservative approach**: keep using eframe 0.29, add the `android-native-activity` feature + `event_loop_builder` + your own `android_main`. This avoids a large-scale egui 0.30 API migration.
- **Safer approach**: upgrade to eframe/egui 0.30+, using the official `android_app` entry point; but you need to upgrade `egui_dock` and `egui-phosphor` in sync and handle egui 0.30+ breaking API changes (based on the changelog of the chosen version; compile once before upgrading). The `vendor/egui-wgpu` patch must also be re-evaluated.
- **Conclusion**: Doing a technical spike with 0.29 first saves the most time; if 0.29 runs into eframe-internal problems on Android, then upgrade.

### 3.4 Toolchain already present in the current environment

The local machine has installed:

- Rust targets: `aarch64-linux-android`, `armv7-linux-androideabi`, `i686-linux-android`, `x86_64-linux-android`.
- Android SDK: `$ANDROID_HOME` (local Android SDK installation directory), platform 36, build-tools 35/36.
- NDK: 27.0.12077973, 28.2.13676358.
- JDK 19, Gradle 8.13 (also in the workspace).

Therefore the "toolchain" is not the main obstacle; the main obstacles are dependencies, entry points, platform services, and interaction.

---

## 4. Layer-by-Layer Portability Analysis

### 4.1 `paint-core`: highly portable

**Conclusion: Can be used directly on Android, with almost no platform conditional compilation.**

Evidence:

- Dependencies are only `image-webp`, `jpeg-encoder`, `png`, `tiff`, `zune-core`, `zune-jpeg`, all pure Rust/cross-platform.
- No `std::process`, window, file dialog, or clipboard calls; only path APIs such as `temp_dir`/`current_exe` (see risks below).
- The thread pool uses `std::thread::scope` + `available_parallelism()`, which works on Android; but it parallelizes according to the device core count ([`paint-core/src/lib.rs:47`](../../crates/paint-core/src/lib.rs#L47)).
- The undo history memory budget defaults to 1 GiB and can be lowered in settings; see 9.3.
- The only performance concern: the compositing kernel only has an AVX2-specific implementation on `x86_64`; other architectures use scalar loops ([`simd.rs:76-87`](../../crates/paint-core/src/simd.rs#L76-L87)). On ARM it is not "cannot run", but there is no hand-written NEON, relying on compiler auto-vectorization; CPU compositing may be slower than on desktop.

**Android risks:**

- `/tmp` usually does not exist or is not writable, while `history_disk` uses `std::env::temp_dir()` for undo spilling ([`history_disk.rs:48`](../../crates/paint-core/src/history_disk.rs#L48)). Need to point `TMPDIR` at the app cache, or change `history_disk` to accept an injected path.
- 1 GiB default history + large canvas is easily killed by the system OOM killer on phones; 128–256 MiB is recommended for tablets.
- Large-canvas filters/resampling allocate the whole image at once (the `MAX_FLAT` 2 GiB path), so they should be limited on low-memory devices.

### 4.2 `paint-formats`: portable, fonts are the main gap

**Conclusion: Format reading/writing itself is portable; font enumeration and MP4 export are platform gaps.**

- `.sai2`, PSD/PSB, OpenRaster, Clip, PNG/JPEG/WebP/TIFF/BMP/TGA/QOI are all pure Rust implementations; `rusqlite` (CSP brushes) and `resvg` (SVG) can be compiled with NDK.
- `sai1.rs` ANSI layer name decoding uses `MultiByteToWideChar` on Windows and `from_utf8_lossy` on Android ([`sai1.rs:249-270`](../../crates/paint-formats/src/sai1.rs#L249-L270)); for old Japanese files it may be less accurate than on Windows, but not a blocker.
- **Fonts**: `font_files()` executes `fc-list` on non-Windows, and `find_font_file` uses `fc-match` ([`sai2_text.rs:289-345`](../../crates/paint-formats/src/sai2_text.rs#L289-L345)). Android has no fontconfig tools, so:
  - The font list for text layers is empty;
  - Existing `.sai2` text layers cannot find fonts by name, and `fallback()` cannot find `sans-serif` either;
  - The result may be blank or tofu, especially for Chinese text.
  - **Suggested fix**: Use `fontdb` to scan `/system/fonts`, `/product/fonts`, `/system_ext/fonts`, and the app-private font directory, matching by family/postscript name; this is more portable than `fc-list` and can also solve UI fonts at the same time.
- **MP4 export**: `anim_export.rs` launches external `ffmpeg` ([`anim_export.rs:104-119`](../../crates/paint-formats/src/anim_export.rs#L104-L119)). Android has no `ffmpeg` executable; GIF/APNG/PNG frames are usable, but MP4 should be disabled or switched to `MediaCodec`/`MediaMuxer` JNI.

### 4.3 `paint-3d`: portable

- `gltf`/`tobj`/`roxmltree` are pure Rust, `ufbx` is C (compilable with NDK).
- Rendering is multi-threaded CPU (`available_parallelism`), not dependent on desktop GPU APIs; the GPU 3D path is in `paint-app`, with CPU fallback.
- Android risks are model file source (SAF) and large-model memory, not platform APIs.

### 4.4 `paint-plugin`: portable, build needs verification

- Plugins are `.gsplugin` (zip + `plugin.txt` + `main.lua`/`.wasm`), with the Luau sandbox disabling file/network/system APIs; WASM is interpreted by `wasmi`. The design suits Android.
- `mlua`'s `vendored`/Luau is C++; under NDK it needs `clang++` and correct `CXX`/`libc++` linking. `luau0-src` builds usually work, but this is the compile point most worth verifying first in CI across the whole dependency tree.
- The plugin directory comes from `settings::dir()` ([`plugins.rs:17-19`](../../crates/paint-app/src/plugins.rs#L17-L19)); once the settings directory is fixed, it works.

### 4.5 `paint-app`: where most of the work is

**Conclusion: This is the desktop application shell with the most platform assumptions; it needs a two-layer transformation of "platform layer + mobile interaction layer".**

Key facts:

- 26,904 lines; `main.rs` is about 15,522 lines, 820 KB, a giant single-file module; high change risk, though module boundaries are fairly clear.
- The startup entry is `fn main()` ([`main.rs:14679`](../../crates/paint-app/src/main.rs#L14679)); there is no `android_main`.
- At startup it first tries wgpu, and on failure uses `Command::new(current_exe)` to relaunch itself ([`main.rs:14742-14762`](../../crates/paint-app/src/main.rs#L14742-L14762)). On Android, `current_exe` is not a re-executable APK entry, so this logic must be disabled.
- Default window 1360×900 ([`main.rs:14774`](../../crates/paint-app/src/main.rs#L14774)); Android ignores the size, but the layout is still computed using desktop proportions.
- The menu bar, fixed-width sidebars, bottom tabs, and status bar are all desktop layout; see section 10.
- Multiple windows: `show_viewport_immediate` has an Embedded fallback, so the brush library/detached panels degrade to embedded egui windows on Android; not a blocker, but the 900×560 library window is still too large on small screens ([`main.rs:4602`](../../crates/paint-app/src/main.rs#L4602)).
- Drag-and-drop files: `raw.dropped_files` only comes from winit file drop events ([`main.rs:13983`](../../crates/paint-app/src/main.rs#L13983)); Android has no such event and needs Intent/SAF.
- Updates, external links, self-update, and MP4 all assume desktop commands exist; see 6.7.

### 4.6 Desktop tools

`paint-studio`, `paint-convert`, `paint-cli`, `pen-test`, `virtual-tablet` are not required for the Android app. If the workbench/converter are ported in the future, they also depend on `rfd` and need the same platform adaptation.

---

## 5. P0: Build/Launch/Data Path Blockers

### P0-1 `rfd` causes compilation failure

**Symptom:** `paint-app` cannot compile for Android.

**Evidence:**

- `Cargo.toml` unconditionally depends on `rfd = { version = "0.17.2", default-features = false, features = ["xdg-portal"] }` ([`Cargo.toml:17`](../../crates/paint-app/Cargo.toml#L17)).
- `files.rs` calls `rfd::FileDialog` in a background thread ([`files.rs:138`](../../crates/paint-app/src/files.rs#L138)).
- rfd 0.17.2's officially supported platforms are only Windows, macOS, Linux & BSDs, WASM32; Android has no backend.

**Fix:**

1. Move `rfd` to `[target.'cfg(not(target_os = "android"))'.dependencies]`.
2. Return `false` for Android in `files::native()` ([`files.rs:64`](../../crates/paint-app/src/files.rs#L64)), so higher layers use the embedded path input/file browser directly.
3. Later replace with SAF (`ACTION_OPEN_DOCUMENT`/`ACTION_CREATE_DOCUMENT`); see 6.1.

### P0-2 `arboard` causes compilation failure

**Symptom:** Same as above.

**Evidence:**

- `Cargo.toml` unconditionally depends on `arboard` ([`Cargo.toml:18`](../../crates/paint-app/Cargo.toml#L18)).
- The `Clip` struct in `clip.rs` directly stores `arboard::Clipboard` ([`clip.rs:16`](../../crates/paint-app/src/clip.rs#L16)).
- arboard 3.6.1's `platform/mod.rs` has no Android branch, and `lib.rs` unconditionally uses `platform::Clipboard`.

**Fix:**

1. Remove the `arboard` dependency on Android and provide a stub for `Clip`: `set_image` returns `false`, `get_image` returns `None`.
2. Text clipboard: egui-winit already degrades to an in-app clipboard on Android (`egui_winit::clipboard` excludes arboard for Android), so in-app copy/paste still works; system-level text copying requires JNI `ClipboardManager`.
3. Image clipboard: use JNI `ClipboardManager` + `ContentResolver` to read/write URIs; or simply disable image clipboard in v1.

### P0-3 No `cdylib`/`android_main`

**Symptom:** Even if dependencies are fixed, the APK has no entry point.

**Evidence:**

- `paint-app/Cargo.toml` only has `[[bin]] name = "GrazySAI"`, no `[lib]`/`crate-type`.
- `main.rs` only has `fn main()`; eframe 0.29 has no `NativeOptions::android_app`, so you must call `event_loop_builder.with_android_app` yourself.

**Fix (recommended refactor):**

1. Move the contents of `main.rs` into `src/lib.rs` (or `src/app.rs`), keeping `PaintApp` and the modules; `crate::` paths remain unchanged.
2. Add a thin `src/main.rs`: `fn main() { grazysai::run_desktop(); }`.
3. Add to `Cargo.toml`:
   ```toml
   [lib]
   name = "grazysai"
   crate-type = ["cdylib", "rlib"]
   ```
   and add `android-native-activity` (or `android-game-activity`) to the eframe features; add a direct `winit` dependency at the same version as the lock for `EventLoopBuilderExtAndroid`.
4. Add an Android entry point to `lib.rs` (illustrative):
   ```rust
   #[cfg(target_os = "android")]
   #[no_mangle]
   fn android_main(app: winit::platform::android::activity::AndroidApp) {
       // Initialize paths/environment first, then start eframe
       android_platform::init(&app);
       eframe::run_native(
           "GrazySAI",
           eframe::NativeOptions {
               renderer: eframe::Renderer::Wgpu,
               run_and_return: false,
               event_loop_builder: Some(Box::new(move |b| {
                   use winit::platform::android::EventLoopBuilderExtAndroid;
                   b.with_android_app(app);
               })),
               ..Default::default()
           },
           Box::new(|cc| { /* Same creation logic as desktop */ }),
       )
   }
   ```
5. On Android, do not take the "respawn itself after wgpu failure" path; see P0-5.

### P0-4 Settings/temp/home paths are unavailable on Android

**Symptom:** The app launches, but settings are not saved, auto-recovery does not work, and plugins/brush library/thumbnails/recording all fail; undo history cannot be written to disk.

**Evidence:**

- `settings::dir()` checks `PAINT_SETTINGS`, `PAINT_VIRTUAL_PEN`, `APPDATA`, `XDG_CONFIG_HOME`, `HOME/.config` in order ([`settings.rs:39-62`](../../crates/paint-app/src/settings.rs#L39-L62)).
- Android apps usually have no `APPDATA`/`XDG_CONFIG_HOME`; `HOME` may be unset or be `/`, making `/.config/GrazySAI` unwritable. `dir()` may still return `Some`, so subsequent writes fail silently.
- `history_disk` uses `std::env::temp_dir()/GrazySAI-history-v2` ([`history_disk.rs:48`](../../crates/paint-core/src/history_disk.rs#L48)); Android's `/tmp` usually does not exist or is not writable.
- `file_viewer::home()` uses `HOME` ([`file_viewer.rs:841-843`](../../crates/paint-app/src/file_viewer.rs#L841-L843)).
- Recovery/recording/thumbnails/plugins/brush library all hang off `settings::dir()`.

**Fix:**

At the earliest stage in `android_main`, set:

```rust
let files = app.internal_data_path().unwrap();      // /data/user/0/<pkg>/files
let cache = app.internal_data_path().unwrap().join("cache"); // or the cache variant of app.internal_data_path
std::fs::create_dir_all(&files).ok();
std::fs::create_dir_all(&cache).ok();
std::env::set_var("PAINT_SETTINGS", files.join("GrazySAI/settings.txt"));
std::env::set_var("HOME", &files);
std::env::set_var("TMPDIR", &cache);
```

(In Rust 2021, `set_var` is still a safe API; if upgraded to edition 2024, it needs `unsafe` or explicit path injection instead.)

A better approach is to introduce `platform::paths()` and not rely on environment variables; but environment variables are the smallest change and can be used for the technical spike first.

### P0-5 Launcher/renderer fallback logic does not apply to Android

**Symptom:** When wgpu initialization fails, the app does not fall back correctly and may show a black screen/crash/fail to restart.

**Evidence:**

- On non-Windows, wgpu is chosen by default ([`main.rs:14722`](../../crates/paint-app/src/main.rs#L14722)).
- When wgpu fails, it saves `renderer=glow` and then relaunches via `Command::new(current_exe).spawn()` ([`main.rs:14742-14762`](../../crates/paint-app/src/main.rs#L14742-L14762)). On Android, `current_exe` is not an executable entry point; moreover, the winit event loop generally cannot be rebuilt twice in the same process.
- wgpu 22 compiles both Vulkan and GLES on Android; egui-wgpu 0.29's default backend set is `PRIMARY | GL`, so GLES is available when Vulkan is absent. But whether GLES is available depends on EGL/drivers, and the current fallback chain is "restart the process", which still needs changing.

**Fix:**

- Before startup on Android, do a one-time `wgpu::Instance` adapter probe, or directly read device capabilities; on failure choose `Renderer::Glow` in the same process, do not spawn.
- Or fix `Renderer::Wgpu` for v1 and release on supported devices; give a clear message when neither Vulkan nor GLES is available.
- Add an Android startup argument/setting for `PAINT_RENDERER=glow`.
- On Android, wgpu's GLES is already enabled by target conditions; use `WGPU_BACKEND=gl` to force-verify the GLES path without enabling the `webgl` feature.

### P0-6 No Android manifest/packaging configuration

**Symptom:** No APK; even if `.so` compiles, there is no way to install it.

**Evidence:**

- No `AndroidManifest.xml`, Gradle project, `[package.metadata.android]`, or ABI/permission/Activity configuration.
- `paint-app` is a bin, not a cdylib; no `android:hasCode`/`NativeActivity`/`GameActivity` configuration.

**Fix:** See section 11.

---

## 6. P1: Issues Preventing Target Users from Using the App Normally

### 6.1 File open/save: SAF and Intent

**Current state:**

- Desktop uses `rfd`; on Android, even if `rfd` is removed, `files.rs`'s `Pending` has no Android implementation.
- The embedded `file_viewer` can browse paths, but depends on `HOME`/`/`, and can only access paths the app has permission for.
- Saving goes through `paint_core::io::write_atomic`, a normal `std::fs` path write; it does not support `content://` URIs.
- Opening `.sai2` uses `std::env::args()` ([`main.rs:14709`](../../crates/paint-app/src/main.rs#L14709)); when launched from a file manager's "Open with" on Android, the path is in the Intent, not argv.
- There is no `ACTION_VIEW`/`ACTION_SEND` intent filter, and no `onNewIntent`.

**Three options on Android:**

| Option | Pros | Cons | Applicability |
|---|---|---|---|
| A. App-private directory + share/import | No permissions, safest, fast to implement | Users cannot organize files directly with a file manager; requires share/import | v1 MVP, Play Store |
| B. SAF (`ACTION_OPEN_DOCUMENT`/`ACTION_CREATE_DOCUMENT`) | Follows Android conventions; can access user-selected locations | Requires JNI/Kotlin; each open must copy `content://` to cache, save must write back to URI; path-based code needs an abstraction layer | Production product |
| C. `MANAGE_EXTERNAL_STORAGE` + existing path code | Smallest change; `file_viewer` almost directly usable | Play Store policy restrictions; on Android 11+ still cannot access `/Android/data`; requires runtime permission | GitHub/F-Droid sideloading |

**Recommendation:** For v1 use a mix of A/B (in-app "Library" directory + SAF import/export + share); do not request All Files Access right away. If time is extremely tight and only a sideload demo is needed, C can be used first.

**Implementation points:**

- Kotlin/Java side:
  - `ACTION_OPEN_DOCUMENT` to choose a file, `ContentResolver.openInputStream` to copy to `cacheDir/import/`, and hand the real path to Rust.
  - `ACTION_CREATE_DOCUMENT` to choose a destination; Rust writes to `cacheDir/export/` first, then Kotlin copies to the URI.
  - `ACTION_SEND`/`ACTION_VIEW` intent filters + `onNewIntent`.
- Rust side: add a `platform::files` trait, using `rfd` on desktop and JNI callbacks on Android; do not introduce URIs directly into the core format layer.
- App-private directory: `internal_data_path()` (not accessible to other apps) or `external_data_path()` (user-accessible via USB, but Android 11+ file managers restrict `Android/data`).

### 6.2 Stylus/touch input

**Current data flow:**

```text
Android MotionEvent
  → winit Android backend: only emits Touch { location, phase, force }
  → egui-winit: emits egui::Event::Touch and emulates the first finger as PointerButton/Moved
  → paint-app: reads Touch.force into touch_force; pressure() uses it
```

**Already available:**

- **Pressure**: winit passes `MotionEvent.getPressure()` out as `Force::Normalized`, egui-winit converts it to `Event::Touch.force`, and the app uses it as pen pressure in `pressure()` ([`main.rs:6078-6081`](../../crates/paint-app/src/main.rs#L6078-L6081), [`main.rs:11341-11353`](../../crates/paint-app/src/main.rs#L11341-L11353)). S Pen/active pens usually provide 0..1 pressure; **this is the only pen capability that works out of the box on Android**.
- **Single-finger drawing**: egui-winit emulates the first finger as the left mouse button, so the canvas can start/end strokes.
- **Long press**: egui's `InputOptions` supports "hold still for 0.8 seconds = secondary click", so context menus theoretically work; but the canvas has already started a stroke on touch down, so a long press may draw a dot at the same time.
- **Two-finger zoom**: egui 0.29's `InputState::zoom_delta()` supports multi-touch; the app calls `i.zoom_delta()` in the canvas ([`main.rs:11308`](../../crates/paint-app/src/main.rs#L11308)), so pinch zoom theoretically works. But the app has no state machine to "cancel the current stroke when a second finger goes down", so it needs device verification and fixes.

**Missing:**

| Capability | Desktop source | Android fact | Impact |
|---|---|---|---|
| Pen tilt/azimuth | WinTab `DVC_ORIENTATION`, XInput `Abs Tilt X/Y` | winit only passes `Touch.force`, no tilt | Brush dynamics that depend on tilt, tilt shading, etc. fail |
| Pen rotation | WinTab twist, XInput `Abs Rotation` | Same as above | Rotation-based dynamics fail |
| Eraser end | WinTab `TPS_INVERT`, XInput device name | winit does not expose `MotionEvent.getToolType()` | Inverted nib cannot act as eraser |
| Pen side buttons | Middle/right button mapping | winit does not expose `getButtonState()` | Pen side buttons cannot be mapped |
| Hover | Mouse/pen hover | winit Android does not handle `ACTION_HOVER_MOVE` | No brush circle/preview when the nib is not touching |
| Palm rejection | Driver/system | winit does not distinguish `TOOL_TYPE_FINGER`/`STYLUS` | Palm/finger draws lines; Samsung's system palm rejection does not necessarily cover third-party apps |
| Two-finger pan | Middle mouse button/space/hand tool | The app only reads `scroll`/`middle`/`space`, not multi-touch translation | On touchscreens, users must switch to the "hand" tool first |
| Mouse right/middle button | winit MouseInput | winit's Android backend maps MotionEvent only to Touch, with no mouse events | Side buttons and right-click menus depend on long press |

**Conclusion:** Pressure is enough to "be able to draw", but not enough to "feel like SAI". If target users are S Pen/active pen users, **an Android-native input layer must be added**, otherwise it is only a "finger drawing demo".

**Recommended implementation (in increasing cost order):**

1. **First build an app-layer gesture state machine** (1–2 weeks):
   - Use `i.multi_touch()` to detect ≥2 fingers and cancel/roll back the current stroke when the second finger goes down;
   - Two-finger pan/zoom;
   - Long press does not draw a dot (delay 150–250 ms before starting the stroke, or decide after distinguishing pen/finger).
2. **Read `MotionEvent` extended axes via JNI** (2–4 weeks):
   - In a Kotlin custom `View`/`NativeActivity` subclass, read `getToolType()`, `getAxisValue(AXIS_TILT)`, `getOrientation()`, `getButtonState()`, `getActionMasked()`;
   - Write `(tool, pressure, tilt, orientation, buttons, hover)` into a thread-safe queue via JNI;
   - Rust reads and injects `egui::Event::Touch`/custom events in each frame's `raw_input_hook`, while suppressing winit's duplicate touches (or only using its own events).
3. **Fork/patch winit + egui-winit** (4–6 weeks):
   - Add `WindowEvent::Stylus` to the winit Android backend or add tool/tilt/buttons fields to `Touch`;
   - Pass through egui-winit to egui custom events;
   - This is the cleanest long-term solution, but requires maintaining a fork and re-merging when upgrading winit.
4. **GameActivity/GameTextInput**: If you later want to seriously do text input, GameActivity is more suitable than NativeActivity; but winit currently still does not consume GameTextInput text events, so it needs changing too.

#### Verified on device: firmware-level hover rejection (2026-12-18)

Verified on OnePlus Pad 2 Pro with the built-in OnePlus Pencil Pro and with an external Wacom Intuos Pro M:

- While the OnePlus Pencil Pro is hovering over the canvas, a finger tap on the side panels and a two-finger pan/zoom do not work. With the app's `touch-dbg` diagnostic in `adb logcat`, **no finger `TouchPhase::Start` appears during the hover**; only stylus hover events reach the app.
- With the external Wacom pen hovering, finger taps and two-finger gestures work normally.
- Moving the built-in OnePlus pen out of its hover range restores finger input.

This matches the hardware/firmware-level full-screen hover rejection described in the stylus/palm-rejection assessment above: while the internal pen is hovering, the touch controller stops reporting finger touches, so the events never reach `winit` or `paint-app`. It cannot be bypassed in application code. Consequently, simultaneous finger gestures/clicks during hover are not expected with this internal pen on this tablet; use an external pen that does not trigger the internal panel's hover rejection (verified with Wacom), or lift the internal pen out of hover range first. The app's per-pointer touch source/force state and `ACTION_CANCEL` / `FLAG_CANCELED` rollback remain necessary for devices and cases where partial finger events are still delivered.

### 6.3 Text input, IME, and text layers

**Current state:**

- Canvas/layer name/search/text tools total about 29 `TextEdit` usages (`main.rs`, `file_viewer.rs`, `customize.rs`, etc.).
- egui-winit 0.29 can handle `WindowEvent::Ime`, but from winit 0.30.13's Android backend source, **it does not emit `WindowEvent::Ime`**; it only handles `InputEvent::MotionEvent` and `InputEvent::KeyEvent`.
- winit's Android `set_ime_allowed(true)` calls `show_soft_input(true)` ([winit android/mod.rs](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/mod.rs)), but `set_ime_cursor_area` is an empty implementation, so the soft keyboard may cover the input field; and it is known that on some Android versions `showSoftInput` may not take effect ([winit #4126](https://github.com/rust-windowing/winit/issues/4126)).
- Chinese/Japanese/Korean IMEs usually commit via `InputConnection.commitText` rather than `KeyEvent`; winit does not consume this path, so **CJK input is basically unavailable**. Whether the English soft keyboard works depends on whether the IME sends `KeyEvent`; actual testing is needed.
- Text layer rendering also overlaps with the font issue in 4.2: even if input works, it may display as tofu.

**This is a hard flaw for Chinese users:** Layer renaming, canvas naming, text layers, command search, and path input in settings all depend on the soft keyboard.

**Fix suggestions:**

- Short term: For v1, explicitly state "text input only supports hardware keyboards/English soft keyboards", and mark text layers as experimental; or provide a simple in-app ASCII input panel.
- Medium term: Use Kotlin `EditText` to bring up the system IME, and pass the string back to Rust (JNI) after commit. This is faster than fixing winit IME, but the UI briefly leaves egui.
- Long term: Patch winit/egui-winit to connect to `InputConnection`'s `setComposingText`/`commitText` and map them to `egui::Event::Ime`; or switch to GameActivity + GameTextInput.
- Fonts: see the `fontdb` solution in 4.2.

### 6.4 Fonts and Chinese UI

**Current state:**

- `i18n::install_fonts` only loads egui's default font + Phosphor; CJK fonts are located in `cjk_font()` via the Windows font directory or Linux `/usr/share/fonts/...`, finally using `fc-match` ([`i18n.rs:181-211`](../../crates/paint-app/src/i18n.rs#L181-L211)).
- Android has no fontconfig; `/usr/share/fonts` does not exist and `WINDIR` does not exist; therefore Chinese/Japanese/Korean UI displays as tofu.
- Automatic language selection reads environment variables such as `LC_ALL`/`LANG` ([`i18n.rs:110-116`](../../crates/paint-app/src/i18n.rs#L110-L116)); Android app processes usually do not have these, so it defaults to English.
- Text layer font enumeration also depends on `fc-list` (see 4.2).

**Fix suggestions:**

1. Add an Android branch to `i18n::cjk_font` to scan:
   - `/system/fonts/NotoSansCJK-Regular.ttc` (note the SC/TC/JP/KR indices in the TTC)
   - `/system/fonts/NotoSansSC-Regular.otf`
   - `/system/fonts/DroidSansFallback.ttf`
   - `/product/fonts/...`, `/system_ext/fonts/...` (OEM differences)
2. More robust: introduce `fontdb`, scan the above directories, and look up by family name; reuse the same logic in `sai2_text`, replacing `fc-list`/`fc-match`.
3. If the device has no suitable CJK font, bundle a Noto Sans SC subset with the APK (note the OFL license and the 10–20 MB size); or provide a "UI font" setting.
4. Automatic language selection: read from `AndroidApp`'s `Configuration` or JNI `Locale.getDefault()`; do not rely on `LANG`.
5. Note: `egui`'s default fonts do not include CJK; you must load them explicitly with `FontData`, not just look up the name with `fontdb`.

### 6.5 Lifecycle and data safety

**Current state:**

- Auto-recovery runs at intervals in `update()` (`recovery_min` defaults to 3 minutes); after the app goes to the background, winit stops rendering and the timer no longer advances.
- No save logic is implemented for `onPause`/`onStop`/`Suspended`; `on_exit` is only called on normal exit ([`main.rs:13865`](../../crates/paint-app/src/main.rs#L13865)).
- Under low memory, Android can kill the process outright; `on_exit` is not guaranteed to run and unsaved content is lost.
- Back button: winit maps Android Back to `BrowserBack` ([winit keycodes.rs](https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/keycodes.rs)), which the app does not handle; it may finish the Activity without prompting to save.

**Fix suggestions:**

- In Kotlin `onPause`/`onStop`, call Rust's "save recovery snapshot" function (JNI), or set an atomic flag so the next frame performs recovery save immediately.
- In `update()`, detect `ctx.input(|i| i.viewport().focused)` changing from true to false and save recovery immediately.
- For the back button: intercept `BrowserBack` and show "Save/Discard/Cancel"; or use Kotlin `OnBackPressedDispatcher`.
- Lower the auto-recovery interval (mobile 30–60 seconds) and use the app-private directory; recovery file writes must be atomic (the existing `write_atomic` works).
- Handle `Suspended`/`Resumed`: ensure the document is not lost when releasing/rebuilding GPU resources; eframe handles the surface, but app-side large texture caches need cleaning up.

### 6.6 Clipboard and system integration

- Text: egui-winit's Android fallback is an in-app clipboard, **not the system clipboard**; `Ctrl+C/V` works within the app, not across apps.
- Image: `arboard` is unavailable; `Clip::get_image` should be empty on Android.
- Fix: JNI `ClipboardManager` for text; `ContentResolver`/`ClipData` for images; or keep only an in-app text clipboard for v1.
- External links (`update::open_url`) call `xdg-open` on Android and will fail ([`update.rs:104-118`](../../crates/paint-app/src/update.rs#L104-L118)); should be changed to `Intent.ACTION_VIEW`.

### 6.7 Updates, MP4, and desktop commands

| Feature | Current state | Android result | Suggestion |
|---|---|---|---|
| Self-update | `curl` download, `tar` extract, replace its own exe ([`update.rs:136-140`](../../crates/paint-app/src/update.rs#L136-L140), [`update.rs:336`](../../crates/paint-app/src/update.rs#L336)) | No `curl`; APK cannot replace itself | Disable self-update on Android; use app store/F-Droid/GitHub APK |
| Check for updates | `curl` GitHub API on every launch | Failure prompt/pointless requests | Disable `check_updates` by default on Android |
| Open links | `xdg-open` | Fails | JNI `ACTION_VIEW` |
| MP4 export | External `ffmpeg` | No ffmpeg | Disable MP4 or use `MediaCodec` |
| Drag-and-drop open | winit `DroppedFile` | No events | SAF/Intent |
| File associations | None | None | manifest intent filter + `onNewIntent` |

### 6.8 UI/UX: desktop layout and touch targets

**Quantified current state:**

- UI font 12 pt, button padding 4×1, `interact_size` 18×18 ([`sai_ui.rs:80-92`](../../crates/paint-app/src/sai_ui.rs#L80-L92)). Android's recommended touch target is 48×48 dp; 18 dp is only about 37%.
- Non-dock layout: layer/navigation column fixed at 186 dp, color/tool column fixed at 236 dp ([`main.rs:14564-14567`](../../crates/paint-app/src/main.rs#L14564-L14567)); total 422 dp.
- Dock layout splits into 20%/14% columns based on 1400 px ([`dock.rs:46-48`](../../crates/paint-app/src/dock.rs#L46-L48)).
- Default window 1360×900; the menu bar is a single-line `egui::menu::bar` with no wrapping ([`main.rs:8084`](../../crates/paint-app/src/main.rs#L8084)).
- `ui_scale` can range 1.0–2.0 ([`main.rs:2296-2297`](../../crates/paint-app/src/main.rs#L2296-L2297)), but it is `ctx.set_zoom_factor`, which shrinks the logical usable area:  
  - 800 dp wide tablet + 2× UI = 400 logical points; 186+236=422 points, so the canvas width becomes negative;
  - 1280 dp wide tablet + 2× UI = 640 points, leaving only 218 points for the canvas.
- Android 15 (target 35) is edge-to-edge by default; currently system bar/IME insets are not read, so the top menu and bottom status bar may be covered by the status bar/gesture bar/keyboard. Need Kotlin to read `WindowInsets` and add margins to egui panels, or use a non-edge-to-edge theme for Android (the latter is only a stopgap).
- Therefore **touch cannot be solved merely by scaling up the UI**; a mobile layout must be built.

**Recommended tablet layout (v1):**

- Full-screen canvas; keep only one compact menu/command button at the top; place a collapsible toolbar (brush, color, layers, undo/redo) at the bottom or right.
- Layers/color/tools become drawers/bottom panels instead of fixed sidebars; hidden by default, expand on tap.
- Change the menu to "hamburger menu + search"; do not cram 10 menus into one row.
- `interact_size` at least 44–48 dp; font 14–16 dp; wider sliders.
- Two-finger pan/zoom; single-finger drawing; long press for context menu; back key save prompt.
- Landscape by default on large screens; portrait must at least keep the canvas usable; do not support full functionality in phone portrait in the first version.
- `ui_scale` only in the 1.0–1.3 range for fine-tuning, not as the main adaptation means.

**Conclusion:** Phones (< 7 inches, 360–430 dp wide) are not suitable for the current UI; 7–13 inch tablets in landscape are viable, but the panel layout still needs redoing.

### 6.9 P2: Features that can be deferred or disabled outright

These are not v1 blockers, but must be explicitly disabled or marked "Not supported yet" in the Android build:

- Self-update/update check on launch (change to store/F-Droid updates).
- MP4 export (keep GIF/APNG/PNG frames).
- Drag-and-drop file open (use SAF/Intent instead).
- Multiple windows/detached panels (currently degrade to embedded windows and can be kept).
- Memory-heavy features such as large 3D models, large PSD/PSB files, CPS brush import (limit by device or defer).
- `paint-studio`, `paint-convert`, `paint-cli`, `pen-test`, `virtual-tablet` (not part of the Android app).
- Virtual tablet/virtual pen test parameters (keeping `PAINT_VIRTUAL_PEN` on Android may actually help automated testing, but is not a user feature).

---

## 7. Input Capability Matrix (Desktop vs. Current Android)

| Capability | Desktop (Windows/Linux) | Current Android | Target |
|---|---|---|---|
| Pen pressure | Windows Ink / WinTab / XInput 2 | Touch.force available | Keep; calibration curve |
| Tilt/azimuth | WinTab/XInput | None | Needs MotionEvent AXIS_TILT/JNI or winit patch |
| Pen rotation | WinTab twist/XInput rotation | None | Needs JNI/winit patch |
| Eraser end | WinTab/XInput device name | None | Needs `getToolType()` |
| Pen side buttons | Middle/right button mapping | None | Needs `getButtonState()` |
| Hover | Mouse/pen hover | None | Needs `ACTION_HOVER_MOVE` |
| Palm rejection | Driver/system | None (depends on OEM) | Filter by tool type |
| Single-finger drawing | Left mouse button | Available (touch emulation) | Usable, but needs to be distinguished from gestures |
| Two-finger zoom | Ctrl+wheel/trackpad | egui multi-touch `zoom_delta` theoretically usable, unverified; conflicts with drawing | Add gesture state machine |
| Two-finger pan | Middle button/space/hand tool | None | Use `multi_touch().translation_delta` |
| Long-press menu | Right button | egui long press = secondary click, but a stroke starts first | Delay stroke start/distinguish tool type |
| Soft keyboard text | System IME | No Ime events; CJK basically unavailable | JNI EditText or patch winit |
| Keyboard shortcuts | Full | Hardware keyboard only; soft keyboard incomplete | Keep; add buttons on mobile |
| Back button | None | `BrowserBack` unhandled | Intercept and prompt to save |

---

## 8. File and Data Path Topics

### 8.1 Paths the app depends on

| Purpose | Code location | Usable Android path | Notes |
|---|---|---|---|
| Settings | `settings::dir()` | `<files>/GrazySAI/settings.txt` | Inject via `PAINT_SETTINGS` |
| Undo spill | `history_disk::dir()` | `<cache>/GrazySAI-history-v2` | Inject `TMPDIR` |
| Recovery snapshot | `recovery.rs` | `<files>/GrazySAI/recovery...` | Must save on pause |
| Recording | `recording.rs` | `<files>/GrazySAI/recordings` | When unsaved |
| Thumbnails | `file_viewer::cache_dir()` | `<files>/GrazySAI/thumbnails` | Can be cleaned |
| Plugins | `plugins::dir()` | `<files>/GrazySAI/plugins` | `.gsplugin` |
| Brush library | `library` | `<files>/GrazySAI/...` | Resources |
| Brush textures/brush tips | `paint_core::paper::user_dir` | `<files>/GrazySAI/brushtex` etc. | Derived from the settings directory |
| File browser start | `file_viewer::home()` | `<files>` or `/storage/emulated/0` | Requires permissions |
| Trash | `file_viewer::delete` | None (Trash only under `cfg(xdg)`) | Direct deletion on Android; needs confirmation |
| Update temp files | `update.rs` | Not applicable | Disable updates |
| Crash log | `main` panic hook | `<files>/GrazySAI/crash.log` | Needs settings directory |

### 8.2 Storage access options comparison

| Option | Permissions | Can access | Code changes | Distribution restrictions |
|---|---|---|---|---|
| App-private directory | None | `<files>`/`<cache>` | Minimal | Users cannot easily manage directly |
| `external_data_path()` | None | `/sdcard/Android/data/<pkg>/files` | Small | Android 11+ file manager restrictions |
| SAF | None | User-selected directories/files | Medium (JNI) | None |
| `MANAGE_EXTERNAL_STORAGE` | Runtime "All files access" | Most of shared storage | Small | Strict Play Store restrictions |
| MediaStore | `READ_MEDIA_IMAGES` | Image/video collections | Medium | Only suitable for images, not `.sai2` |

**Recommendation:**

- **v1 (sideload/F-Droid)**: app-private directory + SAF import/export + share; if necessary provide an "All files access" toggle as an advanced option.
- **Play Store**: only use SAF/MediaStore; do not request All Files Access.
- **Do not** save `.sai2` directly to `content://`; write to a temp file first, then let Kotlin copy it.

### 8.3 Intent integration

- Open: `ACTION_VIEW` + MIME (`.sai2` has no standard MIME; `application/octet-stream` or custom `application/x-grazysai` can be used), `onNewIntent` reads `content://`, copies to cache, then `open(path)`.
- Share: `ACTION_SEND` + `FileProvider` or MediaStore; most useful when exporting PNG/PSD.
- Save: `ACTION_CREATE_DOCUMENT`, returns URI; Rust writes cache, Kotlin copies.
- Note `launchMode="singleTask"` to avoid opening multiple Activity instances; handle `onNewIntent`.

### 8.4 Atomic writes and file locks

- `paint_core::io::write_atomic` uses a temp file in the same directory + `sync_all` + `rename` ([`io.rs:30-49`](../../crates/paint-core/src/io.rs#L30-L49)). Generally usable on Android's FUSE/MediaProvider, but `sync_all` may be slow.
- `recovery` uses `File::try_lock` to prevent multiple instances ([`recovery.rs:43-58`](../../crates/paint-app/src/recovery.rs#L43-L58)); `flock` is available on Android, but confirm multiple Activity instances do not break it.
- When saving to SAF, do not `rename` directly on the URI; write to an app-private temp file first, then copy.

---

## 9. Graphics, Performance, and Packaging

### 9.1 Render backends

- `paint-app` enables both `glow` and `wgpu` ([`Cargo.toml:16`](../../crates/paint-app/Cargo.toml#L16)).
- Non-Windows defaults to wgpu; Windows defaults to glow ([`main.rs:14722`](../../crates/paint-app/src/main.rs#L14722)).
- wgpu 22.1 enables `dx12`/`metal`/`webgpu`/`wgsl` by default; on Windows/Linux/Android, the Vulkan and GLES backends are enabled by default via target conditional compilation (wgpu 22's `Cargo.toml` comment explicitly says this). egui-wgpu 0.29's default `supported_backends` is `PRIMARY | GL` ([`vendor/egui-wgpu/src/lib.rs:290-292`](../../vendor/egui-wgpu/src/lib.rs#L290-L292)), so GLES fallback is available by default, not just Vulkan.
- Custom GPU paths:
  - `gpu_composite` uses compute shaders + storage buffers and checks `max_storage_buffers_per_shader_stage` and texture dimensions; on failure it returns `None` and uses CPU ([`gpu_composite.rs:170-180`](../../crates/paint-app/src/gpu_composite.rs#L170-L180)).
  - `gpu_filter` uses `Rgba32Float` storage textures + `rgba32float` writes; it checks `max_storage_textures_per_shader_stage` and uses an error scope for fallback ([`gpu_filter.rs:164-176`](../../crates/paint-app/src/gpu_filter.rs#L164-L176)).
  - `gpu_3d` uses depth/vertex buffers and checks texture dimensions.
- Mobile GPUs (Adreno/Mali) vary in support for 32-bit float storage images, storage buffer counts, and workgroup sizes; these checks are good, but still verify on target devices that it does not "stutter after falling back to CPU".

### 9.2 ARM performance

- The compositing kernel only has an `x86_64` AVX2-specific implementation; other architectures use scalar code ([`simd.rs:76-87`](../../crates/paint-core/src/simd.rs#L76-L87)).
- Filters, resampling, and blending make heavy use of `std::thread::scope`; on Android they parallelize according to core count; on big.LITTLE it may be necessary to cap the thread count at 4–6 to avoid small cores slowing things down.
- 4K canvas + many layers + 100-step undo will be very memory-heavy on tablets; GPU compositing can ease display, but saving/filters still run on CPU.
- It is recommended to test first on target devices:
  - 4K canvas with 10 layers, frame time for one stroke;
  - Gaussian blur 50 px;
  - Saving PSD/SAI2;
  - Memory after 100 undo steps.

### 9.3 Memory and history

- Undo history RAM defaults to 1 GiB (`Options::default`'s `history_mb: 1024`, [`main.rs:714`](../../crates/paint-app/src/main.rs#L714)), and writes to `history_disk` per settings ([`main.rs:2344`](../../crates/paint-app/src/main.rs#L2344)).
- Recommendations for Android:
  - Tablet default 128–256 MiB;
  - Move disk spill to the cache directory;
  - Dynamically limit canvas size based on device memory (e.g., 8K instead of 30K);
  - Clean caches and preview textures on `onTrimMemory`/`Suspended`.
- `largeHeap="true"` can be a v1 stopgap, but is not a long-term solution.

### 9.4 16 KB pages, ABI, and NDK

- Android 15 begins supporting 16 KB pages; Google Play has 16 KB compatibility requirements for new apps/updates with targetSdk 35+. NDK r27+ supports it, and r28 defaults to 16 KB; the local machine has NDK 27/28, and 28 is recommended.
- ABI: `arm64-v8a` required; `armeabi-v7a` optional (old tablets); `x86_64` for emulators.
- 32-bit devices/emulators may run out of memory; at least guarantee arm64 real devices.

### 9.5 Dependency build risks

| Dependency | Risk | Verification method |
|---|---|---|
| `rusqlite` bundled | NDK clang compiles SQLite, usually OK | `cargo ndk -t arm64-v8a build -p paint-app` |
| `ufbx` | C, usually OK | Same as above |
| `mlua`/`luau0-src` | C++, libc++ linking | Build `paint-plugin` separately first |
| `resvg`/`usvg` | Pure Rust, may be slower | Same as above |
| `wgpu`/`naga` | Pure Rust, large compile volume | Same as above |
| `eframe`/`glutin` | Glow fallback needs EGL; wgpu's GLES also depends on EGL | Test `WGPU_BACKEND=gl` on a Vulkan-less emulator |

---

## 10. Build and Packaging Plan

### 10.1 Recommended approach: Gradle + `cargo-ndk`

Suitable for a production product that needs Kotlin/JNI (SAF, clipboard, lifecycle, Intent).

```text
android/
  app/
    build.gradle.kts
    src/main/AndroidManifest.xml
    src/main/java/io/github/grazyping/grazysai/MainActivity.kt
    src/main/jniLibs/arm64-v8a/libgrazysai.so   # cargo ndk output
```

```bash
rustup target add aarch64-linux-android
export ANDROID_NDK_HOME="$ANDROID_HOME/ndk/28.2.13676358"
cargo ndk -t arm64-v8a -o android/app/src/main/jniLibs build --release -p paint-app
cd android && ./gradlew assembleRelease
```

Activity choice:

- **NativeActivity**: `android:hasCode="false"`, `android:name="android.app.NativeActivity"`, `meta-data android:name="android.app.lib_name" android:value="grazysai"`. Easiest, but text input/lifecycle callbacks are weak.
- **GameActivity**: suitable for games/input; the text input API is more complete, but it requires the GameActivity dependency; winit's `android-game-activity` feature is available.
- **Custom Activity**: subclass NativeActivity/GameActivity, `hasCode="true"`, implement JNI, SAF, permissions, `onPause`, `onNewIntent`, and the back button in Kotlin. **Recommended for production products.**

### 10.2 Quick verification: `cargo-apk` / `xbuild`

If it is only a 1–2 week technical spike, you can use `cargo-apk` or `xbuild`:

```bash
cargo install cargo-apk
.\scripts\build-android.ps1 --release
# or manually:
cargo --config 'patch.crates-io.winit.path="vendor/winit"' apk build -p paint-app --lib
```

Notes:

- cargo-apk has some historical pitfalls with workspace bin/lib, NDK versions, and libc++ packaging; Gradle is still recommended for real projects.
- You need to add `[package.metadata.android]` to `paint-app/Cargo.toml` (package name, min/target SDK, icon, activity).
- eframe 0.29 requires manual `android_main` + `event_loop_builder`; 0.30 can use the `android_app` field directly.
- The Android input patch in `vendor/winit` is only enabled in `scripts/build-android.ps1`; a normal desktop `cargo build` does not load it.

### 10.3 Manifest draft

```xml
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="io.github.grazyping.grazysai">

  <uses-sdk android:minSdkVersion="29" android:targetSdkVersion="35" />

  <!-- Optional: only when self-update/external links are needed; disabling update checks is recommended for the Android version -->
  <uses-permission android:name="android.permission.INTERNET" />

  <!-- The SAF approach does not need storage permissions; only the All Files approach does -->
  <!-- <uses-permission android:name="android.permission.MANAGE_EXTERNAL_STORAGE" /> -->

  <application
      android:label="GrazySAI"
      android:icon="@mipmap/ic_launcher"
      android:hasCode="true"
      android:largeHeap="true"
      android:allowBackup="false"
      android:theme="@style/Theme.GrazySAI">

    <activity
        android:name=".MainActivity"
        android:exported="true"
        android:launchMode="singleTask"
        android:screenOrientation="sensorLandscape"
        android:configChanges="orientation|screenSize|screenLayout|smallestScreenSize|keyboardHidden|uiMode|density">

      <intent-filter>
        <action android:name="android.intent.action.MAIN" />
        <category android:name="android.intent.category.LAUNCHER" />
      </intent-filter>

      <intent-filter>
        <action android:name="android.intent.action.VIEW" />
        <category android:name="android.intent.category.DEFAULT" />
        <data android:mimeType="application/octet-stream" />
      </intent-filter>

    </activity>
  </application>
</manifest>
```

Notes:

- `configChanges` avoids Activity recreation on rotation causing `android_main` to enter twice; meanwhile the app must handle `Resized`/surface recreation.
- `sensorLandscape` is the safe v1 choice; portrait support needs a mobile layout.
- `largeHeap` is only a stopgap; it can be enabled for the first version and memory reduced later.
- `allowBackup` is off to avoid backing up unfinished large files to the cloud.
- If using NativeActivity, `hasCode="false"` + `android.app.NativeActivity`; if using a custom Activity, `hasCode="true"`.

### 10.4 Versioning, signing, and CI

- versionCode is recommended as `major*10000 + minor*100 + patch` (1.4.11 → 10411).
- Signing: CI injects the keystore (base64 + password); do not commit it to the repository.
- CI: Ubuntu + NDK + Rust target + Gradle; first run `cargo test -p paint-core -p paint-formats` (host), then build the APK; optionally use Firebase Test Lab/self-hosted devices for smoke tests.
- Because release uses `lto = "fat"`, `codegen-units = 1`, Android release builds will be very slow; `thin` LTO can be used for Android separately.

### 10.5 If upgrading to eframe 0.30+

- Change the entry to `NativeOptions { android_app: Some(app), .. }`; `event_loop_builder` is no longer needed.
- Need to migrate the egui API and `egui_dock`/`egui-phosphor` versions; the `vendor/egui-wgpu` patch may already be fixed upstream and needs re-evaluation.
- The upgrade brings an extra 1–3 weeks of migration and regression testing cost; unless the 0.29 Android path hits hard problems, upgrading at the same time as porting is not recommended.

---

## 11. Effort and Roadmap

### 11.1 Phased estimates

Assumptions: 1 developer familiar with Rust + Android NDK, 3 target tablets, excluding art/translation; estimates are in "person-weeks".

| Phase | Content | Estimate |
|---|---|---:|
| 0. Technical spike | Directory restructure, `android_main`, gating rfd/arboard, getting `cargo-apk` working, drawing one stroke with touch | 1–2 weeks |
| 1. Launches + saves | Path injection, settings/recovery/history directories, disable self-update, back button, launcher fallback | 2–3 weeks |
| 2. File access | SAF open/save, import/export, Intent, share; or All Files + permissions | 2–4 weeks |
| 3. Stylus input | Gesture state machine, JNI MotionEvent extensions, palm rejection, pen side buttons/eraser/tilt (per scope) | 3–5 weeks |
| 4. Mobile UI | Tablet layout, toolbar/drawers, touch targets, menus, status bar insets, font scaling | 3–5 weeks |
| 5. Text/fonts | fontdb, CJK UI, text layers, IME/JNI EditText | 2–3 weeks |
| 6. Performance/compatibility | Vulkan/GLES fallback, memory limits, NEON/threads, 16 KB, device matrix | 2–3 weeks |
| 7. Testing/release | Real-device regression, crashes/recovery, signing, CI, documentation | 2–3 weeks |
| **Total** | MVP (0–5, part of 6) | **13–22 person-weeks** |
| **Total** | Close to complete (0–7, including buffer) | **20–30 person-weeks** |

### 11.2 Assessment of three targets

| Target | Estimate | Conclusion |
|---|---|---|
| Technical demo (can launch, draw, and open `.sai2` in the app directory) | 3–5 weeks | **Feasible**, do first |
| Tablet + pen MVP (SAF, pressure, basic gestures, tablet layout, save on pause) | 3–5 months (1 person) / 2–3 months (2 people) | **Conditionally feasible**, recommended |
| Phone + finger + full desktop features + Play Store | 6+ months, and UI needs rewriting | **Not recommended** |

### 11.3 First 10 tasks (in order)

1. Add `[lib]` + `crate-type = ["cdylib", "rlib"]` to `paint-app`, and split the entry into `run_desktop`/`android_main`.
2. Make `rfd` and `arboard` non-Android dependencies; on Android `files::native()` returns false and `Clip` uses a stub.
3. Inject `PAINT_SETTINGS`/`HOME`/`TMPDIR` in `android_main` and verify settings, recovery, history, and plugin directories.
4. Build a minimal APK with `cargo-apk`/`xbuild`, launch it on an emulator, and confirm whether wgpu's Vulkan/GLES adapters are available; try Glow if not.
5. Draw one stroke with touch and confirm `touch_force` pressure reaches the brush; show the source in the status bar (change "Windows Ink" to "Android").
6. Add a minimal file-browsing path for "load/save to app directory"; skip SAF for now, just verify format read/write.
7. Add `fontdb` scanning of `/system/fonts` to fix Chinese UI and text layer fonts.
8. Add save-on-pause (`onPause` JNI or triggered by focus loss), verify recovery after the process is killed in the background.
9. Build the tablet layout v1 (hide sidebars/bottom toolbar/large touch targets) and try drawing on an 11-inch tablet.
10. Then do SAF/Intent/JNI input extensions; regress on real devices at each step, not all at once at the end.

---

## 12. Acceptance and Test Checklist

### 12.1 Build/launch

- [ ] `aarch64-linux-android` release build succeeds; APK installs and launches.
- [ ] Both `arm64-v8a` real device and `x86_64` emulator launch.
- [ ] Vulkan devices use wgpu; non-Vulkan devices can fall back to GLES/Glow or show a clear message.
- [ ] 16 KB page alignment check passes (Android 15 devices).
- [ ] Rotating the screen does not crash or lose the document; split screen/window mode does not crash.

### 12.2 Drawing/pen

- [ ] S Pen/active pen draws lines, pressure curve visible (status bar/log).
- [ ] Finger drawing and palm rejection (if implemented).
- [ ] Eraser end/pen side buttons (if implemented).
- [ ] Two-finger zoom/pan does not conflict with drawing.
- [ ] Long-press menu does not produce unintended strokes.
- [ ] Undo/redo 100 steps, memory acceptable.
- [ ] 4K canvas with 10 layers, one stroke, frame rate acceptable.

### 12.3 Files/data

- [ ] Open `.sai2`, PSD, PNG in the app directory.
- [ ] Save `.sai2`/PNG to the app directory and reopening is consistent.
- [ ] SAF open/save (if implemented).
- [ ] Share/export (if implemented).
- [ ] Return after 5 minutes in the background and the document is still there; recovery snapshot works after a force kill.
- [ ] Paths/recovery are not lost after rotation/split screen.
- [ ] Chinese file names and Chinese layer names work.

### 12.4 UI/fonts/input

- [ ] Chinese UI has no tofu; Japanese/Korean optional.
- [ ] Text layers can display text in existing files (font matching).
- [ ] Soft keyboard can enter layer names (at least English; CJK depends on the approach).
- [ ] Touch targets ≥ 44 dp; menus do not overflow.
- [ ] Back button prompts to save.
- [ ] System status bar/navigation bar does not obscure content (insets).

### 12.5 Performance/stability

- [ ] `adb shell dumpsys meminfo` peak is acceptable; no OOM.
- [ ] `dumpsys gfxinfo` shows no sustained jank.
- [ ] Low-memory devices/emulators do not crash.
- [ ] Crash logs are written to the app directory; `--self-test` can run on device (recommend adding a menu entry).

---

## 13. Risk Register

| Risk | Probability | Impact | Mitigation |
|---|---|---|---|
| eframe 0.29's unofficial Android path hits internal issues | Medium | High | 1–2 week spike first; upgrade to 0.30 if needed (reserve 1–3 weeks for migration) |
| winit does not expose pen tilt/eraser/side buttons, requiring a fork | High | High | Do a JNI MotionEvent bypass first; patch/upstream long term |
| SAF/JNI is a lot of work and prone to compatibility issues | High | High | App-directory MVP first; SAF in phases |
| Android background process killing/rotation recreation loses data | High | High | Save on pause + recovery snapshot + configChanges |
| No NEON/mobile GPU compatibility causes stutter | Medium | Medium | Measure on target devices; limit canvas/history; GPU fallback |
| `mlua`/`luau0-src` NDK build fails | Medium | Medium | Build `paint-plugin` separately first; disable plugins on Android if necessary |
| CJK fonts missing/large | Medium | Medium | fontdb scans system fonts; bundle a subset if necessary |
| Soft keyboard/IME unavailable | High | Medium | JNI EditText; mark text layers experimental |
| Play Store policy (All Files/self-update) | High | High | Use SAF, disable self-update; sideloading/F-Droid is separate |
| Device fragmentation/insufficient testing | High | High | 3 target tablets + emulators; CI |
| `main.rs` 820 KB single file, change regression risk | Medium | Medium | Platform layer first, do not reorder the UI; split modules gradually |

---

## 14. Conclusions and Recommendations

### 14.1 Conclusions

- **The core engine is a high-quality portable asset**: `paint-core`/`paint-formats`/`paint-3d`/`paint-plugin` have almost no desktop platform dependencies; on Android the main things to solve are C dependency builds and fonts/temp directories.
- **The application shell is currently not an Android app**: `rfd`/`arboard` directly cause compilation failure; there is no `cdylib`/`android_main`/manifest; paths, fonts, file access, input, and lifecycle are all written with desktop assumptions.
- **"Changing the build target" is not viable**; but "keep the core + newly write/adapt the platform layer and mobile UI" is viable, and does not require rewriting the drawing engine.
- **The biggest uncertainty is not Rust compilation, but input and interaction**: pressure is available, but tilt/eraser/palm rejection/side buttons/text input all require an Android-native layer; this determines whether it can be a "tablet drawing tool" rather than a "finger drawing demo".

### 14.2 Recommendations

1. **Do a 1–2 week spike first**: directory restructure + gating rfd/arboard + `android_main` + `cargo-apk` + drawing one stroke with touch. This spike will expose 80% of the unknowns.
2. **Lock the target to tablet + pen, Android 10+, arm64, Vulkan preferred, GLES retained**; do not pursue phone full functionality in the first version.
3. **Files first use app-private directory + SAF import/export**; do not request All Files Access in v1 (unless only sideloading).
4. **Input: build the app-layer gesture state machine first, then JNI extensions**; do not fork winit at the start, validate requirements with a JNI bypass first.
5. **Build a new mobile layout for the UI** (bottom toolbar/drawer/large touch targets); do not force it with 2× `ui_scale`.
6. **Data safety first**: save on pause, recovery snapshot, back-key prompt; Android process killing is the norm.
7. **If the goal is a long-term product**: consider "shared core + new mobile shell" (a new crate reusing `paint-core`/`paint-formats`/`paint-brush`/`paint-3d`/`paint-plugin`), rather than hard-adapting the 26.9k-line desktop shell into a mobile UI. This way input, lifecycle, and layout can be designed for Android from the start, at the cost of redoing some desktop features (dock, timeline, 3D panel).

### 14.3 Final judgment

| Question | Answer |
|---|---|
| Can GrazySAI be ported to Android? | **Yes, the core engine is reusable; but it is not a direct compilation.** |
| Can it compile now? | **No**: rfd/arboard + no `android_main`/cdylib. |
| How long until it can run at the fastest? | **1–3 weeks** (technical spike: can draw one stroke and read/write the app directory). |
| How long until tablet + pen is usable? | **3–5 months** (1 person) or **2–3 months** (2 people). |
| Phone + full features + Play Store? | **Not recommended**, requires rewriting UI and input, timeline 6+ months. |
| The three things most worth doing first | ① Platform entry/dependency gating; ② paths/fonts/files; ③ stylus and gestures. |

---

## Appendix A: Evidence Index

| Fact | Evidence |
|---|---|
| `rfd`/`arboard` are direct dependencies of `paint-app` | [`crates/paint-app/Cargo.toml:17-18`](../../crates/paint-app/Cargo.toml#L17-L18) |
| rfd call site | [`files.rs:138`](../../crates/paint-app/src/files.rs#L138) |
| arboard call site | [`clip.rs:16`](../../crates/paint-app/src/clip.rs#L16) |
| Only bin, no lib/cdylib | [`crates/paint-app/Cargo.toml`](../../crates/paint-app/Cargo.toml) (`[[bin]]` section) |
| Desktop entry | [`main.rs:14679`](../../crates/paint-app/src/main.rs#L14679) |
| Default renderer wgpu | [`main.rs:14722`](../../crates/paint-app/src/main.rs#L14722) |
| Spawns itself after wgpu failure | [`main.rs:14742-14762`](../../crates/paint-app/src/main.rs#L14742-L14762) |
| Default window 1360×900 | [`main.rs:14774`](../../crates/paint-app/src/main.rs#L14774) |
| Settings directory logic | [`settings.rs:39-62`](../../crates/paint-app/src/settings.rs#L39-L62) |
| Undo history uses temp_dir | [`history_disk.rs:48`](../../crates/paint-core/src/history_disk.rs#L48) |
| File browser home/roots | [`file_viewer.rs:833-843`](../../crates/paint-app/src/file_viewer.rs#L833-L843) |
| Font search | [`i18n.rs:173-211`](../../crates/paint-app/src/i18n.rs#L173-L211) |
| Text layer font fc-list/fc-match | [`sai2_text.rs:289-345`](../../crates/paint-formats/src/sai2_text.rs#L289-L345) |
| UI dimensions 12 pt/18 dp | [`sai_ui.rs:80-92`](../../crates/paint-app/src/sai_ui.rs#L80-L92) |
| Fixed sidebars 186/236 | [`main.rs:14564-14567`](../../crates/paint-app/src/main.rs#L14564-L14567) |
| Touch force handling | [`main.rs:11295-11353`](../../crates/paint-app/src/main.rs#L11295-L11353) |
| Pressure source selection | [`main.rs:6078-6081`](../../crates/paint-app/src/main.rs#L6078-L6081) |
| Drag-and-drop files | [`main.rs:13983`](../../crates/paint-app/src/main.rs#L13983) |
| Update uses curl/tar/xdg-open | [`update.rs:104-118`](../../crates/paint-app/src/update.rs#L104-L118), [`update.rs:136-140`](../../crates/paint-app/src/update.rs#L136-L140) |
| History default 1 GiB | [`main.rs:714`](../../crates/paint-app/src/main.rs#L714) |
| x86_64 AVX2, other architectures scalar | [`simd.rs:76-87`](../../crates/paint-core/src/simd.rs#L76-L87) |
| `cfg(xdg)` only for Linux/FreeBSD | [`build.rs:12-13`](../../crates/paint-app/build.rs#L12-L13) |
| Multi-window Embedded fallback | [`main.rs:4603`](../../crates/paint-app/src/main.rs#L4603), [`main.rs:9122`](../../crates/paint-app/src/main.rs#L9122) |

## Appendix B: Dependency Quick Reference

| Dependency | Android conclusion | Handling |
|---|---|---|
| `eframe` 0.29 | Conditional | 0.29 uses `event_loop_builder`; 0.30+ uses `android_app` |
| `rfd` | Unavailable | Change to target dependency + Android fallback |
| `arboard` | Unavailable | Change to target dependency + stub/JNI |
| `x11rb` | Already excluded | Keep |
| `windows-sys` | Already excluded | Keep |
| `raw-window-handle` | Already excluded | Keep |
| `rusqlite` | Usable | NDK compile |
| `mlua`/`luau0-src` | Usable but risky | Build separately to verify |
| `ufbx` | Usable | NDK compile |
| `resvg` | Usable | Pure Rust |
| `wgpu` 22 | Usable (Vulkan/GLES) | Vulkan preferred; GLES fallback |
| `winit` 0.30 | Usable but input-limited | See section 7 |

## Appendix C: Reference Links

- eframe 0.30 changelog / Android support: <https://github.com/emilk/egui/blob/0.30.0/crates/eframe/CHANGELOG.md>
- eframe Android PR #5318 (explains that `event_loop_builder` was available before 0.30): <https://github.com/emilk/egui/pull/5318>
- eframe 0.29.1 features (including `android-game-activity`/`android-native-activity`): <https://docs.rs/crate/eframe/0.29.1/features>
- rfd 0.17.2 supported platforms: <https://docs.rs/rfd/0.17.2/rfd/>
- rfd `file_dialog.rs` (trait calls): <https://docs.rs/rfd/0.17.2/src/rfd/file_dialog.rs.html>
- arboard 3.6.1 platform modules (no Android): <https://docs.rs/arboard/3.6.1/src/arboard/platform/mod.rs.html>
- winit 0.30.13 Android backend source (MotionEvent→Touch, IME): <https://github.com/rust-windowing/winit/blob/v0.30.13/src/platform_impl/android/mod.rs>
- winit Android soft keyboard issue #4126: <https://github.com/rust-windowing/winit/issues/4126>
- egui-winit 0.29.1 clipboard (arboard excluded on Android): <https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/clipboard.rs>
- egui-winit 0.29.1 touch handling: <https://github.com/emilk/egui/blob/0.29.1/crates/egui-winit/src/lib.rs>
- wgpu 22.1.0 features and target backends (Vulkan/GLES compiled by default on Android): <https://docs.rs/crate/wgpu/22.1.0/features>
- Android Scoped Storage / SAF: <https://developer.android.com/training/data-storage>
- Android 16 KB page size: <https://developer.android.com/guide/practices/page-sizes>
- Android touch/pen `MotionEvent`: <https://developer.android.com/reference/android/view/MotionEvent>
- Android GameActivity/GameTextInput: <https://developer.android.com/games/agdk/game-activity>

---

*End of report. It is recommended to first execute the first 5 tasks in section 11.3 and use real build results to correct the compile-level conclusions of this report.*
