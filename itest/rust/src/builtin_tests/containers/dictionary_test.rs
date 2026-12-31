/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

use std::collections::{BTreeMap, HashMap, HashSet};

use godot::builtin::{
    AnyDictionary, Dictionary, GString, VarDictionary, Variant, VariantType, idict, varray, vdict,
};
use godot::classes::RefCounted;
use godot::init::GdextBuild;
use godot::meta::inspect::ElementType;
use godot::meta::{Element, FromGodot, ToGodot};
use godot::obj::NewGd;

use crate::framework::{
    assert_match, create_gdscript, expect_panic, expect_panic_or_nothing, itest,
};

#[itest]
fn dictionary_default() {
    assert_eq!(VarDictionary::default().len(), 0);
}

#[itest]
fn dictionary_new() {
    assert_eq!(VarDictionary::new().len(), 0);
}

#[itest]
fn dictionary_from_iterator() {
    let dictionary: VarDictionary = [("foo", 1), ("bar", 2)]
        .into_iter()
        .map(|(k, v)| (k.to_variant(), v.to_variant()))
        .collect();

    assert_eq!(dictionary.len(), 2);
    assert_eq!(dictionary.get("foo"), Some(1.to_variant()), "key = \"foo\"");
    assert_eq!(dictionary.get("bar"), Some(2.to_variant()), "key = \"bar\"");

    let dictionary: VarDictionary = [(1, "foo"), (2, "bar")]
        .into_iter()
        .map(|(k, v)| (k.to_variant(), v.to_variant()))
        .collect();

    assert_eq!(dictionary.len(), 2);
    assert_eq!(dictionary.get(1), Some("foo".to_variant()), "key = 1");
    assert_eq!(dictionary.get(2), Some("bar".to_variant()), "key = 2");
}

#[itest]
fn dictionary_extend_from_hashmap() {
    let mut dictionary = VarDictionary::new();
    dictionary.extend(
        HashMap::from([("foo", 1), ("bar", 2)])
            .into_iter()
            .map(|(k, v)| (k.to_variant(), v.to_variant())),
    );

    assert_eq!(dictionary.len(), 2);
    assert_eq!(dictionary.get("foo"), Some(1.to_variant()), "key = \"foo\"");
    assert_eq!(dictionary.get("bar"), Some(2.to_variant()), "key = \"bar\"");

    let mut dictionary = VarDictionary::new();
    dictionary.extend(
        HashMap::from([(1, "foo"), (2, "bar")])
            .into_iter()
            .map(|(k, v)| (k.to_variant(), v.to_variant())),
    );

    assert_eq!(dictionary.len(), 2);
    assert_eq!(dictionary.get(1), Some("foo".to_variant()), "key = 1");
    assert_eq!(dictionary.get(2), Some("bar".to_variant()), "key = 2");
}

#[itest]
fn dictionary_macro() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar"
    };

    assert_eq!(dictionary.len(), 3);
    assert_eq!(dictionary.get("foo"), Some(0.to_variant()), "key = \"foo\"");
    assert_eq!(
        dictionary.get("bar"),
        Some(true.to_variant()),
        "key = \"bar\""
    );
    assert_eq!(
        dictionary.get("baz"),
        Some("foobar".to_variant()),
        "key = \"baz\""
    );

    let empty = vdict!();
    assert!(empty.is_empty());

    let key = "num";
    let dict_complex = vdict! {
        key => 10,
        "bool" => true,
        1 + 2 => &Variant::nil(),
    };
    assert_eq!(dict_complex.get("num"), Some(10.to_variant()));
    assert_eq!(dict_complex.get("bool"), Some(true.to_variant()));
    assert_eq!(dict_complex.get(3), Some(Variant::nil()));
}

#[itest]
fn dictionary_clone() {
    let subdictionary = vdict! {
        "baz" => true,
        "foobar" => false
    };
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => &subdictionary
    };

    #[allow(clippy::redundant_clone)]
    let clone = dictionary.clone();
    VarDictionary::from_variant(&clone.get("bar").unwrap()).set("final", 4);
    assert_eq!(subdictionary.get("final"), Some(4.to_variant()));
}

