//! What Kotlin calls (`app.turbomusic.core.Core`): `open` once, then `ask`. News goes the other way through `Core.news`.
//! An error in here answers `{"error": …}`; it never takes the app down (the `phone` profile unwinds for that).

use crate::engine::Engine;
use jni::objects::{GlobalRef, JByteBuffer, JClass, JString, JValue};
use jni::sys::{jboolean, jint, jstring};
use jni::{JNIEnv, JavaVM};
use serde_json::{Value, json};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::OnceLock;

static ENGINE: OnceLock<Engine> = OnceLock::new();

/// Tells the app something, from whatever thread this is.
fn news(vm: &JavaVM, class: &GlobalRef, v: &Value) {
    // a thread stays attached until it ends: attaching for every word would make a Java thread each time
    let Ok(mut env) = vm.attach_current_thread_as_daemon() else { return };
    let said = env.with_local_frame(4, |env| -> jni::errors::Result<()> {
        let text = env.new_string(v.to_string())?;
        let class: &JClass = class.as_obj().into();
        env.call_static_method(class, "news", "(Ljava/lang/String;)V", &[JValue::Object(&text)]).map(|_| ())
    });
    if said.is_err() { let _ = env.exception_clear(); }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_turbomusic_core_Core_open(mut env: JNIEnv, class: JClass, dir: JString, cache: JString, version: JString) -> jboolean {
    let mut text = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (dir, cache, version) = (text(&dir), text(&cache), text(&version));
    let (Ok(vm), Ok(class)) = (env.get_java_vm(), env.new_global_ref(class)) else { return 0 };
    catch_unwind(AssertUnwindSafe(|| { ENGINE.get_or_init(|| Engine::open(dir.as_ref(), cache.as_ref(), &version, move |v| news(&vm, &class, &v))); })).is_ok() as jboolean
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_turbomusic_core_Core_ask(mut env: JNIEnv, _: JClass, op: JString, q: JString) -> jstring {
    let mut text = |s: &JString| env.get_string(s).map(String::from).unwrap_or_default();
    let (op, q) = (text(&op), text(&q));
    let answer = catch_unwind(AssertUnwindSafe(|| match ENGINE.get() {
        Some(e) => e.ask(&op, &serde_json::from_str(&q).unwrap_or(Value::Null)),
        None => json!({ "error": "not open" }),
    })).unwrap_or_else(|_| json!({ "error": format!("{op} broke off") }));
    env.new_string(answer.to_string()).map_or(std::ptr::null_mut(), |s| s.into_raw())
}

/// The first `len` bytes of a direct buffer, as 16-bit sound, changed in place. On the player's own thread.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_turbomusic_core_Core_shape(env: JNIEnv, _: JClass, buffer: JByteBuffer, len: jint, channels: jint, rate: jint, stream: jint) {
    let (Some(e), Ok(at), Ok(room)) = (ENGINE.get(), env.get_direct_buffer_address(&buffer), env.get_direct_buffer_capacity(&buffer)) else { return };
    let len = (len.max(0) as usize).min(room);
    // the buffer is the player's and is not touched by it while this call runs
    let pcm = unsafe { std::slice::from_raw_parts_mut(at, len) };
    let _ = catch_unwind(AssertUnwindSafe(|| e.shape(pcm, channels.max(0) as usize, rate.max(1) as u32, stream.max(0) as usize)));
}
