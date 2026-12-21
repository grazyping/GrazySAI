//! Android: пути приложения до первого обращения к настройкам.
//!
//! `settings::dir()` ищет `PAINT_SETTINGS`, `HOME`, `XDG_CONFIG_HOME`. На Android этих
//! переменных нет (или `HOME=/`), а `/tmp` недоступен. Поэтому до создания окна задаём
//! приватные каталоги приложения: настройки, восстановление, историю и плагины.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use jni::objects::{JClass, JObject, JString, JValue};
use jni::{jni_sig, jni_str, JavaVM};
use jni::sys::jint;
use jni::EnvUnowned;
use winit::platform::android::activity::AndroidApp;
use winit::platform::android::activity::WindowManagerFlags;
use crate::TouchSource;

thread_local! {
    static APP: RefCell<Option<AndroidApp>> = const { RefCell::new(None) };
    static CORNERS: Cell<Option<[u32; 4]>> = const { Cell::new(None) };
    static CORNER_TRIES: Cell<u8> = const { Cell::new(0) };
    static INSETS: Cell<Option<[u32; 4]>> = const { Cell::new(None) };
    static INSET_CHECK: Cell<Option<std::time::Instant>> = const { Cell::new(None) };
    static INSET_TRIES: Cell<u8> = const { Cell::new(0) };
    static TOUCH_DEVICES: RefCell<Option<HashMap<u64, TouchSource>>> = const { RefCell::new(None) };
}

/// Куда Android кладёт приватные файлы приложения (`/data/user/0/<pkg>/files`).
fn files_dir(app: &AndroidApp) -> PathBuf {
    app.internal_data_path().unwrap_or_else(|| {
        // Такого не должно быть на нормальном устройстве; лучше временная папка, чем паника.
        std::env::temp_dir().join("GrazySAI")
    })
}

/// Задать пути и создать каталоги, которыми пользуются настройки, восстановление,
/// история отмены и плагины.
pub fn init(app: &AndroidApp) {
    APP.with(|a| *a.borrow_mut() = Some(app.clone()));
    let files = files_dir(app);
    let dir = files.join("GrazySAI");
    let cache = dir.join("cache");
    configure(&files, &cache);
    app.set_window_flags(WindowManagerFlags::FULLSCREEN, WindowManagerFlags::empty());
    let settings = crate::settings::dir();
    let temp = std::env::temp_dir();
    let mut report = format!(
        "GrazySAI Android init\nfiles={}\nsettings={}\nsettings_dir={}\ntemp={}\n",
        files.display(),
        dir.join("settings.txt").display(),
        settings.as_ref().map_or_else(|| "none".to_string(), |d| d.display().to_string()),
        temp.display()
    );
    for name in ["recovery", "recordings", "thumbnails", "plugins"] {
        report.push_str(&format!("{name}={}\n", dir.join(name).is_dir()));
    }
    report.push_str(&format!("history={}\n", cache.join(paint_core::history_disk::HISTORY_DIR).is_dir()));
    note(report.trim_end());
}

/// Радиусы системных скруглений экрана в физических пикселях:
/// `[верх-лево, верх-право, низ-право, низ-лево]`. `0` — система не сообщила.
pub fn corner_radii() -> [u32; 4] {
    if let Some(r) = CORNERS.with(|c| c.get()) {
        return r;
    }
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return [0; 4] };
    match read_corners(&app) {
        Ok(Some(r)) => {
            CORNERS.with(|c| c.set(Some(r)));
            note(&format!("corners_px={r:?}"));
            r
        }
        Ok(None) => {
            // WindowInsets ещё не готовы: окно появляется после android_main.
            // Пробуем ограниченное число кадров, потом считаем, что скруглений нет.
            let n = CORNER_TRIES.with(|c| {
                let n = c.get().saturating_add(1);
                c.set(n);
                n
            });
            if n >= 120 {
                CORNERS.with(|c| c.set(Some([0; 4])));
            }
            [0; 4]
        }
        Err(e) => {
            note(&format!("corners: {e}"));
            CORNERS.with(|c| c.set(Some([0; 4])));
            [0; 4]
        }
    }
}

