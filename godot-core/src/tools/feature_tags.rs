/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use crate::classes::Os;
use crate::r#gen::virtuals::RefCounted::GString;
use crate::meta::AsArg;
use crate::obj::Singleton;

/// Trait for feature tags for use in [`instance_has_feature`](instance_has_feature).
///
/// For custom feature tags, implement this to a struct.
pub trait FeatureTag {
    /// Consumes this `FeatureTag` to its underlying representation
    /// which [`Os::has_feature`](crate::classes::Os::has_feature) can accept.
    fn tag_identifier(self) -> impl AsArg<GString>;
}

/// Checks if the currently running instance supports the given feature tag.
///
/// This is a wrapper around [`Os::has_feature`](Os::has_feature),
/// intended for better type safety and to prevent mistakes with typos.
///
///
/// For checking against default feature tags, pass in a [`BuiltinFeatureTag`](BuiltinFeatureTag).
///
/// For checking against custom feature tags, create and pass in a struct that implements [`FeatureTag`](FeatureTag).
pub fn instance_has_feature(feature_tag: impl FeatureTag) -> bool {
    Os::singleton().has_feature(feature_tag.tag_identifier())
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// Built-in feature tags for use in [`instance_has_feature`](instance_has_feature).
///
/// For more information on what each feature tag represents, refer to the Godot Documentation on
/// [Feature Tags](https://docs.godotengine.org/en/stable/tutorials/export/feature_tags.html).
pub struct BuiltinFeatureTag<'a> {
    tag: &'a str,
}
impl<'a> FeatureTag for BuiltinFeatureTag<'a> {
    fn tag_identifier(self) -> impl AsArg<GString> {
        self.tag
    }
}

impl<'a> BuiltinFeatureTag<'a> {
    pub const ANDROID: Self = Self::builtin("android");
    pub const BSD: Self = Self::builtin("bsd");
    pub const LINUX: Self = Self::builtin("linux");
    pub const MACOS: Self = Self::builtin("macos");
    pub const IOS: Self = Self::builtin("ios");
    pub const VISIONOS: Self = Self::builtin("visionos");
    pub const WINDOWS: Self = Self::builtin("windows");
    pub const LINUXBSD: Self = Self::builtin("linuxbsd");

    pub const DEBUG: Self = Self::builtin("debug");
    pub const RELEASE: Self = Self::builtin("release");
    pub const EDITOR: Self = Self::builtin("editor");
    pub const EDITOR_HINT: Self = Self::builtin("editor_hint");
    pub const EDITOR_RUNTIME: Self = Self::builtin("editor_runtime");
    pub const TEMPLATE: Self = Self::builtin("template");

    pub const DOUBLE: Self = Self::builtin("double");
    pub const SINGLE: Self = Self::builtin("single");

    pub const BITS_64: Self = Self::builtin("64");
    pub const BITS_32: Self = Self::builtin("32");

    pub const X86_64: Self = Self::builtin("x86_64");
    pub const X86_32: Self = Self::builtin("x86_32");
    pub const X86: Self = Self::builtin("x86");

    pub const ARM64: Self = Self::builtin("arm64");
    pub const ARM32: Self = Self::builtin("arm32");
    pub const ARM: Self = Self::builtin("arm");

    pub const RV64: Self = Self::builtin("rv64");
    pub const RISCV: Self = Self::builtin("riscv");

    pub const PPC64: Self = Self::builtin("ppc64");
    pub const PPC32: Self = Self::builtin("ppc32");
    pub const PPC: Self = Self::builtin("ppc");

    pub const WASM64: Self = Self::builtin("wasm64");
    pub const WASM32: Self = Self::builtin("wasm32");
    pub const WASM: Self = Self::builtin("wasm");

    pub const MOBILE: Self = Self::builtin("mobile");
    pub const PC: Self = Self::builtin("pc");
    pub const WEB: Self = Self::builtin("web");