#[itest]
fn dictionary_hash() {
    use godot::builtin::Vector2i;

    let a = vdict! {
        "foo" => 0,
        "bar" => true,
        Vector2i::new(4, -1) => "foobar",
    };
    let b = vdict! {
        "foo" => 0,
        "bar" => true,
        Vector2i::new(4, -1) => "foobar" // No comma to test macro.
    };
    let c = vdict! {
        "foo" => 0,
        Vector2i::new(4, -1) => "foobar",
        "bar" => true,
    };

    assert_eq!(
        a.hash_u32(),
        b.hash_u32(),
        "equal dictionaries have same hash"
    );
    assert_ne!(
        a.hash_u32(),
        c.hash_u32(),
        "dictionaries with reordered content have different hash"
    );

    // NaNs are not equal (since Godot 4.2) but share same hash.
    assert_eq!(
        vdict! {772 => f32::NAN}.hash_u32(),
        vdict! {772 => f32::NAN}.hash_u32()
    );
}

#[itest]
fn dictionary_duplicate_deep() {
    let subdictionary = vdict! {
        "baz" => true,
        "foobar" => false
    };
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => &subdictionary
    };
    let clone = dictionary.duplicate_deep();
    VarDictionary::from_variant(&clone.get("bar").unwrap()).set("baz", 4);
    assert_eq!(
        subdictionary.get("baz"),
        Some(true.to_variant()),
        "key = \"baz\""
    );
}

#[itest]
fn dictionary_duplicate_shallow() {
    let subdictionary = vdict! {
        "baz" => true,
        "foobar" => false
    };
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => &subdictionary
    };

    let mut clone = dictionary.duplicate_shallow();
    VarDictionary::from_variant(&clone.get("bar").unwrap()).set("baz", 4);
    assert_eq!(
        subdictionary.get("baz"),
        Some(4.to_variant()),
        "key = \"baz\""
    );

    clone.set("foo", false);
    assert_eq!(dictionary.get("foo"), Some(0.to_variant()));
    assert_eq!(clone.get("foo"), Some(false.to_variant()));
}

#[itest]
fn dictionary_get() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };

    assert_eq!(dictionary.get("foo"), Some(0.to_variant()), "key = \"foo\"");
    assert_eq!(
        dictionary.get("bar"),
        Some(true.to_variant()),
        "key = \"bar\""
    );
    assert_eq!(dictionary.get("baz"), Some("foobar".to_variant()));
    assert_eq!(dictionary.get("nil"), Some(Variant::nil()), "key = \"nil\"");
    assert_eq!(dictionary.get("missing"), None, "key = \"missing\"");
    assert_eq!(
        dictionary.get_or_nil("nil"),
        Variant::nil(),
        "key = \"nil\""
    );
    assert_eq!(
        dictionary.get_or_nil("missing"),
        Variant::nil(),
        "key = \"missing\""
    );
    assert_eq!(dictionary.get("foobar"), None, "key = \"foobar\"");
}

#[itest]
fn dictionary_at() {
    let dictionary = vdict! {
        "foo" => 0,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };

    assert_eq!(dictionary.at("foo"), 0.to_variant(), "key = \"foo\"");
    assert_eq!(dictionary.at("baz"), "foobar".to_variant(), "key = \"baz\"");
    assert_eq!(dictionary.at("nil"), Variant::nil(), "key = \"nil\"");
    expect_panic("key = \"bar\"", || {
        dictionary.at("bar");
    });
}

#[itest]
fn dictionary_get_or_insert() {
    let mut dict = vdict! {
        "existing" => 11,
        "existing_nil" => &Variant::nil(),
    };

    // Existing key -> return old value.
    let result = dict.get_or_insert("existing", 22);
    assert_eq!(result, 11.to_variant());
    assert_eq!(dict.at("existing"), 11.to_variant());

    // New key -> insert + return new value.
    let result = dict.get_or_insert("new_key", &Variant::nil());
    assert_eq!(result, Variant::nil());
    assert_eq!(dict.at("new_key"), Variant::nil());

    // Existing key, with NIL value -> return old value.
    let result = dict.get_or_insert("existing_nil", "string");
    assert_eq!(result, Variant::nil());
    assert_eq!(dict.at("existing_nil"), Variant::nil());

    // New NIL key -> insert + return new value.
    let result = dict.get_or_insert(&Variant::nil(), 11);
    assert_eq!(result, 11.to_variant());
    assert_eq!(dict.at(&Variant::nil()), 11.to_variant());

    // Existing NIL key -> return old value.
    let result = dict.get_or_insert(&Variant::nil(), 22);
    assert_eq!(result, 11.to_variant());
    assert_eq!(dict.at(&Variant::nil()), 11.to_variant());
}

#[itest]
fn dictionary_set() {
    let mut dictionary = vdict! { "zero" => 0, "one" => 1 };

    dictionary.set("zero", 2);
    assert_eq!(dictionary, vdict! { "zero" => 2, "one" => 1 });
}