/// Инсеты системных баров (строк состояния/навигации) и выреза отображения в физических
/// пикселях: `[лево, верх, право, низ]`. `0` — система не сообщила (или бар скрыт). Нужны
/// для edge-to-edge (windowFullscreen + shortEdges): панели не должны уходить под системные
/// бары. Кэшируется как `corner_radii`; при смене ориентации кэш сбрасывает `update_safe_corners`.
pub fn system_insets() -> [u32; 4] {
    // При развороте на 180° размеры окна не меняются, а навигация
    // переходит на другой край. Проверяем только при отрисовке, без таймера.
    let cached = INSETS.with(|c| c.get());
    if let Some(r) = cached {
        if INSET_CHECK.with(|c| c.get().is_some_and(|t| t.elapsed().as_millis() < 400)) {
            return r;
        }
    }
    INSET_CHECK.with(|c| c.set(Some(std::time::Instant::now())));
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return [0; 4] };
    match read_system_insets(&app) {
        Ok(Some(r)) => {
            INSETS.with(|c| c.set(Some(r)));
            if cached != Some(r) { note(&format!("insets_px={r:?}")); }
            r
        }
        Ok(None) if cached.is_some() => cached.unwrap_or_default(),
        Ok(None) => {
            // WindowInsets ещё не готовы: окно появляется после android_main. Пробуем
            // ограниченное число кадров, потом считаем, что баров нет.
            let n = INSET_TRIES.with(|c| {
                let n = c.get().saturating_add(1);
                c.set(n);
                n
            });
            if n >= 120 {
                INSETS.with(|c| c.set(Some([0; 4])));
            }
            [0; 4]
        }
        Err(e) => {
            if cached.is_none() { note(&format!("insets: {e}")); }
            let last = cached.unwrap_or_default();
            INSETS.with(|c| c.set(Some(last)));
            last
        }
    }
}

/// Сбросить кэш инсетов — при смене ориентации системные бары перераспределяются (низ ↔ бок),
/// поэтому кэшированные значения устаревают.
pub fn reset_insets_cache() {
    INSETS.with(|c| c.set(None));
    INSET_TRIES.with(|c| c.set(0));
}

/// Синтетический `TouchDeviceId` для Touch-событий пера/ластика.
///
/// egui хранит `TouchState` отдельно для каждого `TouchDeviceId` и считает
/// многоточие только по состояниям с двумя и более касаниями. Перо получает
/// отдельный идентификатор, поэтому его касание не попадает в жесты пальцев.
pub const PEN_TOUCH_DEVICE_ID: u64 = 0x5A17_0E4C_0000_0001;

/// Тип устройства по хешу `TouchDeviceId` и id конкретного pointer из egui-winit.
pub fn touch_source(hashed: u64, pointer_id: u64) -> TouchSource {
    if hashed == PEN_TOUCH_DEVICE_ID {
        return TouchSource::Pen;
    }
    let from_event = winit::platform::android::pointer_infos()
        .into_iter()
        .find(|p| p.pointer_id as u64 == pointer_id && eframe::egui::epaint::util::hash(p.device_id) == hashed)
        .map(|p| input_kind_from_event(p.source, p.tool))
        .unwrap_or_else(|| input_kind_from_event(
            winit::platform::android::last_input_source(),
            winit::platform::android::last_input_tool(),
        ));
    let from_device = TOUCH_DEVICES.with(|slot| {
        let mut slot = slot.borrow_mut();
        if slot.is_none() {
            let map = read_touch_devices();
            *slot = Some(map);
        }
        slot.as_ref().and_then(|m| m.get(&hashed).copied()).unwrap_or(TouchSource::Unknown)
    });
    match from_event {
        // Android часто отдаёт тачпад как SOURCE_MOUSE, но device id остаётся тачпада.
        TouchSource::Mouse if from_device == TouchSource::Touchpad => TouchSource::Touchpad,
        // На всякий случай: тачпад, пришедший как обычный Touch.
        TouchSource::Touch if from_device == TouchSource::Touchpad => TouchSource::Touchpad,
        TouchSource::Unknown => from_device,
        other => other,
    }
}

