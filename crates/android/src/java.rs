//! What the browser asks of Android that only Java reaches, through the
//! activity's own methods (`BrowserActivity.java`): the system's language,
//! theme, density and insets; the clipboard; the system bars' icons; leaving for the background; the song the apps
//! play; the system's file pickers; the web's pages, a WebView a tab.
//!
//! Each call runs in a local frame of its own, so the references it makes
//! are freed when it returns: this thread never goes back to Java to have
//! them freed. A Java exception is cleared, the call then saying nothing.

use std::time::Duration;

use android_activity::AndroidApp;
use jni::objects::{JBooleanArray, JIntArray, JObject, JObjectArray, JString, JValue};
use jni::{JNIEnv, JavaVM};
use render::Color;

use crate::layout::Insets;

/// How many local references a call may make.
const FRAME: i32 = 16;

/// The activity, and the virtual machine it runs in.
pub struct Java {
    vm: JavaVM,
    activity: JObject<'static>,
}

impl Java {
    /// The activity `app` runs behind, reached from this thread from now
    /// on; `None` when the virtual machine will not have it.
    pub fn new(app: &AndroidApp) -> Option<Self> {
        let (vm, activity) = reach(app)?;
        vm.attach_current_thread_permanently().ok()?;
        Some(Self { vm, activity })
    }

    /// `act` done with the activity in a local frame; `None` when Java
    /// threw, its exception cleared.
    fn call<T>(
        &self,
        act: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<T>,
    ) -> Option<T> {
        let mut env = self.vm.get_env().ok()?;
        let done = env.with_local_frame(FRAME, |env| act(env, &self.activity));
        if done.is_err() && env.exception_check().unwrap_or(false) {
            let _ = env.exception_describe();
            let _ = env.exception_clear();
        }
        done.ok()
    }

    /// The system's language and region, as BCP 47: `uz-UZ`.
    pub fn locale(&self) -> Option<String> {
        self.call(|env, activity| {
            let tag = env.call_method(activity, "locale", "()Ljava/lang/String;", &[])?.l()?;
            text(env, tag)
        })
        .flatten()
    }

    /// Whether the system is in its dark theme.
    pub fn night(&self) -> bool {
        self.call(|env, activity| env.call_method(activity, "night", "()Z", &[])?.z())
            .unwrap_or(false)
    }

    /// How many of the screen's pixels a pixel of the browser's is.
    pub fn density(&self) -> Option<f32> {
        self.call(|env, activity| env.call_method(activity, "density", "()F", &[])?.f())
    }

    /// What the system covers, the keyboard at the foot while it is up,
    /// and whether it is; `None` before the window is attached.
    pub fn insets(&self) -> Option<(Insets, bool)> {
        let sides = self
            .call(|env, activity| {
                let array = env.call_method(activity, "insets", "()[I", &[])?.l()?;
                if array.is_null() {
                    return Ok(None);
                }
                let mut sides = [0; 5];
                env.get_int_array_region(JIntArray::from(array), 0, &mut sides)?;
                Ok(Some(sides))
            })
            .flatten()?;
        let [left, top, right, bars, keyboard] = sides.map(|side| side as f32);
        Some((Insets { left, top, right, bottom: bars.max(keyboard) }, keyboard > 0.0))
    }

    /// Text put on the clipboard; a secret marked so, and taken off again
    /// after half a minute.
    pub fn copy(&self, text: &str, secret: bool) {
        self.call(|env, activity| {
            let text = env.new_string(text)?;
            let arguments = [JValue::Object(&text), JValue::Bool(secret.into())];
            env.call_method(activity, "copy", "(Ljava/lang/String;Z)V", &arguments)?.v()
        });
    }

    /// The clipboard's text, if it holds any.
    pub fn paste(&self) -> Option<String> {
        self.call(|env, activity| {
            let pasted = env.call_method(activity, "paste", "()Ljava/lang/String;", &[])?.l()?;
            text(env, pasted)
        })
        .flatten()
    }

    /// Dark icons on the system's bars, or light ones.
    pub fn bar_icons(&self, dark: bool) {
        self.call(|env, activity| {
            env.call_method(activity, "barIcons", "(Z)V", &[JValue::Bool(dark.into())])?.v()
        });
    }

