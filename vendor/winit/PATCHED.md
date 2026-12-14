# winit 0.30.13

Локальная копия с Android-дополнениями.

Бэкенд запоминает `MotionEvent.source()`, `Pointer.tool_type()` и последние
данные пера: наклон, ориентацию, кнопки и признак ластика.

Зачем: обычный `WindowEvent::Touch` не содержит этой информации, поэтому
нельзя отличить палец от тачпада/мыши, если Android присылает их с одним
и тем же `device_id` (общий touchpanel).

Публичный доступ:

```rust
winit::platform::android::last_input_source()
winit::platform::android::last_input_tool()
winit::platform::android::last_stylus_tilt()
winit::platform::android::last_stylus_orientation()
winit::platform::android::last_stylus_buttons()
winit::platform::android::last_stylus_eraser()
```

Значения — сырые Android-константы `SOURCE_*` и
`AMOTION_EVENT_TOOL_TYPE_*`.

Мышь с `SOURCE_MOUSE`/`SOURCE_MOUSE_RELATIVE` или `ToolType::Mouse` теперь
идёт через `WindowEvent::CursorMoved`/`MouseInput`/`MouseWheel`, а не через
`Touch`.

`MainEvent::Pause` вызывает зарегистрированный `set_pause_callback`, а также
эмитит `WindowEvent::Focused(false)`, чтобы приложение успело сохранить копию
до остановки цикла событий.

Для Android GameActivity text input (`InputEvent::TextEvent`) преобразуется
в `WindowEvent::Ime` (`Enabled`/`Preedit`/`Commit`/`Disabled`) с отслеживанием
уже отправленного префикса, чтобы не дублировать коммиты. Включение и
выключение идут через обычный `Window::set_ime_allowed`, а приложение для
canvas-текста шлёт `egui::ViewportCommand::IMEAllowed`.

## Сборка Android

Патч подключается только для Android, через `scripts/build-android.ps1`:

```powershell
.\scripts\build-android.ps1
```

Скрипт временно добавляет в `[patch.crates-io]` пути `vendor/winit` и
`vendor/android-activity`, собирает `cargo ndk` и Gradle GameActivity APK,
затем возвращает `Cargo.toml`/`Cargo.lock` в исходное состояние.

Обычные `cargo build`/`cargo check` для desktop используют crates.io winit.
