//! JNI entry points for `io.github.andrasulthan.omniboard.Native`.
//!
//! The whole bridge is one function: Kotlin passes an operation name and its
//! arguments as JSON, Rust answers with JSON. A panic never crosses into Kotlin;
//! it comes back as `{"error": ...}` and the Kotlin side ignores that event.

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn read(env: &mut JNIEnv, s: &JString) -> String {
    if s.is_null() {
        return String::new();
    }
    env.get_string(s).map(|v| v.into()).unwrap_or_default()
}

/// `external fun call(op: String, args: String): String`
#[no_mangle]
pub extern "system" fn Java_io_github_andrasulthan_omniboard_Native_call<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    op: JString<'local>,
    args: JString<'local>,
) -> jstring {
    let op = read(&mut env, &op);
    let args = read(&mut env, &args);
    let out = catch_unwind(AssertUnwindSafe(|| omniboard_core::call(&op, &args)))
        .unwrap_or_else(|_| omniboard_core::error_json("panic"));
    match env.new_string(out) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `external fun version(): String`, used to check that the library loaded.
#[no_mangle]
pub extern "system" fn Java_io_github_andrasulthan_omniboard_Native_version<'local>(
    env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> jstring {
    match env.new_string(omniboard_core::VERSION) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