    /// The display asked for its highest rate, or left to choose its own.
    pub fn hurry(&self, on: bool) {
        self.call(|env, activity| {
            env.call_method(activity, "hurry", "(Z)V", &[JValue::Bool(on.into())])?.v()
        });
    }

    /// The first page is drawn: the system's picture of the start gives way
    /// to it.
    pub fn opened(&self) {
        self.call(|env, activity| env.call_method(activity, "opened", "()V", &[])?.v());
    }

    /// This thread, which draws the frames, ahead of those behind the
    /// screen.
    pub fn draw_first(&self) {
        self.call(|env, activity| env.call_method(activity, "drawFirst", "()V", &[])?.v());
    }

    /// How long the last frame took to draw and show, for the system to
    /// run this thread as fast as the display needs.
    pub fn drew(&self, took: Duration) {
        let ns = i64::try_from(took.as_nanos()).unwrap_or(i64::MAX).max(1);
        self.call(|env, activity| {
            env.call_method(activity, "drew", "(J)V", &[JValue::Long(ns)])?.v()
        });
    }

    /// Whether a developer asked for the log's `tag` (`setprop log.tag.…`).
    pub fn logs(&self, tag: &str) -> bool {
        self.call(|env, activity| {
            let tag = env.new_string(tag)?;
            let arguments = [JValue::Object(&tag)];
            env.call_method(activity, "logs", "(Ljava/lang/String;)Z", &arguments)?.z()
        })
        .unwrap_or(false)
    }

    /// The system's navigation bar in `color`, the page's above it.
    pub fn foot(&self, color: Color) {
        let color = i32::from_be_bytes([0xFF, color.red, color.green, color.blue]);
        self.call(|env, activity| {
            env.call_method(activity, "foot", "(I)V", &[JValue::Int(color)])?.v()
        });
    }

    /// The program's package, as Android names it: the browser's, or the
    /// store's.
    pub fn package(&self) -> Option<String> {
        self.call(|env, activity| {
            let name =
                env.call_method(activity, "getPackageName", "()Ljava/lang/String;", &[])?.l()?;
            text(env, name)
        })
        .flatten()
    }

    /// The site at `address` opened in the phone's own browser.
    pub fn browse(&self, address: &str) {
        self.with_text("browse", address);
    }

    /// The browser sent behind the other apps, alive.
    pub fn to_back(&self) {
        self.call(|env, activity| env.call_method(activity, "toBack", "()V", &[])?.v());
    }

    /// The song in the file at `path` played from its start.
    pub fn play(&self, path: &str) {
        self.with_text("play", path);
    }

    /// What plays steered: `how` is `Sound.java`'s (0 stopped, 1 paused,
    /// 2 resumed, 3 sent `ms` into it).
    pub fn steer(&self, how: i32, ms: i32) {
        let arguments = [JValue::Int(how), JValue::Int(ms)];
        self.call(|env, activity| env.call_method(activity, "steer", "(II)V", &arguments)?.v());
    }

    /// What plays: whether it does (0, 1 paused, 2 playing), where it is
    /// and how long it is, in ms.
    pub fn heard(&self) -> Option<[i32; 3]> {
        self.call(|env, activity| {
            let array = env.call_method(activity, "heard", "()[I", &[])?.l()?;
            let mut heard = [0; 3];
            env.get_int_array_region(JIntArray::from(array), 0, &mut heard)?;
            Ok(heard)
        })
    }

    /// The system's picker for picker `id`: files of `types` to open, one
    /// or `many`; or a place to save the file at `save`, `name` suggested.
    pub fn pick(&self, id: u32, types: &[String], many: bool, save: Option<(&str, &str)>) {
        self.call(|env, activity| {
            let strings =
                env.new_object_array(types.len() as i32, "java/lang/String", JObject::null())?;
            for (place, kind) in types.iter().enumerate() {
                let kind = env.new_string(kind)?;
                env.set_object_array_element(&strings, place as i32, kind)?;
            }
            let (file, name) = match save {
                Some((file, name)) => {
                    (JObject::from(env.new_string(file)?), JObject::from(env.new_string(name)?))
                }
                None => (JObject::null(), JObject::null()),
            };
            let arguments = [
                JValue::Int(id as i32),
                JValue::Object(&strings),
                JValue::Bool(many.into()),
                JValue::Object(&file),
                JValue::Object(&name),
            ];
            let signature = "(I[Ljava/lang/String;ZLjava/lang/String;Ljava/lang/String;)V";
            env.call_method(activity, "pick", signature, &arguments)?.v()
        });
    }