/// Является ли Touch-событие касанием пера/ластика (а не пальца).
pub fn is_pen_touch(hashed: u64, pointer_id: u64, force: Option<f32>) -> bool {
    match touch_source(hashed, pointer_id) {
        TouchSource::Pen => true,
        // У гибридного тачпанеля силу меньше порога считаем пером — как в
        // основном цикле обработки Touch.
        TouchSource::Hybrid => force.unwrap_or(1.0) < 0.95,
        _ => false,
    }
}

/// Источник последнего MotionEvent без Touch-события (мышь/тачпад/перо).
pub fn current_source() -> TouchSource {
    let (source, tool) = winit::platform::android::last_pointer_info()
        .map(|p| (p.source, p.tool))
        .unwrap_or_else(|| {
            (
                winit::platform::android::last_input_source(),
                winit::platform::android::last_input_tool(),
            )
        });
    input_kind_from_event(source, tool)
}

/// Last screen-space position of a hovering stylus/eraser (Android pixels).
pub fn stylus_hover_position() -> Option<(f64, f64)> {
    winit::platform::android::stylus_hover_position()
}

/// Локаль из контекста Activity: `Resources.getConfiguration().getLocales().get(0)`.
pub fn system_locale() -> Option<String> {
    let app = APP.with(|a| a.borrow().clone())?;
    // SAFETY: as in `read_corners`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<String>> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let resources = env.call_method(&activity, jni_str!("getResources"), jni_sig!("()Landroid/content/res/Resources;"), &[])?.l()?;
        let config = env.call_method(&resources, jni_str!("getConfiguration"), jni_sig!("()Landroid/content/res/Configuration;"), &[])?.l()?;
        let locales = env.call_method(&config, jni_str!("getLocales"), jni_sig!("()Landroid/os/LocaleList;"), &[])?.l()?;
        if locales.as_raw().is_null() {
            return Ok(None);
        }
        let locale = env.call_method(&locales, jni_str!("get"), jni_sig!("(I)Ljava/util/Locale;"), &[JValue::Int(0)])?.l()?;
        if locale.as_raw().is_null() {
            return Ok(None);
        }
        let tag = env.call_method(&locale, jni_str!("toLanguageTag"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        if tag.as_raw().is_null() {
            return Ok(None);
        }
        // SAFETY: `toLanguageTag` returned a live `java.lang.String` reference.
        let tag = unsafe { JString::from_raw(env, tag.into_raw()) };
        let text = tag.try_to_string(env)?;
        Ok((!text.is_empty()).then_some(text))
    })
    .ok()
    .flatten()
}

pub fn stylus_tilt() -> f32 {
    winit::platform::android::last_stylus_tilt()
}

pub fn stylus_orientation() -> f32 {
    winit::platform::android::last_stylus_orientation()
}

#[allow(dead_code, reason = "exposed for brush/tool shortcuts")]
pub fn stylus_buttons() -> i32 {
    winit::platform::android::last_stylus_buttons()
}

pub fn stylus_eraser() -> bool {
    winit::platform::android::last_stylus_eraser()
}

fn saf_call(request: jint, open: bool, mime: &str, name: &str) -> bool {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return false };
    // SAFETY: as in `read_corners`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    match vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let class = saf_class(env, &activity)?;
        let mime: JObject = env.new_string(mime)?.into();
        let name: JObject = env.new_string(name)?.into();
        let method = if open { jni_str!("open") } else { jni_str!("save") };
        env.call_static_method(
            &class,
            method,
            jni_sig!("(Landroid/app/Activity;ILjava/lang/String;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Int(request), JValue::Object(&mime), JValue::Object(&name)],
        )?;
        Ok(true)
    }) {
        Ok(ok) => ok,
        Err(e) => {
            note(&format!("SAF start: {e}"));
            false
        }
    }
}

