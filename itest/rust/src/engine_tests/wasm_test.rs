/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use godot::init::is_main_thread;

use crate::framework::itest;

#[itest]
fn wasm_main_thread() {
    assert!(is_main_thread());
}

#[cfg(feature = "codegen-full")]
#[itest]
fn wasm_javascript_bridge_eval() {
    use godot::builtin::Variant;
    use godot::classes::JavaScriptBridge;
    use godot::obj::Singleton;

    let mut js = JavaScriptBridge::singleton();
    // JavaScript numbers are IEEE-754 floats, so Godot marshals numeric results as `f64` (`VariantType::FLOAT`).
    let result: Variant = js.eval("6 * 7");
    assert_eq!(result.try_to::<f64>().unwrap(), 42.0);

    let greeting: Variant = js.eval("'hello' + ' ' + 'wasm'");
    assert_eq!(greeting.try_to::<String>().unwrap(), "hello wasm");
}