    /// What became of picker `id` (`Pickers.java` says how), once it
    /// closed.
    pub fn picked(&self, id: u32) -> Option<Vec<String>> {
        self.call(|env, activity| {
            let arguments = [JValue::Int(id as i32)];
            let array =
                env.call_method(activity, "picked", "(I)[Ljava/lang/String;", &arguments)?.l()?;
            strings(env, array)
        })
        .flatten()
    }

    /// A page made for tab `tab`, loading `uri`.
    pub fn web_open(&self, tab: u64, uri: &str) {
        self.with_tab_and_text("webOpen", tab, uri);
    }

    pub fn web_load(&self, tab: u64, uri: &str) {
        self.with_tab_and_text("webLoad", tab, uri);
    }

    /// Tab `tab`'s page sent `way` (`WebPanes.java`'s: back, forward,
    /// reload, stop).
    pub fn web_go(&self, tab: u64, way: i32) {
        self.with_tab_and_int("webGo", tab, way);
    }

    pub fn web_zoom(&self, tab: u64, percent: i32) {
        self.with_tab_and_int("webZoom", tab, percent);
    }

    pub fn web_close(&self, tab: u64) {
        let arguments = [JValue::Long(tab as i64)];
        self.call(|env, activity| env.call_method(activity, "webClose", "(J)V", &arguments)?.v());
    }

    /// The pages placed at `rect`, in the screen's pixels.
    pub fn web_place(&self, rect: render::Rect) {
        let sides = [rect.x, rect.y, rect.width, rect.height];
        let sides = sides.map(|side| JValue::Int(side.round() as i32));
        self.call(|env, activity| env.call_method(activity, "webPlace", "(IIII)V", &sides)?.v());
    }

    /// Tab `tab`'s page shown, the others hidden; none for `None`.
    pub fn web_show(&self, tab: Option<u64>) {
        let arguments = [JValue::Long(tab.map_or(-1, |tab| tab as i64))];
        self.call(|env, activity| env.call_method(activity, "webShow", "(J)V", &arguments)?.v());
    }

    /// What tab `tab`'s page said of itself since last asked
    /// (`WebPanes.java`'s `news`), if anything.
    pub fn web_news(&self, tab: u64) -> Option<Vec<String>> {
        self.call(|env, activity| {
            let arguments = [JValue::Long(tab as i64)];
            let signature = "(J)[Ljava/lang/String;";
            let array = env.call_method(activity, "webNews", signature, &arguments)?.l()?;
            strings(env, array)
        })
        .flatten()
    }

    /// The bar's popup shown over a web page at `rect`: its pixels,
    /// premultiplied RGBA, as large as the rect.
    pub fn popup_show(&self, rect: render::Rect, rgba: &[u8]) {
        self.call(|env, activity| {
            let pixels = env.byte_array_from_slice(rgba)?;
            let sides = [rect.x, rect.y, rect.width, rect.height].map(|side| side.round() as i32);
            let arguments = [
                JValue::Int(sides[0]),
                JValue::Int(sides[1]),
                JValue::Int(sides[2]),
                JValue::Int(sides[3]),
                JValue::Object(&pixels),
            ];
            env.call_method(activity, "popupShow", "(IIII[B)V", &arguments)?.v()
        });
    }

    /// The bar's popup over a web page taken away.
    pub fn popup_hide(&self) {
        self.call(|env, activity| env.call_method(activity, "popupHide", "()V", &[])?.v());
    }

    /// A text field's menu shown at `at` on the screen: its items'
    /// `labels`, and which are `enabled`.
    pub fn field_menu(&self, at: (f32, f32), labels: &[String], enabled: &[bool]) {
        self.call(|env, activity| {
            let texts =
                env.new_object_array(labels.len() as i32, "java/lang/String", JObject::null())?;
            for (place, label) in labels.iter().enumerate() {
                let label = env.new_string(label)?;
                env.set_object_array_element(&texts, place as i32, label)?;
            }
            let flags: JBooleanArray<'_> = env.new_boolean_array(enabled.len() as i32)?;
            let bytes: Vec<u8> = enabled.iter().map(|&on| u8::from(on)).collect();
            env.set_boolean_array_region(&flags, 0, &bytes)?;
            let arguments = [
                JValue::Int(at.0.round() as i32),
                JValue::Int(at.1.round() as i32),
                JValue::Object(&texts),
                JValue::Object(&flags),
            ];
            let signature = "(II[Ljava/lang/String;[Z)V";
            env.call_method(activity, "fieldMenu", signature, &arguments)?.v()
        });
    }