fn saf_class<'local>(env: &mut jni::Env<'local>, activity: &JObject<'_>) -> jni::errors::Result<JClass<'local>> {
    let loader = env.call_method(activity, jni_str!("getClassLoader"), jni_sig!("()Ljava/lang/ClassLoader;"), &[])?.l()?;
    let name: JObject = env.new_string("io.github.grazyping.grazysai.SafActivity")?.into();
    let class = env.call_method(
        &loader,
        jni_str!("loadClass"),
        jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
        &[JValue::Object(&name)],
    )?.l()?;
    // SAFETY: `loadClass` returned a live `java.lang.Class` reference.
    Ok(unsafe { JClass::from_raw(env, class.into_raw()) })
}

pub fn saf_open(request: i32, mime: &str, name: &str) -> bool {
    saf_call(request, true, mime, name)
}

pub fn saf_save(request: i32, mime: &str, name: &str) -> bool {
    saf_call(request, false, mime, name)
}

fn saf_copy(uri: &str, path: &str, to_path: bool) -> Result<(), String> {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return Err("no Android activity".into()) };
    // SAFETY: as in `read_corners`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Result<(), String>> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let class = saf_class(env, &activity)?;
        let uri: JObject = env.new_string(uri)?.into();
        let path: JObject = env.new_string(path)?.into();
        let method = if to_path { jni_str!("copyToPath") } else { jni_str!("copyFromPath") };
        let out = env.call_static_method(
            &class,
            method,
            jni_sig!("(Landroid/content/Context;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
            &[JValue::Object(&activity), JValue::Object(&uri), JValue::Object(&path)],
        )?.l()?;
        if out.as_raw().is_null() {
            return Ok(Ok(()));
        }
        // SAFETY: вызов выше вернул живую `java.lang.String` (null проверен выше);
        // `into_raw` + `from_raw` заново оборачивают её как `JString`.
        let out = unsafe { JString::from_raw(env, out.into_raw()) };
        let text = out.try_to_string(env)?;
        Ok(if text.is_empty() { Ok(()) } else { Err(text) })
    })
    .map_err(|e| e.to_string())
    .and_then(|r| r)
}

pub fn saf_copy_to_path(uri: &str, path: &std::path::Path) -> Result<(), String> {
    saf_copy(uri, &path.to_string_lossy(), true)
}

pub fn saf_copy_from_path(uri: &str, path: &std::path::Path) -> Result<(), String> {
    saf_copy(uri, &path.to_string_lossy(), false)
}

/// Повторно показать системную клавиатуру для активной GameActivity IME.
pub fn show_soft_input() {
    APP.with(|a| {
        if let Some(app) = a.borrow().as_ref() {
            app.show_soft_input(true);
        }
    });
}

/// Открыть URL системным браузером через `ACTION_VIEW`.
pub fn open_url(url: &str) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    // SAFETY: as in `read_corners`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let class = saf_class(env, &activity)?;
        let url: JObject = env.new_string(url)?.into();
        env.call_static_method(
            &class,
            jni_str!("openUrl"),
            jni_sig!("(Landroid/app/Activity;Ljava/lang/String;)V"),
            &[JValue::Object(&activity), JValue::Object(&url)],
        )?;
        Ok(())
    });
}

/// Заблокировать (заморозить текущую) или снять блокировку ориентации экрана (Dev3).
/// Вызывается из кнопки дока на телефоне; на десктопе не используется.
pub fn lock_orientation(locked: bool) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    // SAFETY: as in `open_url`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let class = saf_class(env, &activity)?;
        env.call_static_method(
            &class,
            jni_str!("lockOrientation"),
            jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(locked)],
        )?;
        Ok(())
    });
}

