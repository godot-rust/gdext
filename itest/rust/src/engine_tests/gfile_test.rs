/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use std::io::{BufRead, BufReader, BufWriter, Read, Seek, SeekFrom, Write};

use godot::builtin::GString;
use godot::classes::file_access::ModeFlags;
use godot::tools::GFile;

use crate::framework::itest;

// Exported Web builds mount `res://` as a read-only `.pck`, so write temporary files to `user://` on Wasm.
#[cfg(target_family = "wasm")]
const TEST_FULL_PATH: &str = "user://file_tests";
#[cfg(not(target_family = "wasm"))]
const TEST_FULL_PATH: &str = "res://file_tests";

fn remove_test_file() {
    #[cfg(target_family = "wasm")]
    let test_file_path = {
        use godot::classes::Os;
        use godot::obj::Singleton;

        let user_dir = Os::singleton().get_user_data_dir().to_string();
        std::path::PathBuf::from(user_dir).join("file_tests")
    };
    #[cfg(not(target_family = "wasm"))]
    let test_file_path = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../godot/",
        "file_tests"
    ));

    std::fs::remove_file(&test_file_path)
        .unwrap_or_else(|_| panic!("couldn't remove test file: {}", test_file_path.display()));
}

#[itest]
fn basic_read_write_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE).unwrap();
    let line_to_store = GString::from("TESTING1");
    file.write_gstring_line(&line_to_store).unwrap();
    drop(file);

    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::READ).unwrap();
    let gotten_line = file.read_gstring_line().unwrap();
    assert_eq!(line_to_store, gotten_line);
    drop(file);

    remove_test_file();
}

#[itest]
fn write_trait_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE).unwrap();

    let integers: Vec<u8> = (0..=50).collect();
    file.write_all(&integers)
        .expect("couldn't write integer vector");

    assert_eq!(file.length(), integers.len() as u64);
    drop(file);
    remove_test_file();
}

#[itest]
fn read_trait_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE).unwrap();

    let integers: Vec<u8> = (0..=50).collect();
    file.write_all(&integers)
        .expect("couldn't write integer vector");
    drop(file);

    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::READ).unwrap();

    let mut read_integers = Vec::new();
    file.read_to_end(&mut read_integers)
        .expect("couldn't read numbers");

    assert_eq!(integers, read_integers);
    drop(file);
    remove_test_file();
}

#[itest]
fn bufwriter_works() {
    let file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE).unwrap();
    let mut bufwriter = BufWriter::new(file);

    let integers: Vec<u8> = (0..=255).collect();
    bufwriter
        .write_all(&integers)
        .expect("couldn't write integer vector");

    drop(bufwriter);

    remove_test_file();
}

#[itest]
fn bufreader_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE).unwrap();

    let integers: Vec<u8> = (0..=50).collect();
    file.write_all(&integers)
        .expect("couldn't write integer vector");
    drop(file);

    let file = GFile::open(TEST_FULL_PATH, ModeFlags::READ).unwrap();
    let mut bufreader = BufReader::new(file);

    let mut read_integers = Vec::new();
    bufreader
        .read_to_end(&mut read_integers)
        .expect("couldn't read numbers");

    assert_eq!(integers, read_integers);
    drop(bufreader);
    remove_test_file();
}

#[itest]
fn seek_trait_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE_READ).unwrap();

    let integers: Vec<u8> = (0..=50).step_by(1).collect();
    file.write_all(&integers)
        .expect("couldn't write integer vector");

    file.seek(SeekFrom::Start(10))
        .expect("couldn't seek from start");
    let val = file.read_u8().unwrap();

    assert_eq!(integers[10], val);

    file.seek(SeekFrom::End(-1))
        .expect("couldn't seek from end");
    let val = file.read_u8().unwrap();

    assert_eq!(integers[integers.len() - 1], val);

    file.seek(SeekFrom::Current(-10))
        .expect("couldn't seek from current");
    file.seek(SeekFrom::Current(-10))
        .expect("couldn't seek from current");
    let val = file.read_u8().unwrap();

    assert_eq!(integers[integers.len() - 10 - 10], val);

    // Seeking past the end is valid; only positions before the beginning are rejected.
    file.seek(SeekFrom::End(5)).expect("seek past end");
    let fill_buf_after_end = file.fill_buf().expect("fill buffer past end");
    assert!(fill_buf_after_end.is_empty());

    let mut after_end = String::new();
    let read_line_after_end = file.read_line(&mut after_end).expect("read line past end");
    assert_eq!(read_line_after_end, 0);
    assert!(after_end.is_empty());

    file.seek(SeekFrom::End(-(integers.len() as i64) - 1))
        .expect_err("seek before beginning");
    file.seek(SeekFrom::Current(i64::MIN))
        .expect_err("overflowing seek");

    drop(file);
    remove_test_file();
}

#[itest]
fn bufread_trait_works() {
    let mut file = GFile::open(TEST_FULL_PATH, ModeFlags::WRITE_READ).unwrap();

    let lines = String::from("First line\nSecond line\nThird line\nFourth\nLast line");

    file.write_gstring(&lines).expect("couldn't write to file");
    file.rewind().unwrap();

    let mut read_lines = String::new();

    for i in 0..5 {
        file.read_line(&mut read_lines)
            .unwrap_or_else(|_| panic!("couldn't read line {i}"));
    }

    assert_eq!(lines, read_lines);
    drop(file);
    remove_test_file();
}
