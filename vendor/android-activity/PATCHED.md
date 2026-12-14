# android-activity 0.6.1

Локальная копия с правкой GameActivity input:

- `android_app_set_motion_event_filter(app, NULL)` — не отбрасывать мышь,
  стилус и внешние указатели (штатный фильтр принимает только touchscreen).
- `GameActivityPointerAxes_enableAxis` для pressure, size, touch/tool major/minor,
  orientation, scroll, distance и tilt — иначе GameActivity отдаёт только X/Y.

Патч подключается только при Android-сборке через
`scripts/build-android-gameactivity.ps1`.