#[itest]
fn dictionary_set_readonly() {
    let mut dictionary = vdict! { "zero" => 0, "one" => 1 }.into_read_only();

    // Fails silently in safeguards-disengaged (no UB).
    expect_panic_or_nothing(
        "Mutating read-only dictionary (safeguards-balanced)",
        || {
            dictionary.set("zero", 2);
        },
    );

    assert_eq!(dictionary.at("zero"), 0.to_variant());
}

#[itest]
fn dictionary_insert() {
    let mut dictionary = vdict! {
        "foo" => 0,
        "bar" => 1,
    };

    assert_eq!(dictionary.insert("bar", 2), Some(1.to_variant()));
    assert_eq!(
        dictionary
            .iter_shared()
            .typed::<String, i64>()
            .collect::<HashMap<_, _>>(),
        HashMap::from([("foo".into(), 0), ("bar".into(), 2)])
    );
    assert_eq!(dictionary.insert("baz", 3), None);
    assert_eq!(
        dictionary
            .iter_shared()
            .typed::<String, i64>()
            .collect::<HashMap<_, _>>(),
        HashMap::from([("foo".into(), 0), ("bar".into(), 2), ("baz".into(), 3)])
    );
}

#[itest]
fn dictionary_insert_multiple() {
    let mut dictionary = vdict! {};
    assert!(dictionary.is_empty());

    dictionary.set(1, true);
    assert_eq!(dictionary.get(1), Some(true.to_variant()));

    let mut other = vdict! {};
    assert!(other.is_empty());

    other.set(1, 2);
    assert_eq!(other.get(1), Some(2.to_variant()));
}

#[itest]
fn dictionary_insert_long() {
    let mut dictionary = vdict! {};
    let old = dictionary.insert("abcdefghijklmnopqrstuvwxyz", "zabcdefghijklmnopqrstuvwxy");
    assert_eq!(old, None);
    assert_eq!(
        dictionary.get("abcdefghijklmnopqrstuvwxyz"),
        Some("zabcdefghijklmnopqrstuvwxy".to_variant())
    );
}

#[itest]
fn dictionary_extend() {
    let mut dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
    };
    assert_eq!(dictionary.get("foo"), Some(0.to_variant()));
    let other = vdict! {
        "bar" => "new",
        "baz" => &Variant::nil(),
    };
    dictionary.extend_dictionary(&other, false);
    assert_eq!(dictionary.get("bar"), Some(true.to_variant()));
    assert_eq!(dictionary.get("baz"), Some(Variant::nil()));

    let mut dictionary = vdict! {
        "bar" => true,
    };
    let other = vdict! {
        "bar" => "new",
    };
    dictionary.extend_dictionary(&other, true);
    assert_eq!(dictionary.get("bar"), Some("new".to_variant()));
}

#[itest]
fn dictionary_remove() {
    let mut dictionary = vdict! {
        "foo" => 0,
    };
    assert_eq!(dictionary.remove("foo"), Some(0.to_variant()));
    assert!(!dictionary.contains_key("foo"));
    assert!(dictionary.is_empty());
}

#[itest]
fn dictionary_clear() {
    let mut dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar"
    };

    assert!(!dictionary.is_empty());
    dictionary.clear();
    assert!(dictionary.is_empty());
}

#[itest]
fn dictionary_find_key() {
    let mut dict = vdict! {
        "zero" => 0,
        "yes" => true,
    };

    assert_eq!(dict.find_key_by_value(0), Some("zero".to_variant()));
    assert_eq!(dict.find_key_by_value(1), None);
    assert_eq!(dict.find_key_by_value(true), Some("yes".to_variant()));

    dict.set(&Variant::nil(), "nil");
    assert_eq!(dict.find_key_by_value("nil"), Some(Variant::nil()));

    // Multiple candidates -> first one returned.
    dict.set(0, "nil");
    assert_eq!(dict.find_key_by_value("nil"), Some(Variant::nil()));

    // NIL key exists, but searched value is absent -> must not return Some(nil).
    assert_eq!(dict.find_key_by_value(2), None);

    // Searched value is NIL -> only matches a key that actually maps to NIL.
    assert_eq!(dict.find_key_by_value(&Variant::nil()), None);
    dict.set(1, &Variant::nil());
    assert_eq!(
        dict.find_key_by_value(&Variant::nil()),
        Some(1.to_variant())
    );
}

