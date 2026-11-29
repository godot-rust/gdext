/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use godot::prelude::*;

// Compile-time coverage for `#[class(icon = "...")]`: the generated registration code must be valid.
#[derive(GodotClass)]
#[class(init, icon = "res://icons/class_with_icon.svg")]
struct ClassWithIcon {}