/// Show or hide the Android system pointer (external tablet/mouse).
///
/// The Java surface view resolves it to a null pointer icon while the app has
/// its own brush cursor over the canvas; other areas keep the default arrow.
pub fn set_cursor_visible(visible: bool) {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return };
    // SAFETY: as in `lock_orientation`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let _ = vm.attach_current_thread(|env| -> jni::errors::Result<()> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let class = saf_class(env, &activity)?;
        env.call_static_method(
            &class,
            jni_str!("setPointerVisible"),
            jni_sig!("(Landroid/app/Activity;Z)V"),
            &[JValue::Object(&activity), JValue::Bool(visible)],
        )?;
        Ok(())
    });
}

/// JNI-колбэк `SafActivity.nativeSafResult`.
#[no_mangle]
pub extern "system" fn Java_io_github_grazyping_grazysai_SafActivity_nativeSafResult(
    mut env: EnvUnowned,
    _class: JClass,
    request: jint,
    uri: JString,
    name: JString,
    location: JString,
    flags: jint,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let uri = uri.try_to_string(env).unwrap_or_default();
        let name = name.try_to_string(env).unwrap_or_default();
        let location = location.try_to_string(env).unwrap_or_default();
        if uri.is_empty() {
            crate::files::saf_cancel(request);
        } else {
            crate::files::saf_result(request, uri, name, location, flags);
        }
        Ok(())
    })
    .resolve::<jni::errors::ThrowRuntimeExAndDefault>();
}

/// JNI-колбэк `SafActivity.nativeSafCancel`.
#[no_mangle]
pub extern "system" fn Java_io_github_grazyping_grazysai_SafActivity_nativeSafCancel(
    _env: EnvUnowned,
    _class: JClass,
    request: jint,
) {
    crate::files::saf_cancel(request);
}

fn input_kind_from_event(source: i32, tool: i32) -> TouchSource {
    const SOURCE_MOUSE: i32 = 0x0000_2002;
    const SOURCE_STYLUS: i32 = 0x0000_4002;
    const SOURCE_BLUETOOTH_STYLUS: i32 = 0x0000_5001;
    const SOURCE_TOUCHSCREEN: i32 = 0x0000_1002;
    const SOURCE_TOUCHPAD: i32 = 0x0010_0008;
    const TOOL_FINGER: i32 = 1;
    const TOOL_STYLUS: i32 = 2;
    const TOOL_MOUSE: i32 = 3;
    const TOOL_ERASER: i32 = 4;
    if source == SOURCE_STYLUS || source == SOURCE_BLUETOOTH_STYLUS
        || tool == TOOL_STYLUS || tool == TOOL_ERASER
    {
        TouchSource::Pen
    } else if source == SOURCE_TOUCHPAD {
        TouchSource::Touchpad
    } else if source == SOURCE_MOUSE {
        TouchSource::Mouse
    } else if source == SOURCE_TOUCHSCREEN {
        if tool == TOOL_MOUSE { TouchSource::Mouse } else { TouchSource::Touch }
    } else if tool == TOOL_MOUSE {
        TouchSource::Mouse
    } else if tool == TOOL_FINGER {
        TouchSource::Touch
    } else {
        TouchSource::Unknown
    }
}

fn input_kind(sources: i32) -> TouchSource {
    const SOURCE_MOUSE: i32 = 0x0000_2002;
    const SOURCE_STYLUS: i32 = 0x0000_4002;
    const SOURCE_BLUETOOTH_STYLUS: i32 = 0x0000_5001;
    const SOURCE_TOUCHSCREEN: i32 = 0x0000_1002;
    const SOURCE_TOUCHPAD: i32 = 0x0010_0008;
    let stylus = sources & (SOURCE_STYLUS | SOURCE_BLUETOOTH_STYLUS) != 0;
    let touch = sources & SOURCE_TOUCHSCREEN != 0;
    if stylus && touch {
        TouchSource::Hybrid
    } else if stylus {
        TouchSource::Pen
    } else if sources & SOURCE_TOUCHPAD != 0 {
        TouchSource::Touchpad
    } else if sources & SOURCE_MOUSE != 0 {
        TouchSource::Mouse
    } else if touch {
        TouchSource::Touch
    } else {
        TouchSource::Unknown
    }
}