#[itest]
fn dictionary_contains_keys() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
    };

    assert!(dictionary.contains_key("foo"), "key = \"foo\"");
    assert!(dictionary.contains_key("bar"), "key = \"bar\"");
    assert!(
        dictionary.contains_all_keys(&varray!["foo", "bar"]),
        "keys = [\"foo\", \"bar\"]"
    );
    assert!(!dictionary.contains_key("missing"), "key = \"missing\"");
    assert!(
        !dictionary.contains_all_keys(&varray!["foo", "bar", "missing"]),
        "keys = [\"foo\", \"bar\", \"missing\"]"
    );
}

#[itest]
fn dictionary_keys_values() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
    };

    assert_eq!(dictionary.keys_array(), varray!["foo", "bar"]);
    assert_eq!(dictionary.values_array(), varray![0, true]);
}

#[itest]
fn dictionary_equal() {
    assert_eq!(vdict! {"foo" => "bar"}, vdict! {"foo" => "bar"});
    assert_ne!(vdict! {"foo" => "bar"}, vdict! {"bar" => "foo"});

    // Note: used to be equal for Godot < 4.2; changed in https://github.com/godotengine/godot/pull/74588.
    assert_ne!(vdict! {1 => f32::NAN}, vdict! {1 => f32::NAN});
}

#[itest]
fn dictionary_iter() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };

    let map = HashMap::<String, Variant>::from([
        ("foo".to_string(), 0.to_variant()),
        ("bar".to_string(), true.to_variant()),
        ("baz".to_string(), "foobar".to_variant()),
        ("nil".to_string(), Variant::nil()),
    ]);

    let map2: HashMap<String, Variant> = dictionary.iter_shared().typed().collect();
    assert_eq!(map, map2);
}

#[itest]
fn dictionary_iter_size_hint() {
    // Test a completely empty dict.
    let dictionary = VarDictionary::new();
    let iter = dictionary.iter_shared();
    assert_eq!(iter.size_hint(), (0, Some(0)));

    // Test a full dictionary being emptied.
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };

    let mut dictionary_clone = dictionary.clone();
    let mut iter = dictionary.iter_shared();
    assert_eq!(iter.size_hint(), (4, Some(4)));

    iter.next();
    iter.next();
    iter.next();
    assert_eq!(iter.size_hint(), (1, Some(1)));

    iter.next();
    assert_eq!(iter.size_hint(), (0, Some(0)));

    iter.next();
    assert_eq!(iter.size_hint(), (0, Some(0)));

    // Insertion while iterating is allowed and might change size hint.
    dictionary_clone.set("new_key", "soma_val");
    assert_eq!(iter.size_hint(), (1, Some(1)));

    // Removal while iterating is also allowed and might change size_hint.
    dictionary_clone.remove("new_key");
    assert_eq!(iter.size_hint(), (0, Some(0)));
}

#[itest]
fn dictionary_iter_equals_big() {
    let dictionary: VarDictionary = (0..1000)
        .zip(0..1000)
        .map(|(k, v)| (k.to_variant(), v.to_variant()))
        .collect();
    let map: HashMap<i64, i64> = (0..1000).zip(0..1000).collect();
    let collected_map: HashMap<i64, i64> = dictionary.iter_shared().typed::<i64, i64>().collect();
    assert_eq!(map, collected_map);
    let collected_dictionary: VarDictionary = collected_map
        .into_iter()
        .map(|(k, v)| (k.to_variant(), v.to_variant()))
        .collect();
    assert_eq!(dictionary, collected_dictionary);
}

// Insertion mid-iteration seems to work and is not explicitly forbidden in the docs:
// https://docs.godotengine.org/en/latest/classes/class_dictionary.html#description

#[itest]
fn dictionary_iter_insert() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };
    let mut dictionary2 = dictionary.clone();

    let mut iter = dictionary.iter_shared();
    iter.next();
    iter.next();

    let prev = dictionary2.insert("new_key", 10);
    assert_eq!(prev, None);

    let v: Vec<_> = iter.collect();
    assert_eq!(dictionary.len(), 5);
    assert!(dictionary.contains_key("new_key"));
    assert_eq!(v.len(), 3);
    assert!(v.contains(&("new_key".to_variant(), 10.to_variant())));
}

#[itest]
fn dictionary_iter_insert_after_completion() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };
    let mut dictionary2 = dictionary.clone();
    let mut iter = dictionary.iter_shared();
    for _ in 0..4 {
        iter.next();
    }
    assert_eq!(iter.next(), None);

    dictionary2.set("new_key", 10);
    assert_eq!(iter.next(), None);
    assert_eq!(dictionary.len(), 5);
}

