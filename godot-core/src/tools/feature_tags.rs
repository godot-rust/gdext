/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
use crate::classes::Os;
use crate::obj::Singleton;

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
/// Used to check if the given feature is active on the current instance.
///
/// Call [`Self::is_active`](FeatureTag::is_active) to do so.
///
/// All known built-in feature tags are provided as associated constants.
///  
/// For more information on what each built-in feature tag represents, refer to the Godot Documentation on
/// [Feature Tags](https://docs.godotengine.org/en/stable/tutorials/export/feature_tags.html).
/// Note that while this documentation page cover most tags, it does not list all tags exhaustively.
///
/// For custom feature tags, or built-in feature tags not yet provided as an associated constant,
/// use [`Self::custom`](FeatureTag::custom) to create a custom feature tag.
///
/// # Examples
///
/// ```no_run
/// use godot::tools::FeatureTag;
///
/// if FeatureTag::PC.is_active() {
///     // The `pc` tag is active on this instance
/// }
/// if FeatureTag::custom("foo").is_active() {
///     // The `foo` tag is active on this instance
/// }
/// ```
pub struct FeatureTag<'a>(&'a str);

impl<'a> FeatureTag<'a> {
    // Operating systems
    /// `android` tag.
    pub const ANDROID: Self = Self("android");
    /// `bsd` tag.
    pub const BSD: Self = Self("bsd");
    /// `freebsd` tag.
    pub const FREEBSD: Self = Self("freebsd");
    /// `netbsd` tag.
    pub const NETBSD: Self = Self("netbsd");
    /// `openbsd` tag.
    pub const OPENBSD: Self = Self("openbsd");
    /// `linux` tag.
    pub const LINUX: Self = Self("linux");
    /// `linuxbsd` tag.
    pub const LINUXBSD: Self = Self("linuxbsd");
    /// `macos` tag.
    pub const MACOS: Self = Self("macos");
    /// `ios` tag.
    pub const IOS: Self = Self("ios");
    /// `visionos` tag.
    pub const VISIONOS: Self = Self("visionos");
    /// `windows` tag.
    pub const WINDOWS: Self = Self("windows");

    // Platform families
    /// `mobile` tag.
    pub const MOBILE: Self = Self("mobile");
    /// `pc` tag.
    pub const PC: Self = Self("pc");
    /// `web` tag.
    pub const WEB: Self = Self("web");

    // Web host operating systems
    /// `web_android` tag.
    pub const WEB_ANDROID: Self = Self("web_android");
    /// `web_ios` tag.
    pub const WEB_IOS: Self = Self("web_ios");
    /// `web_linuxbsd` tag.
    pub const WEB_LINUXBSD: Self = Self("web_linuxbsd");
    /// `web_macos` tag.
    pub const WEB_MACOS: Self = Self("web_macos");
    /// `web_windows` tag.
    pub const WEB_WINDOWS: Self = Self("web_windows");

    // Web extension support
    /// `web_extensions` tag.
    pub const WEB_EXTENSIONS: Self = Self("web_extensions");
    /// `web_noextensions` tag.
    pub const WEB_NOEXTENSIONS: Self = Self("web_noextensions");

    // Build configuration
    /// `debug` tag.
    pub const DEBUG: Self = Self("debug");
    /// `release` tag.
    pub const RELEASE: Self = Self("release");

    // Execution environment
    /// `editor` tag.
    pub const EDITOR: Self = Self("editor");
    /// `editor_hint` tag.
    pub const EDITOR_HINT: Self = Self("editor_hint");
    /// `editor_runtime` tag.
    pub const EDITOR_RUNTIME: Self = Self("editor_runtime");
    /// `embedded_in_editor` tag.
    pub const EMBEDDED_IN_EDITOR: Self = Self("embedded_in_editor");
    /// `template` tag.
    pub const TEMPLATE: Self = Self("template");
    /// `template_debug` tag.
    pub const TEMPLATE_DEBUG: Self = Self("template_debug");
    /// `template_release` tag.
    pub const TEMPLATE_RELEASE: Self = Self("template_release");

    // Floating point precision
    /// `double` tag.
    pub const DOUBLE: Self = Self("double");
    /// `single` tag.
    pub const SINGLE: Self = Self("single");

    // Pointer width
    /// `64` tag.
    pub const BITS_64: Self = Self("64");
    /// `32` tag.
    pub const BITS_32: Self = Self("32");