    /// What became of the field's menu (`FieldMenu.java`'s: none, open,
    /// dismissed, or the item chosen).
    pub fn menu_chosen(&self) -> Option<i32> {
        self.call(|env, activity| env.call_method(activity, "menuChosen", "()I", &[])?.i())
    }

    /// What the activity was started for since last asked: an app's
    /// target, from its home-screen icon; empty for the browser itself.
    pub fn take_launch(&self) -> Option<String> {
        self.call(|env, activity| {
            let launch =
                env.call_method(activity, "takeLaunch", "()Ljava/lang/String;", &[])?.l()?;
            text(env, launch)
        })
        .flatten()
    }

    /// The app `target` put on the home screen: its `title`, and its icon,
    /// the picture in the file `picture` (empty for none), else its
    /// `letter` on `color` (ARGB).
    pub fn pin_app(
        &self,
        (target, title): (&str, &str),
        picture: &str,
        (letter, color): (&str, i32),
    ) {
        self.call(|env, activity| {
            let (target, title) = (env.new_string(target)?, env.new_string(title)?);
            let (picture, letter) = (env.new_string(picture)?, env.new_string(letter)?);
            let arguments = [
                JValue::Object(&target),
                JValue::Object(&title),
                JValue::Object(&picture),
                JValue::Object(&letter),
                JValue::Int(color),
            ];
            let signature =
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)V";
            env.call_method(activity, "pinApp", signature, &arguments)?.v()
        });
    }

    /// What the phone's recent apps call the browser: an app's title; its
    /// own for "".
    pub fn task_label(&self, label: &str) {
        self.with_text("taskLabel", label);
    }

    /// The keyboard's focus taken back from a web page.
    pub fn take_focus(&self) {
        self.call(|env, activity| env.call_method(activity, "takeFocus", "()V", &[])?.v());
    }

    fn with_tab_and_text(&self, name: &str, tab: u64, text: &str) {
        self.call(|env, activity| {
            let text = env.new_string(text)?;
            let arguments = [JValue::Long(tab as i64), JValue::Object(&text)];
            env.call_method(activity, name, "(JLjava/lang/String;)V", &arguments)?.v()
        });
    }

    fn with_tab_and_int(&self, name: &str, tab: u64, value: i32) {
        let arguments = [JValue::Long(tab as i64), JValue::Int(value)];
        self.call(|env, activity| env.call_method(activity, name, "(JI)V", &arguments)?.v());
    }

    /// The activity's method `name` called with `argument`.
    fn with_text(&self, name: &str, argument: &str) {
        self.call(|env, activity| {
            let argument = env.new_string(argument)?;
            env.call_method(activity, name, "(Ljava/lang/String;)V", &[JValue::Object(&argument)])?
                .v()
        });
    }
}

/// A Java array of strings' texts, a null string empty; `None` for null.
fn strings(env: &mut JNIEnv<'_>, array: JObject<'_>) -> jni::errors::Result<Option<Vec<String>>> {
    if array.is_null() {
        return Ok(None);
    }
    let array = JObjectArray::from(array);
    let mut texts = Vec::new();
    for place in 0..env.get_array_length(&array)? {
        let element = env.get_object_array_element(&array, place)?;
        texts.push(text(env, element)?.unwrap_or_default());
    }
    Ok(Some(texts))
}

/// A Java string's text; `None` for null.
fn text(env: &mut JNIEnv<'_>, object: JObject<'_>) -> jni::errors::Result<Option<String>> {
    if object.is_null() {
        return Ok(None);
    }
    Ok(Some(env.get_string(&JString::from(object))?.into()))
}

/// The virtual machine and the activity, as android-activity holds them.
#[allow(unsafe_code)]
fn reach(app: &AndroidApp) -> Option<(JavaVM, JObject<'static>)> {
    // SAFETY: android-activity hands over the process's virtual machine,
    // and a global reference to the activity that it keeps for as long as
    // `android_main` runs; the browser is done with both before it returns.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }.ok()?;
    // SAFETY: as above; the reference is the activity's, not this frame's.
    let activity = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    Some((vm, activity))
}
