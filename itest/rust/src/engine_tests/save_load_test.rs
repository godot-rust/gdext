/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use godot::classes;
use godot::classes::notify::NodeNotification;
use godot::obj::{Base, Gd, NewAlloc, NewGd, OnReady};
use godot::register::GodotClass;
use godot::tools::{load, save, try_load, try_save};

use crate::framework::itest;

// Exported Web builds mount `res://` as a read-only `.pck`, so write temporary resources to `user://` on Wasm.
#[cfg(target_family = "wasm")]
const TEST_DIR: &str = "user://";
#[cfg(not(target_family = "wasm"))]
const TEST_DIR: &str = "res://";

fn remove_test_file(file_name: &str) {
    #[cfg(target_family = "wasm")]
    let file_path = {
        use godot::classes::Os;
        use godot::obj::Singleton;

        let user_dir = Os::singleton().get_user_data_dir().to_string();
        std::path::PathBuf::from(user_dir).join(file_name)
    };
    #[cfg(not(target_family = "wasm"))]
    let file_path = {
        let godot_path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../godot/"));
        godot_path.join(file_name)
    };

    std::fs::remove_file(&file_path)
        .unwrap_or_else(|_| panic!("couldn't remove test file: {}", file_path.display()));
}

#[derive(GodotClass)]
#[class(base=Resource, init)]
struct SavedGame {
    #[var(pub)]
    #[export]
    level: u32,
}

// Needed to test OnReady integration of load.
#[derive(GodotClass)]
#[class(base=Node, init)]
struct GameLoader {
    // Test also more complex expressions.
    #[init(load = &format!("{TEST_DIR}{RESOURCE_NAME}"))]
    game: OnReady<Gd<SavedGame>>,

    _base: Base<classes::Node>,
}

const RESOURCE_NAME: &str = "test_resource.tres";
const FAULTY_PATH: &str = "no_such_path";

#[itest]
fn save_test() {
    let res_path = format!("{TEST_DIR}{RESOURCE_NAME}");

    let resource = SavedGame::new_gd();

    let res = try_save(&resource, FAULTY_PATH);
    assert!(res.is_err());

    let res = try_save(&resource, &res_path);
    assert!(res.is_ok());

    save(&resource, &res_path);

    remove_test_file(RESOURCE_NAME);
}

#[itest]
fn load_test() {
    let level = 2317;
    let res_path = format!("{TEST_DIR}{RESOURCE_NAME}");

    let mut resource = SavedGame::new_gd();
    resource.bind_mut().set_level(level);

    save(&resource, &res_path);

    let res = try_load::<SavedGame>(FAULTY_PATH);
    assert!(res.is_err());

    let res = try_load::<SavedGame>(&res_path);
    assert!(res.is_ok());

    let loaded = res.unwrap();
    assert_eq!(loaded.bind().get_level(), level);

    let loaded = load::<SavedGame>(&res_path);
    assert_eq!(loaded.bind().get_level(), level);

    remove_test_file(RESOURCE_NAME);
}

#[itest]
fn load_with_onready() {
    let res_path = format!("{TEST_DIR}{RESOURCE_NAME}");

    let mut resource = SavedGame::new_gd();
    resource.bind_mut().set_level(555);

    save(&resource, &res_path);

    let mut loader = GameLoader::new_alloc();
    loader.notify(NodeNotification::READY);
    assert_eq!(loader.bind().game.bind().get_level(), 555);
    loader.free();

    remove_test_file(RESOURCE_NAME);
}

#[cfg(feature = "experimental-threads")]
#[itest(async)]
fn threaded_load_test() -> godot::task::TaskHandle {
    use godot::tools::{load_threaded, try_load_threaded};

    godot::task::spawn(async {
        let level = 2317;
        let res_path = format!("{TEST_DIR}{RESOURCE_NAME}");

        let mut resource = SavedGame::new_gd();
        resource.bind_mut().set_level(level);

        save(&resource, &res_path);

        // TODO(v0.6): suppress "ERROR" print in API itself.
        let res = try_load_threaded::<SavedGame>(FAULTY_PATH).await;
        assert!(res.is_err());

        let res = try_load_threaded::<SavedGame>(&res_path).await;
        assert!(res.is_ok());

        let loaded = res.unwrap();
        assert_eq!(loaded.bind().get_level(), level);

        let loaded = load_threaded::<SavedGame>(&res_path).await;
        assert_eq!(loaded.bind().get_level(), level);

        remove_test_file(RESOURCE_NAME);
    })
}