#[itest]
fn dictionary_iter_big() {
    let dictionary: VarDictionary = (0..256)
        .zip(0..256)
        .map(|(k, v)| (k.to_variant(), v.to_variant()))
        .collect();
    let mut dictionary2 = dictionary.clone();
    let mut iter = dictionary.iter_shared();

    for _ in 0..4 {
        for _ in 0..4 {
            for _ in 0..16 {
                iter.next();
            }
            dictionary2.set("a", "b");
        }
        dictionary2.clear();
        dictionary2.extend(
            (0..64)
                .zip(0..64)
                .map(|(k, v)| (k.to_variant(), v.to_variant())),
        );
    }
    assert_eq!(
        dictionary2,
        (0..64)
            .zip(0..64)
            .map(|(k, v)| (k.to_variant(), v.to_variant()))
            .collect()
    );
}

#[itest]
fn dictionary_iter_simultaneous() {
    let dictionary = vdict! {
        "foo" => 10,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };

    let map: HashMap<String, (Variant, Variant)> = dictionary
        .iter_shared()
        .typed::<String, Variant>()
        .zip(dictionary.iter_shared().typed::<String, Variant>())
        .map(|((mut k1, v1), (k2, v2))| {
            k1.push_str(k2.as_str());
            (k1, (v1, v2))
        })
        .collect();

    assert_eq!(map.len(), 4);

    let mut tens = 0;
    let mut trues = 0;
    let mut foobars = 0;
    let mut nils = 0;

    for v in map.iter().flat_map(|(_, (v1, v2))| [v1, v2]) {
        match bool::try_from_variant(v) {
            Ok(b) => {
                assert!(b);
                trues += 1;
            }
            _ => match i64::try_from_variant(v) {
                Ok(i) => {
                    assert_eq!(i, 10);
                    tens += 1;
                }
                _ => match String::try_from_variant(v) {
                    Ok(s) => {
                        assert_eq!(s.as_str(), "foobar");
                        foobars += 1;
                    }
                    _ => {
                        assert!(v.is_nil());
                        nils += 1;
                    }
                },
            },
        }
    }

    assert_eq!(tens, 2);
    assert_eq!(trues, 2);
    assert_eq!(foobars, 2);
    assert_eq!(nils, 2);
}

#[itest]
fn dictionary_iter_panics() {
    expect_panic(
        "VarDictionary containing integer keys should not be convertible to a HashSet<String>",
        || {
            let dictionary: VarDictionary = (0..10)
                .zip(0..)
                .map(|(k, v)| (k.to_variant(), v.to_variant()))
                .collect();
            let _set: HashSet<String> = dictionary.keys_shared().typed::<String>().collect();
        },
    );

    expect_panic(
        "VarDictionary containing integer entries should not be convertible to a HashMap<String,String>",
        || {
            let dictionary: VarDictionary = (0..10)
                .zip(0..)
                .map(|(k, v)| (k.to_variant(), v.to_variant()))
                .collect();
            let _set: HashMap<String, String> =
                dictionary.iter_shared().typed::<String, String>().collect();
        },
    );
}

// The below tests erase entries mid-iteration. This is not supported by Godot dictionaries
// however it shouldn't cause unsafety or panicking. Rather the outcome of the iteration is not
// guaranteed. These tests therefore test two main things:
// 1. The dictionary is not corrupted by erasing mid-iteration.
// 2. Our implementation behaves the same as Godot.
//
// #2 may change in the future, so equivalent GDScript code is provided. That way we can
// easily check if a failure is a false negative caused by Godot's behavior changing.

#[itest]
fn dictionary_iter_clear() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };
    let mut dictionary2 = dictionary.clone();

    let mut iter = dictionary.iter_shared();
    iter.next();
    iter.next();
    dictionary2.clear();
    let v: Vec<_> = iter.collect();
    assert!(dictionary.is_empty(), "Dictionary contains {dictionary:?}.");
    assert!(v.is_empty(), "Vec contains {v:?}.");
    /* equivalent GDScript code:
    ```
    var dictionary = {
        "foo": 0,
        "bar": true,
        "baz": "foobar",
        "nil": null,
    }
    var arr = []

    var i = 0
    for key in dictionary:
        var value = dictionary.get(key)
        if i == 1:
            dictionary.clear()
        elif i > 1:
            arr.append([key, value])
        i += 1
    print(dictionary)
    print(arr)
    ```
     */
}

