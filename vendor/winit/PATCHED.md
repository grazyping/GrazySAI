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

Дополнительно состояние каждого указателя сохраняется отдельно (ключ
`device_id + pointer_id`), а не только последнего события:

```rust
winit::platform::android::pointer_infos()
winit::platform::android::pointer_info(pointer_id)
winit::platform::android::pointer_info_for_device(device_id, pointer_id)
winit::platform::android::last_pointer_info()
```

`PointerInfo` содержит `source`, `tool`, экранные `x`/`y`, давление,
наклон, ориентацию, кнопки и признак ластика. Это позволяет приложению
различать одновременные перо и палец и брать источник/позицию нужного
pointer id, а не последнего MotionEvent.

Стилус/ластик в режиме наведения (`HoverEnter`/`HoverMove`) теперь
передаётся как `WindowEvent::CursorMoved` для предпросмотра кисти, а
`HoverExit` — как `CursorLeft`. События наведения не создают `Touch` и не
попадают в подсчёт пальцевых касаний.

Пока есть активное касание (зарегистрированное по `TouchPhase::Started` и
снятое по `Ended`/`Cancelled`), события наведения стилуса игнорируются: они
не перезаписывают состояние пальца и не двигают единственный указатель egui.
Некоторые OEM-драйверы сообщают наведение как обычный `Move` без контакта;
такой `Move` для неактивного stylus/eraser pointer тоже уходит в hover-канал.

Мышь с `SOURCE_MOUSE`/`SOURCE_MOUSE_RELATIVE` или `ToolType::Mouse` теперь
идёт через `WindowEvent::CursorMoved`/`MouseInput`/`MouseWheel`, а не через
`Touch`.

MotionEvent с непойнтерным источником (`SOURCE_JOYSTICK` и т.п.) не
превращается в Touch. У Wacom кольца/кнопки приходят как `SOURCE_JOYSTICK`
с синтетическим pointer `(0,0)`; раньше это дёргало кисть в верх экрана.

`FLAG_CANCELED` на `ACTION_POINTER_UP` (Android 13+ palm rejection для одного
pointer в multi-touch) передаётся как `TouchPhase::Cancelled` только для
этого pointer, а не как `Ended`. Приложение откатывает именно его штрих и
не трогает активный штрих пера/другого пальца.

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
