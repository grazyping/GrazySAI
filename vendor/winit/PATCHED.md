# winit 0.30.13

Локальная копия с одним дополнением: Android-бэкенд запоминает
`MotionEvent.source()` и `Pointer.tool_type()` последнего события.

Зачем: обычный `WindowEvent::Touch` не содержит этой информации, поэтому
нельзя отличить палец от тачпада/мыши, если Android присылает их с одним
и тем же `device_id` (общий touchpanel).

Публичный доступ:

```rust
winit::platform::android::last_input_source()
winit::platform::android::last_input_tool()
```

Значения — сырые Android-константы `SOURCE_*` и
`AMOTION_EVENT_TOOL_TYPE_*`.

Дополнительно Android `MainEvent::Pause` вызывает зарегистрированный
`set_pause_callback`, а также эмитит `WindowEvent::Focused(false)`, чтобы
приложение успело сохранить копию до остановки цикла событий.

## Сборка Android

Патч подключается только для Android, через `scripts/build-android.ps1`:

```powershell
.\scripts\build-android.ps1
```

Скрипт передаёт Cargo:

```text
--config patch.crates-io.winit.path="vendor/winit"
```

`Cargo.lock` на время Android-сборки меняется на path-патч, затем скрипт
возвращает исходный lockfile, чтобы desktop-сборка не видела лишний diff.

Обычные `cargo build`/`cargo check` для desktop используют crates.io winit.