#[itest]
fn dictionary_iter_erase() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
        "nil" => &Variant::nil(),
    };
    let mut dictionary2 = dictionary.clone();

    let mut iter = dictionary.iter_shared();
    iter.next();
    iter.next();
    dictionary2.remove("baz");
    let v: Vec<_> = iter.collect();
    assert_eq!(dictionary.len(), 3);
    assert_eq!(v.len(), 1);
    assert!(v.contains(&("nil".to_variant(), Variant::nil())));
    /* equivalent GDScript code:
    ```
    var dictionary = {
        "foo": 0,
        "bar": true,
        "baz": "foobar",
        "nil": null,
    }
    var arr = []

    var i = 0
    for key in dictionary:
        var value = dictionary.get(key)
        if i == 1:
            dictionary.erase("baz")
        elif i > 1:
            arr.append([key, value])
        i += 1
    print(dictionary)
    print(arr)
    ```
     */
}

#[itest]
fn dictionary_should_format_with_display() {
    let d = VarDictionary::new();
    assert_eq!(format!("{d}"), "{  }");

    let d = vdict! {
        "one" => 1,
        "two" => true,
        "three" => &Variant::nil()
    };
    assert_eq!(format!("{d}"), "{ one: 1, two: true, three: <null> }")
}

#[itest]
#[cfg(since_api = "4.4")]
fn dictionary_element_type() {
    use godot::meta::inspect::ElementType;

    // Test untyped dictionary
    let untyped = VarDictionary::new();
    assert!(
        matches!(untyped.key_element_type(), ElementType::Untyped),
        "expected untyped key for VarDictionary"
    );
    assert!(
        matches!(untyped.value_element_type(), ElementType::Untyped),
        "expected untyped value for VarDictionary"
    );
}

#[itest]
fn dictionary_element_type_runtime() {
    let typed: Dictionary<i64, bool> = Dictionary::new();

    // Don't use #[cfg] as behavior depends on runtime version (whether Godot supports typed dicts or not).
    if GdextBuild::since_api("4.4") {
        // Runtime supports typed dicts: runtime types should match K and V.
        // Includes godot-rust compiled with `api-4-2` or `api-4-3`.
        assert_eq!(
            typed.key_element_type(),
            ElementType::Builtin(VariantType::INT)
        );
        assert_eq!(
            typed.value_element_type(),
            ElementType::Builtin(VariantType::BOOL)
        );
    } else {
        // Pre-4.4 runtime: typed dicts not supported; godot-rust always reports Untyped.
        assert_eq!(typed.key_element_type(), ElementType::Untyped);
        assert_eq!(typed.value_element_type(), ElementType::Untyped);
    }
}

#[itest]
#[cfg(since_api = "4.4")]
fn dictionary_element_type_custom_script() {
    let gdscript = create_gdscript(
        r#"
extends RefCounted
class_name CustomScriptForDictionaries

func variant_variant_dict() -> Dictionary:
    var dict := {}
    dict["key1"] = self
    return dict

func builtin_variant_dict() -> Dictionary[String, Variant]:
    return { "key1": 1, "key2": 2 }

func builtin_class_dict() -> Dictionary[Color, RefCounted]:
    return { Color.RED: RefCounted.new() }

func variant_script_dict() -> Dictionary[Variant, CustomScriptForDictionaries]:
    return {"key": self}
"#,
    );

    let mut object = RefCounted::new_gd();
    object.set_script(&gdscript);

    // Test all 4 ElementType variants in alternating key/value pattern.

    // 1) Dictionary.
    let dict = object
        .call("variant_variant_dict", &[])
        .to::<VarDictionary>();
    assert_match!(dict.key_element_type(), ElementType::Untyped);
    assert_match!(dict.value_element_type(), ElementType::Untyped);

    // 2) Dictionary[String, Variant].
    let dict = object
        .call("builtin_variant_dict", &[])
        .to::<AnyDictionary>(); // typed is not compatible with VarDictionary.
    assert_match!(
        dict.key_element_type(),
        ElementType::Builtin(VariantType::STRING)
    );
    assert_match!(dict.value_element_type(), ElementType::Untyped);

    // 3) Dictionary[Color, RefCounted].
    let dict = object.call("builtin_class_dict", &[]).to::<AnyDictionary>();
    assert_match!(
        dict.key_element_type(),
        ElementType::Builtin(VariantType::COLOR)
    );
    assert_match!(dict.value_element_type(), ElementType::Class(class_name));
    assert_eq!(class_name.to_string(), "RefCounted");

    // 4) Dictionary[Variant, CustomScriptForDictionaries].
    let dict = object
        .call("variant_script_dict", &[])
        .to::<AnyDictionary>();
    assert_match!(dict.key_element_type(), ElementType::Untyped);
    assert_match!(dict.value_element_type(), ElementType::ScriptClass(script));
    let script = script.script().expect("script object should be alive");
    assert_eq!(script, gdscript.upcast());
    assert_eq!(script.get_global_name(), "CustomScriptForDictionaries");
}

