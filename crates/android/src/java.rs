//! What the browser asks of Android that only Java reaches, through the
//! activity's own methods (`BrowserActivity.java`): the system's language,
//! theme, density and insets; the clipboard; another app for an address;
//! the system bars' icons; leaving for the background; the song the apps
//! play; the system's file pickers.
//!
//! Each call runs in a local frame of its own, so the references it makes
//! are freed when it returns: this thread never goes back to Java to have
//! them freed. A Java exception is cleared, the call then saying nothing.

use android_activity::AndroidApp;
use jni::objects::{JIntArray, JObject, JObjectArray, JString, JValue};
use jni::{JNIEnv, JavaVM};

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

    /// What the system covers, the keyboard at the foot while it is up;
    /// `None` before the window is attached.
    pub fn insets(&self) -> Option<Insets> {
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
        Some(Insets { left, top, right, bottom: bars.max(keyboard) })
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

    /// `uri` opened by the app the system opens it with.
    pub fn view(&self, uri: &str) {
        self.with_text("view", uri);
    }

    /// Dark icons on the system's bars, or light ones.
    pub fn bar_icons(&self, dark: bool) {
        self.call(|env, activity| {
            env.call_method(activity, "barIcons", "(Z)V", &[JValue::Bool(dark.into())])?.v()
        });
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
            if array.is_null() {
                return Ok(None);
            }
            let array = JObjectArray::from(array);
            let mut picked = Vec::new();
            for place in 0..env.get_array_length(&array)? {
                let element = env.get_object_array_element(&array, place)?;
                picked.push(text(env, element)?.unwrap_or_default());
            }
            Ok(Some(picked))
        })
        .flatten()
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