fn read_touch_devices() -> HashMap<u64, TouchSource> {
    let Some(app) = APP.with(|a| a.borrow().clone()) else { return HashMap::new() };
    // SAFETY: as in `read_corners`; called on the activity UI thread.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<HashMap<u64, TouchSource>> {
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let context = env.find_class(jni_str!("android/content/Context"))?;
        let service = env.get_static_field(&context, jni_str!("INPUT_SERVICE"), jni_sig!("Ljava/lang/String;"))?.l()?;
        let manager = env.call_method(&activity, jni_str!("getSystemService"), jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"), &[JValue::Object(&service)])?.l()?;
        let mut map = HashMap::new();
        if manager.as_raw().is_null() {
            return Ok(map);
        }
        for id in 0..64i32 {
            let device = env.call_method(&manager, jni_str!("getInputDevice"), jni_sig!("(I)Landroid/view/InputDevice;"), &[JValue::Int(id)])?.l()?;
            if device.as_raw().is_null() {
                continue;
            }
            let sources = env.call_method(&device, jni_str!("getSources"), jni_sig!("()I"), &[])?.i()?;
            map.insert(eframe::egui::epaint::util::hash(id), input_kind(sources));
        }
        Ok(map)
    })
    .unwrap_or_else(|e: jni::errors::Error| {
        note(&format!("touch devices: {e}"));
        HashMap::new()
    })
}

fn read_corners(app: &AndroidApp) -> jni::errors::Result<Option<[u32; 4]>> {
    // SAFETY: `vm_as_ptr` returns the valid JavaVM for this `AndroidApp`; the thread is the
    // activity's UI thread and `activity_as_ptr` is a JNI global reference valid while `app` lives.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| {
        let sdk_class = env.find_class(jni_str!("android/os/Build$VERSION"))?;
        let sdk = env.get_static_field(&sdk_class, jni_str!("SDK_INT"), jni_sig!("I"))?.i()?;
        if sdk < 31 {
            return Ok(Some([0; 4]));
        }
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let window = env.call_method(&activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let insets = env.call_method(&decor, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if insets.as_raw().is_null() {
            return Ok(None);
        }
        let mut out = [0u32; 4];
        for (pos, slot) in out.iter_mut().enumerate() {
            let corner = env.call_method(&insets, jni_str!("getRoundedCorner"), jni_sig!("(I)Landroid/view/RoundedCorner;"), &[JValue::Int(pos as i32)])?.l()?;
            if corner.as_raw().is_null() {
                continue;
            }
            let radius = env.call_method(&corner, jni_str!("getRadius"), jni_sig!("()I"), &[])?.i()?;
            *slot = radius.max(0) as u32;
        }
        Ok(Some(out))
    })
}