#[itest]
fn dictionary_values_shared() {
    let dictionary = vdict! {
        "foo" => 0,
        "bar" => true,
        "baz" => "foobar",
    };

    // Variant doesn't implement Eq + Hash, so we use Vec with linear-search containment checks.
    let values: Vec<Variant> = dictionary.values_shared().collect();
    assert_eq!(values.len(), 3);
    assert!(values.contains(&0.to_variant()));
    assert!(values.contains(&true.to_variant()));
    assert!(values.contains(&"foobar".to_variant()));
}

#[itest]
fn dictionary_values_shared_typed() {
    let dictionary = vdict! { "a" => 1, "b" => 2, "c" => 3 };

    let sum: i64 = dictionary.values_shared().typed::<i64>().sum();
    assert_eq!(sum, 6);
}

// ----------------------------------------------------------------------------------------------------------------------------------------------
// Typed dictionary tests (4.4+)

#[cfg(since_api = "4.4")]
mod typed_dictionary_tests {
    use std::collections::BTreeMap;

    use godot::builtin::{GodotStringExt, array, dict};
    use godot::global::godot_str;
    use godot::meta;
    use godot::obj::NewAlloc;
    use godot::register::GodotClass;

    use super::*;

    #[itest]
    fn dictionary_typed() {
        // No type annotation needed with `=` prefix.
        let dict = idict! {
            "key1" => 10,
            "key2" => 20,
        };

        assert_eq!(dict.len(), 2);
        assert_eq!(dict.get("key1"), Some(10));
        assert_eq!(dict.get("key2"), Some(20));
        assert_eq!(dict.get("key3"), None);

        assert_match!(
            dict.key_element_type(),
            ElementType::Builtin(VariantType::STRING)
        );
        assert_match!(
            dict.value_element_type(),
            ElementType::Builtin(VariantType::INT)
        );

        assert_eq!(dict.at("key1"), 10);

        let mut dict = dict;
        assert_eq!(dict.remove("key1"), Some(10));
        assert_eq!(dict.get("key1"), None);
        assert_eq!(dict.len(), 1);
    }

    #[itest]
    fn dictionary_typed_empty() {
        let d: Dictionary<GString, i64> = dict! {};
        assert_eq!(d.len(), 0);
        assert!(d.is_empty());
    }

    #[itest]
    fn dictionary_typed_half() {
        // "Half-typed" with heterogeneous values.
        let d: Dictionary<GString, Variant> = dict! {
            "str" => "Hello",
            "num" => 23,
        };

        assert_eq!(d.len(), 2);
        assert_eq!(d.get("str"), Some("Hello".to_variant()));
        assert_eq!(d.get("num"), Some(23.to_variant()));
    }

    #[itest]
    fn dictionary_typed_kv_array() {
        let dict: Dictionary<GString, i32> = dict! {
            "key1" => 10,
            "key2" => 20,
        };

        assert_eq!(dict.keys_array(), array!["key1", "key2"]);
        assert_eq!(
            dict.keys_array().element_type(),
            ElementType::Builtin(VariantType::STRING)
        );
        assert_eq!(dict.values_array(), array![10, 20]);
        assert_eq!(
            dict.values_array().element_type(),
            ElementType::Builtin(VariantType::INT)
        );
    }

    #[itest]
    fn dictionary_typed_iter() {
        // Note: Godot dictionaries are ordered.
        let dict: Dictionary<GString, i32> = dict! { "key1" => 10, "key2" => 20 };

        let all_keys: Vec<_> = dict.keys_shared().collect();
        assert_eq!(&all_keys, &["key1", "key2"]);

        let all_values: Vec<_> = dict.values_shared().collect();
        assert_eq!(&all_values, &[10, 20]);

        let all_pairs: Vec<_> = dict.iter_shared().collect();
        assert_eq!(&all_pairs, &[("key1".into(), 10), ("key2".into(), 20)]);
    }