    pub const NOTHREADS: Self = Self::builtin("nothreads");
    pub const THREADS: Self = Self::builtin("threads");

    pub const WEB_ANDROID: Self = Self::builtin("web_android");
    pub const WEB_IOS: Self = Self::builtin("web_ios");
    pub const WEB_LINUXBSD: Self = Self::builtin("web_linuxbsd");
    pub const WEB_MACOS: Self = Self::builtin("web_macos");
    pub const WEB_WINDOWS: Self = Self::builtin("web_windows");

    pub const ETC: Self = Self::builtin("etc");
    pub const ETC2: Self = Self::builtin("etc2");
    pub const S3TC: Self = Self::builtin("s3tc");

    pub const MOVIE: Self = Self::builtin("movie");
    pub const SHADER_BAKER: Self = Self::builtin("shader_baker");
    pub const DEDICATED_SERVER: Self = Self::builtin("dedicated_server");

    const fn builtin(tag: &'static str) -> Self {
        Self { tag }
    }
}

impl<'a> TryFrom<&'a str> for BuiltinFeatureTag<'a> {
    type Error = ();
    fn try_from(value: &'a str) -> Result<Self, Self::Error> {
        match value {
            "android" => Ok(Self::ANDROID),
            "bsd" => Ok(Self::BSD),
            "linux" => Ok(Self::LINUX),
            "macos" => Ok(Self::MACOS),
            "ios" => Ok(Self::IOS),
            "visionos" => Ok(Self::VISIONOS),
            "windows" => Ok(Self::WINDOWS),
            "linuxbsd" => Ok(Self::LINUXBSD),
            "debug" => Ok(Self::DEBUG),
            "release" => Ok(Self::RELEASE),
            "editor" => Ok(Self::EDITOR),
            "editor_hint" => Ok(Self::EDITOR_HINT),
            "editor_runtime" => Ok(Self::EDITOR_RUNTIME),
            "template" => Ok(Self::TEMPLATE),
            "double" => Ok(Self::DOUBLE),
            "single" => Ok(Self::SINGLE),
            "64" => Ok(Self::BITS_64),
            "32" => Ok(Self::BITS_32),
            "x86_64" => Ok(Self::X86_64),
            "x86_32" => Ok(Self::X86_32),
            "x86" => Ok(Self::X86),
            "arm64" => Ok(Self::ARM64),
            "arm32" => Ok(Self::ARM32),
            "arm" => Ok(Self::ARM),
            "rv64" => Ok(Self::RV64),
            "riscv" => Ok(Self::RISCV),
            "ppc64" => Ok(Self::PPC64),
            "ppc32" => Ok(Self::PPC32),
            "ppc" => Ok(Self::PPC),
            "wasm64" => Ok(Self::WASM64),
            "wasm32" => Ok(Self::WASM32),
            "wasm" => Ok(Self::WASM),
            "mobile" => Ok(Self::MOBILE),
            "pc" => Ok(Self::PC),
            "web" => Ok(Self::WEB),
            "nothreads" => Ok(Self::NOTHREADS),
            "threads" => Ok(Self::THREADS),
            "web_android" => Ok(Self::WEB_ANDROID),
            "web_ios" => Ok(Self::WEB_IOS),
            "web_linuxbsd" => Ok(Self::WEB_LINUXBSD),
            "web_macos" => Ok(Self::WEB_MACOS),
            "web_windows" => Ok(Self::WINDOWS),
            "etc" => Ok(Self::ETC),
            "etc2" => Ok(Self::ETC2),
            "s3tc" => Ok(Self::S3TC),
            "movie" => Ok(Self::MOVIE),
            "shader_baker" => Ok(Self::SHADER_BAKER),
            "dedicated_server" => Ok(Self::DEDICATED_SERVER),
            _ => Err(()),
        }
    }
}

impl<'a> From<BuiltinFeatureTag<'a>> for &'a str {
    fn from(value: BuiltinFeatureTag<'a>) -> Self {
        value.tag
    }
}