fn read_system_insets(app: &AndroidApp) -> jni::errors::Result<Option<[u32; 4]>> {
    // SAFETY: as in `read_corners`: `vm_as_ptr` returns a valid JavaVM for this `AndroidApp`;
    // the thread is the activity's UI thread, `activity_as_ptr` a JNI global reference valid
    // while `app` lives.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| -> jni::errors::Result<Option<[u32; 4]>> {
        let sdk_class = env.find_class(jni_str!("android/os/Build$VERSION"))?;
        let sdk = env.get_static_field(&sdk_class, jni_str!("SDK_INT"), jni_sig!("I"))?.i()?;
        if sdk < 30 {
            return Ok(Some([0; 4]));
        }
        // SAFETY: `activity_as_ptr` is a JNI global reference to the Activity, valid while
        // `app` lives; called on the activity UI thread. `from_raw` only wraps the existing ref.
        let activity = unsafe { JObject::from_raw(env, app.activity_as_ptr() as jni::sys::jobject) };
        let window = env.call_method(&activity, jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let decor = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let insets = env.call_method(&decor, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if insets.as_raw().is_null() {
            return Ok(None);
        }
        // System bars: `insets.getInsets(WindowInsets.Type.systemBars())` -> Insets{left,top,right,bottom}.
        let type_class = env.find_class(jni_str!("android/view/WindowInsets$Type"))?;
        let mask = env.call_static_method(&type_class, jni_str!("systemBars"), jni_sig!("()I"), &[])?.i()?;
        let sys = env.call_method(&insets, jni_str!("getInsets"), jni_sig!("(I)Landroid/graphics/Insets;"), &[JValue::Int(mask)])?.l()?;
        let mut out = [0u32; 4];
        out[0] = env.get_field(&sys, jni_str!("left"), jni_sig!("I"))?.i()?.max(0) as u32;
        out[1] = env.get_field(&sys, jni_str!("top"), jni_sig!("I"))?.i()?.max(0) as u32;
        out[2] = env.get_field(&sys, jni_str!("right"), jni_sig!("I"))?.i()?.max(0) as u32;
        out[3] = env.get_field(&sys, jni_str!("bottom"), jni_sig!("I"))?.i()?.max(0) as u32;
        // Display cutout (notch): `shortEdges` lets the window reach into the cutout area, so
        // take the per-side maximum of the safe insets — otherwise the camera covers panel buttons.
        let cutout = env.call_method(&insets, jni_str!("getDisplayCutout"), jni_sig!("()Landroid/view/DisplayCutout;"), &[])?.l()?;
        if !cutout.as_raw().is_null() {
            out[0] = out[0].max(env.call_method(&cutout, jni_str!("getSafeInsetLeft"), jni_sig!("()I"), &[])?.i()?.max(0) as u32);
            out[1] = out[1].max(env.call_method(&cutout, jni_str!("getSafeInsetTop"), jni_sig!("()I"), &[])?.i()?.max(0) as u32);
            out[2] = out[2].max(env.call_method(&cutout, jni_str!("getSafeInsetRight"), jni_sig!("()I"), &[])?.i()?.max(0) as u32);
            out[3] = out[3].max(env.call_method(&cutout, jni_str!("getSafeInsetBottom"), jni_sig!("()I"), &[])?.i()?.max(0) as u32);
        }
        Ok(Some(out))
    })
}

/// Отдельно от `AndroidApp`, чтобы пути можно было проверить и без окна.
fn configure(files: &Path, cache: &Path) {
    let dir = files.join("GrazySAI");
    for d in [
        dir.clone(),
        dir.join("recovery"),
        dir.join("recordings"),
        dir.join("thumbnails"),
        dir.join("plugins"),
        cache.to_path_buf(),
        cache.join(paint_core::history_disk::HISTORY_DIR),
    ] {
        let _ = std::fs::create_dir_all(d);
    }
    std::env::set_var("PAINT_SETTINGS", dir.join("settings.txt"));
    std::env::set_var("HOME", files);
    std::env::set_var("TMPDIR", cache);
    // Обновление с GitHub на Android не поддерживается: нет curl/tar и нельзя
    // заменить работающий APK. Проверку выключаем до отдельного решения.
    std::env::set_var("PAINT_UPDATE_CHECK", "off");
    std::env::set_var("PAINT_NATIVE_DIALOGS", "off");
}

/// Строка в `startup.log` папки настроек: её можно прочитать через `adb shell run-as`.
pub fn note(line: &str) {
    let Some(dir) = crate::settings::dir() else { return };
    let path = dir.join("startup.log");
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .and_then(|mut f| writeln!(f, "{line}"));
}