    #[itest]
    fn dictionary_typed_iter_for_loop() {
        let dict = idict! { "key1" => 10, "key2" => 20, "key3" => 30 };

        // Dictionaries are ordered in Godot, so appending is deterministic.
        let mut keys = GString::new();
        for key in dict.keys_shared() {
            keys = godot_str!("{keys}{key},");
        }
        assert_eq!(keys, "key1,key2,key3,");

        let mut values = GString::new();
        for value in dict.values_shared() {
            values = godot_str!("{values}{value},");
        }
        assert_eq!(values, "10,20,30,");

        let mut pairs = GString::new();
        for (key, value) in dict.iter_shared() {
            pairs = godot_str!("{pairs}{key}:{value},");
        }
        assert_eq!(pairs, "key1:10,key2:20,key3:30,");
    }

    #[itest]
    fn dictionary_typed_duplicate() {
        let dict = Dictionary::<GString, i64>::new();

        let shallow = dict.duplicate_shallow();
        assert_eq!(shallow.key_element_type(), dict.key_element_type());
        assert_eq!(shallow.value_element_type(), dict.value_element_type());

        let deep = dict.duplicate_deep();
        assert_eq!(deep.key_element_type(), dict.key_element_type());
        assert_eq!(deep.value_element_type(), dict.value_element_type());
    }

    #[itest]
    fn dictionary_typed_modify() {
        let mut bool_dict = idict! { "key1" => true, "key2" => false };

        map_in_place(&mut bool_dict, &GString::from("key1"), |v| !*v);
        assert!(!bool_dict.at("key1"));
        assert!(!bool_dict.at("key2"));

        let mut name_dict: Dictionary<i32, GString> = Dictionary::new();
        name_dict.set(1, "hello");
        name_dict.set(2, "world");

        map_in_place(&mut name_dict, &1, |v| godot_str!("{v}_modified"));
        assert_eq!(name_dict.at(1), "hello_modified");
        assert_eq!(name_dict.at(2), "world");
    }

    /// Generic function operating on `Dictionary<K, V>` through the typed API.
    pub fn map_in_place<K: Element, V: Element>(
        dict: &mut Dictionary<K, V>,
        key: &K,
        value_map: impl FnOnce(&V) -> V,
    ) {
        if let Some(value) = dict.get(meta::ref_to_arg(key)) {
            let new_value = value_map(&value);
            dict.set(meta::ref_to_arg(key), meta::owned_into_arg(new_value));
        }
    }

    #[itest]
    fn dictionary_map_conversion() {
        let dict = idict! { "one" => 1i16, "twelve" => 12i16 };
        let hashmap = HashMap::from([("one".to_gstring(), 1), ("twelve".to_gstring(), 12)]);
        let btreemap = BTreeMap::from([("one".to_gstring(), 1), ("twelve".to_gstring(), 12)]);

        assert_eq!(HashMap::from_godot(dict.clone()), hashmap);
        assert_eq!(hashmap.to_godot(), dict);
        assert_eq!(BTreeMap::from_godot(dict.clone()), btreemap);
        assert_eq!(btreemap.to_godot(), dict);
    }

    // ------------------------------------------------------------------------------------------------------------------------------------------
    // Export tests

    #[derive(GodotClass)]
    #[class(init, base=Node)]
    struct ExportTypedDictionary {
        #[export]
        dict_int_string: Dictionary<i32, GString>,
    }

    // Verifies that an exported Dictionary<K, V> is registered as typed in Godot.
    // Regression test for https://github.com/godot-rust/gdext/pull/1536.
    #[itest]
    fn dictionary_typed_export() {
        let obj = ExportTypedDictionary::new_alloc();

        // Retrieve the dictionary through the Godot property system (like editor would).
        let dict_variant = obj.get("dict_int_string");
        let dict = dict_variant.to::<AnyDictionary>();

        // The dictionary should be registered as typed with Godot.
        assert_eq!(
            dict.key_element_type(),
            ElementType::Builtin(VariantType::INT),
            "exported Dictionary<i32, GString> should have key type INT"
        );
        assert_eq!(
            dict.value_element_type(),
            ElementType::Builtin(VariantType::STRING),
            "exported Dictionary<i32, GString> should have value type STRING"
        );

        obj.free();
    }
}

#[itest]
fn dictionary_try_to_hashmap_error() {
    let variant = idict! { 256i64 => 256i64 }.to_variant();

    let result = variant.try_to::<HashMap<u8, i64>>();
    assert!(result.is_err()); // no panic.
}

#[itest]
fn dictionary_try_to_btreemap_error() {
    let variant = idict! { 256i64 => 256i64 }.to_variant();

    let result = variant.try_to::<BTreeMap<i64, u8>>();
    assert!(result.is_err()); // no panic.
}