    // CPU architecture - x86
    /// `x86_64` tag.
    pub const X86_64: Self = Self("x86_64");
    /// `x86_32` tag.
    pub const X86_32: Self = Self("x86_32");
    /// `x86` tag.
    pub const X86: Self = Self("x86");

    // CPU architecture - ARM
    /// `arm64` tag.
    pub const ARM64: Self = Self("arm64");
    /// `arm32` tag.
    pub const ARM32: Self = Self("arm32");
    /// `arm` tag.
    pub const ARM: Self = Self("arm");
    /// `armv7` tag.
    pub const ARMV7: Self = Self("armv7");
    /// `armv7a` tag.
    pub const ARMV7A: Self = Self("armv7a");
    /// `armv7s` tag.
    pub const ARMV7S: Self = Self("armv7s");

    // CPU architecture - RISC-V
    /// `rv64` tag.
    pub const RV64: Self = Self("rv64");
    /// `riscv` tag.
    pub const RISCV: Self = Self("riscv");

    // CPU architecture - PPC
    /// `ppc64` tag.
    pub const PPC64: Self = Self("ppc64");
    /// `ppc32` tag.
    pub const PPC32: Self = Self("ppc32");
    /// `ppc` tag.
    pub const PPC: Self = Self("ppc");

    // CPU architecture - Other
    /// `loongarch64` tag.
    pub const LOONGARCH64: Self = Self("loongarch64");

    // WASM architectures
    /// `wasm64` tag.
    pub const WASM64: Self = Self("wasm64");
    /// `wasm32` tag.
    pub const WASM32: Self = Self("wasm32");
    /// `wasm` tag.
    pub const WASM: Self = Self("wasm");

    // Threading support
    /// `nothreads` tag.
    pub const NOTHREADS: Self = Self("nothreads");
    /// `threads` tag.
    pub const THREADS: Self = Self("threads");

    // Android ABIs
    /// `arm64-v8a` tag.
    pub const ARM64_V8A: Self = Self("arm64-v8a");
    /// `armeabi-v7a` tag.
    pub const ARMEABI_V7A: Self = Self("armeabi-v7a");
    /// `armeabi` tag.
    pub const ARMEABI: Self = Self("armeabi");

    // Apple build targets
    /// `universal` tag.
    pub const UNIVERSAL: Self = Self("universal");
    /// `simulator` tag.
    pub const SIMULATOR: Self = Self("simulator");

    // Texture compression formats
    /// `etc` tag.
    pub const ETC: Self = Self("etc");
    /// `etc2` tag.
    pub const ETC2: Self = Self("etc2");
    /// `s3tc` tag.
    pub const S3TC: Self = Self("s3tc");
    /// `rgtc` tag.
    pub const RGTC: Self = Self("rgtc");
    /// `bptc` tag.
    pub const BPTC: Self = Self("bptc");
    /// `astc` tag.
    pub const ASTC: Self = Self("astc");
    /// `astc_hdr` tag.
    pub const ASTC_HDR: Self = Self("astc_hdr");

    // Export features
    /// `shader_baker` tag.
    pub const SHADER_BAKER: Self = Self("shader_baker");
    /// `dedicated_server` tag.
    pub const DEDICATED_SERVER: Self = Self("dedicated_server");
    /// `dotnet` tag.
    pub const DOTNET: Self = Self("dotnet");

    // Other
    /// `movie` tag.
    pub const MOVIE: Self = Self("movie");
    /// `system_fonts` tag.
    pub const SYSTEM_FONTS: Self = Self("system_fonts");

    /// Checks if this feature tag is active (has the feature) on this current instance.
    ///
    /// This is a wrapper around [`Os::has_feature`](Os::has_feature),
    /// intended for better type safety and to prevent mistakes with typos.
    pub fn is_active(self) -> bool {
        Os::singleton().has_feature(self.0)
    }

    /// Creates a custom `FeatureTag` from the given `tag`.
    ///
    /// This is only necessary for checking against feature tags not provided by `godot-rust`,
    /// such as custom feature tags, and new built-in Godot feature tags
    /// not yet exposed as an associated constant by `godot-rust`.
    pub const fn custom(tag: &'a str) -> Self {
        Self(tag)
    }
}

impl<'a> From<FeatureTag<'a>> for &'a str {
    fn from(value: FeatureTag<'a>) -> Self {
        value.0
    }
}
