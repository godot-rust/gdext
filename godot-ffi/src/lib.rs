/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

//! # Internal crate of [**godot-rust**](https://godot-rust.github.io)
//!
//! Do not depend on this crate directly, instead use the `godot` crate.
//! No SemVer or other guarantees are provided.
//!
//! # Contributor docs
//!
//! Low level bindings to the provided C core API.
//!
//! ## Unsafe handling strategy (Rust 2024)
//!
//! The crate uses a thin unsafe boundary at the FFI layer, with safety delegated to the Godot C API contract.
//! Generated FFI code in `mod r#gen` uses `#[allow(unsafe_op_in_unsafe_fn)]` since the safety of these thin wrappers
//! is entirely tied to Godot's C API guarantees.
//!
//! Hand-written unsafe code follows these patterns:
//! - **Thin delegation functions**: Use `#[allow(unsafe_op_in_unsafe_fn)]` with per-function SAFETY comments
//!   (e.g., `binding/mod.rs` getter functions forward preconditions directly).
//! - **Multi-op functions**: Group operations by their shared invariant with a single SAFETY comment.
//!
//! Common SAFETY comment families (for consistency):
//! - `// SAFETY: Godot FFI pointer valid per C API contract.`
//! - `// SAFETY: Layout-compatible types per #[repr(C)] guarantee.`
//! - `// SAFETY: Pointer valid for callback duration (Godot contract).`
//! - `// SAFETY: Binding initialized; caller upholds preconditions.`
//! - `// SAFETY: Ref-count managed by Godot during ptrcall.`
//! - `// SAFETY: One-time init on main thread; not yet initialized.`
//!
//! All FFI type definitions and interface function pointers are generated from `gdextension_interface.json`.

#![cfg_attr(test, allow(unused))]

// ----------------------------------------------------------------------------------------------------------------------------------------------
// Validations

// More validations in godot crate. #[cfg]s are checked in godot-core.

#[cfg(all(
    any(wasm_nothreads, feature = "experimental-wasm-nothreads"),
    feature = "experimental-threads"
))]
compile_error!(
    "Cannot use `experimental-threads` on a single-threaded Wasm build;\n\
    enable `-C target-feature=+atomics` and `-C link-args=-pthread` (and omit `experimental-wasm-nothreads`)."
);

// ----------------------------------------------------------------------------------------------------------------------------------------------

// Output of generated code. Mimics the file structure, symbols are re-exported.
#[rustfmt::skip]
#[allow(
    non_camel_case_types,
    non_upper_case_globals,
    non_snake_case,
    deref_nullptr,
    clippy::redundant_static_lifetimes,
    unsafe_op_in_unsafe_fn, // FFI delegation, safety delegated to Godot C API contract
)]
pub(crate) mod r#gen {
    include!(concat!(env!("OUT_DIR"), "/mod.rs"));
}

pub mod conv;

mod assertions;
mod atomic_enum;
mod extras;
mod global;
mod godot_ffi;
mod interface_init;
#[cfg(target_os = "linux")]
pub mod linux_reload_workaround;
mod opaque;
mod shard_registry;
mod string_cache;
mod toolbox;
#[cfg(all(
    target_arch = "wasm32",
    target_os = "unknown",
    feature = "experimental-wasm-unknown"
))]
mod wasm_host_alloc;

pub use atomic_enum::*;
// Other
pub use extras::*;
pub use r#gen::central::*;
pub use r#gen::gdextension_interface::*;
// Method tables
pub use r#gen::table_builtins::*;
pub use r#gen::table_builtins_lifecycle::*;
pub use r#gen::table_core_classes::*;
pub use r#gen::table_editor_classes::*;
pub use r#gen::table_scene_classes::*;
pub use r#gen::table_servers_classes::*;
pub use r#gen::table_utilities::*;
pub use global::*;
pub use init_level::*;
pub use string_cache::StringCache;
pub use toolbox::*;
#[cfg(all(
    target_arch = "wasm32",
    target_os = "unknown",
    feature = "experimental-wasm-unknown"
))]
pub use wasm_host_alloc::WasmHostAllocator;

pub use crate::godot_ffi::{ExtVariantType, GodotFfi, PtrcallType};

// ----------------------------------------------------------------------------------------------------------------------------------------------
// API to access Godot via FFI

mod binding;
mod init_level;

pub use binding::*;
use binding::{
    initialize_binding, initialize_builtin_method_table, initialize_class_core_method_table,
    initialize_class_editor_method_table, initialize_class_scene_method_table,
    initialize_class_servers_method_table, runtime_metadata,
};
pub use thread_ids::current_thread_id;
#[cfg(not(wasm_nothreads))]
use thread_ids::main_thread_id_cell;

mod thread_ids {
    use std::thread::{self, ThreadId};

    #[cfg(not(wasm_nothreads))]
    use crate::ManualInitCell;

    #[cfg(not(wasm_nothreads))]
    #[cfg_attr(not(target_family = "wasm"), inline(always))]
    #[cfg_attr(target_family = "wasm", inline(never))]
    pub(super) fn main_thread_id_cell() -> &'static ManualInitCell<ThreadId> {
        static MAIN_THREAD_ID: ManualInitCell<ThreadId> = ManualInitCell::new();
        &MAIN_THREAD_ID
    }

    // Cache thread ID for perf reasons, comparison:
    // * direct, Arc refcount      -- thread::current().id()                                               2.250 ns/call
    // * lazy (this one)           -- thread_local! { static X: ThreadId = thread::current().id(); })      0.246 ns/call
    // * const + access-site check -- thread_local! { static X: Cell<Option<ThreadId>> = const {None} })   0.185 ns/call
    //
    // The const one is only faster in executables (local-exec TLS). In a cdylib, both variants go through a `__tls_get_addr` call that dominates,
    // so const-init would just add manual init code for no measurable gain. See also https://github.com/rust-lang/rust/issues/147194.
    thread_local! {
        static CURRENT_THREAD_ID: ThreadId = thread::current().id();
    }

    // On Wasm, avoid inlining TLS access across crates so `CURRENT_THREAD_ID` stays internal to each side module.
    #[cfg_attr(not(target_family = "wasm"), inline(always))] // Ensure no overhead -> only thread-local load.
    #[cfg_attr(target_family = "wasm", inline(never))]
    pub fn current_thread_id() -> ThreadId {
        CURRENT_THREAD_ID.with(|id| *id)
    }
}

// ----------------------------------------------------------------------------------------------------------------------------------------------
// Deferred editor messages

/// Startup diagnostics, deferred until the editor UI is ready. Lives for the whole process, thus not reset by [`deinitialize`].
static STARTUP_MESSAGES: Global<StartupMessages> = Global::default();

/// State behind [`STARTUP_MESSAGES`], all fields under the same lock.
#[derive(Default)]
struct StartupMessages {
    /// Messages collected so far. Drained by [`print_deferred_startup_messages`].
    deferred: Vec<StartupMessage>,

    /// Set after the first flush. From then on, new messages are printed directly instead of queued, so late ones are not silently dropped.
    flushed: bool,

    /// Set once a fatal message is collected (see `defer_startup_fatal!`); consumed by [`take_startup_fatal`] at the terminal init point.
    has_fatal: bool,

    /// Message keys already emitted via the `once`/`once_per` flags, so each is shown only once. Keys are namespaced per level (`w`/`e`/`f`),
    /// with `:` for an explicit ID and `@` for an implicit call site, to avoid collisions. `once_per` appends `#` and the runtime key.
    once_emitted: std::collections::HashSet<std::borrow::Cow<'static, str>>,
}

/// A message to be displayed in the Godot editor once UI is ready.
struct StartupMessage {
    message: std::ffi::CString,
    function: std::ffi::CString,
    file: std::ffi::CString,
    line: i32,
    level: StartupMessageLevel,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StartupMessageLevel {
    /// Warning, suppressible via `GDRUST_SUPPRESSED_WARNINGS` if it carries an ID.
    Warn,
    /// Error that cannot be suppressed.
    Error,
    /// Like `Error`, but also marks the process for termination at the terminal init point (unless in the editor).
    Fatal,
}

// ----------------------------------------------------------------------------------------------------------------------------------------------

pub struct GdextRuntimeMetadata {
    version_string: String,
    version_triple: (u8, u8, u8),
    supports_deprecated_apis: bool,
}

impl GdextRuntimeMetadata {
    pub fn load(version: GDExtensionGodotVersion, supports_deprecated_apis: bool) -> Self {
        // SAFETY: GDExtensionGodotVersion always contains valid string.
        let version_string = unsafe { read_version_string(version.string) };

        let version_triple = (
            version.major as u8,
            version.minor as u8,
            version.patch as u8,
        );

        Self {
            version_string,
            version_triple,
            supports_deprecated_apis,
        }
    }

    pub fn version_string(&self) -> &str {
        &self.version_string
    }

    pub fn version_triple(&self) -> (u8, u8, u8) {
        self.version_triple
    }

    pub fn supports_deprecated_apis(&self) -> bool {
        self.supports_deprecated_apis
    }
}

/// Initializes the library.
///
/// # Safety
///
/// - The `get_proc_address` pointer must be a function pointer of type [`GDExtensionInterfaceGetProcAddress`] (valid for Godot 4.1+).
/// - The `library` pointer must be the pointer given by Godot at initialisation.
/// - This function must not be called from multiple threads.
/// - This function must be called before any use of [`get_library`].
pub unsafe fn initialize(
    get_proc_address: GDExtensionInterfaceGetProcAddress,
    library: GDExtensionClassLibraryPtr,
    config: GdextConfig,
) {
    out!("Initialize godot-rust...");

    out!(
        "Godot version against which godot-rust was compiled: {}",
        GdextBuild::godot_static_version_string()
    );

    // We want to initialize the main thread ID as early as possible.
    //
    // SAFETY: We set the main thread ID exactly once here and never again.
    #[cfg(not(wasm_nothreads))]
    unsafe {
        main_thread_id_cell().set(current_thread_id())
    };

    // Before anything else: if we run into a Godot binary that's compiled differently from gdext, proceeding would be UB -> panic.
    interface_init::ensure_static_runtime_compatibility(get_proc_address);

    let (version, supports_deprecated_apis) = {
        let get_proc_address2 = get_proc_address.expect("get_proc_address unexpectedly null");
        // SAFETY: `ensure_static_runtime_compatibility` succeeded.
        unsafe { interface_init::runtime_version(get_proc_address2) }
    };

    out!("Godot version of GDExtension API at runtime: {:?}", version);

    // SAFETY: `ensure_static_runtime_compatibility` succeeded.
    let interface = unsafe { interface_init::load_interface(get_proc_address) };
    out!("Loaded interface.");

    // SAFETY: The interface was successfully loaded from Godot, so we should be able to load the builtin lifecycle table.
    let global_method_table = unsafe { BuiltinLifecycleTable::load(&interface) };
    out!("Loaded global method table.");

    let mut string_names = StringCache::new(&interface, &global_method_table);

    // SAFETY: The interface was successfully loaded from Godot, so we should be able to load the utility function table.
    let utility_function_table =
        unsafe { UtilityFunctionTable::load(&interface, &mut string_names) };
    out!("Loaded utility function table.");

    let runtime_metadata = GdextRuntimeMetadata::load(version, supports_deprecated_apis);

    let builtin_method_table = {
        #[cfg(feature = "codegen-lazy-fptrs")]
        {
            None // loaded later
        }
        #[cfg(not(feature = "codegen-lazy-fptrs"))]
        {
            // SAFETY: The interface was successfully loaded from Godot, so we should be able to load the builtin function table.
            let table = unsafe { BuiltinMethodTable::load(&interface, &mut string_names) };
            out!("Loaded builtin method table.");
            Some(table)
        }
    };

    drop(string_names);

    // SAFETY: This function is only called at initialization and not from multiple threads.
    unsafe {
        initialize_binding(GodotBinding::new(
            interface,
            get_proc_address,
            library,
            global_method_table,
            utility_function_table,
            runtime_metadata,
            config,
        ))
    }

    if let Some(table) = builtin_method_table {
        // SAFETY: We initialized the bindings above and haven't called this function before.
        unsafe { initialize_builtin_method_table(table) }
    }

    out!("Assigned binding.");

    // Lazy case: load afterward because table's internal StringCache stores &'static references to the interface.
    #[cfg(feature = "codegen-lazy-fptrs")]
    {
        // SAFETY: The interface was successfully loaded from Godot, so we should be able to load the builtin function table.
        let table = unsafe { BuiltinMethodTable::load() };

        unsafe { initialize_builtin_method_table(table) }

        out!("Loaded builtin method table (lazily).");
    }

    print_preamble(version);
}

/// Deinitializes the library.
///
/// Does not perform much logic, mostly used for consistency:
/// - Ensure that the binding is not accessed after it has been deinitialized.
/// - Allow re-initialization for hot-reloading on Linux.
///
/// # Safety
/// See [`initialize`].
pub unsafe fn deinitialize() {
    // SAFETY: unique caller, from main thread.
    unsafe { deinitialize_binding() };

    // MACOS-PARTIAL-RELOAD: Clear the main thread ID to allow re-initialization during hot reload.
    #[cfg(not(wasm_nothreads))]
    {
        let main_thread_id = main_thread_id_cell();
        if main_thread_id.is_initialized() {
            // SAFETY: initialized + unique caller.
            unsafe { main_thread_id.clear() };
        }
    }

    // TODO: reset process-lifetime startup statics here. Hot-reload on Linux/macOS re-enters initialize() in the same process, but
    // STARTUP_MESSAGES_FLUSHED, ONCE_EMITTED_MESSAGES, IS_EDITOR_HINT and IS_EDITOR_BINARY survive, so `once` messages never fire again
    // and the editor-state getters report the previous session until re-populated.
}

fn safeguards_level_string() -> &'static str {
    if cfg!(safeguards_strict) {
        "strict"
    } else if cfg!(safeguards_balanced) {
        "balanced"
    } else {
        "disengaged"
    }
}

/// Internal function to collect a message for deferred display in Godot editor UI. Called by macros.
///
/// Returns whether the message was accepted, i.e. neither suppressed nor already emitted under its `once` key.
#[doc(hidden)]
pub fn collect_startup_message(
    mut message: String,
    level: StartupMessageLevel,
    file: &str,
    line: u32,
    module_path: &str,
    id: Option<&'static str>,
    // Dedup key: `site_id` identifies the message (explicit ID or call site), the optional `per_id` narrows it to one occurrence per runtime
    // value, e.g. per class.
    once: Option<(&'static str, Option<&dyn std::fmt::Display>)>,
) -> bool {
    // Check if this warning should be suppressed (only warnings can be suppressed, not errors).
    if let (StartupMessageLevel::Warn, Some(id)) = (level, id) {
        if is_message_suppressed(id) {
            return false;
        } else {
            message = format!(
                "{message}\n(Suppress this warning with env-var `GDRUST_SUPPRESSED_WARNINGS={id},...`)",
            );
        }
    }

    let msg = StartupMessage {
        message: std::ffi::CString::new(message).expect("message contains null byte"),
        function: std::ffi::CString::new(module_path).expect("module_path contains null byte"),
        file: std::ffi::CString::new(file).expect("file contains null byte"),
        line: line as i32,
        level,
    };

    // Flushed-check and push must not be interleaved with a flush; the message would stay queued with nothing left to deliver it.
    let mut state = STARTUP_MESSAGES.lock();

    if msg.level == StartupMessageLevel::Fatal {
        state.has_fatal = true;
    }

    // After the suppression check above, so a suppressed warning does not consume the once-slot.
    if let Some((site_id, per_id)) = once {
        let key = match per_id {
            Some(per_id) => std::borrow::Cow::Owned(format!("{site_id}#{per_id}")),
            None => std::borrow::Cow::Borrowed(site_id),
        };

        if !state.once_emitted.insert(key) {
            return false;
        }
    }

    if state.flushed {
        drop(state);
        print_message(&msg);
    } else {
        state.deferred.push(msg);
    }

    true
}

/// Print a single message to the editor UI via the FFI interface.
fn print_message(msg: &StartupMessage) {
    let print_fn = match msg.level {
        StartupMessageLevel::Warn => interface_fn!(print_warning),
        StartupMessageLevel::Error | StartupMessageLevel::Fatal => interface_fn!(print_error),
    };

    // SAFETY: The binding has been initialized, so we can use interface functions.
    unsafe {
        print_fn(
            msg.message.as_ptr(),
            msg.function.as_ptr(),
            msg.file.as_ptr(),
            msg.line,
            conv::SYS_TRUE, // Notify editor.
        );
    }
}

/// Check if a message ID is suppressed via the `GDRUST_SUPPRESSED_WARNINGS` environment variable.
fn is_message_suppressed(id: &str) -> bool {
    if let Ok(suppressed_warnings) = std::env::var("GDRUST_SUPPRESSED_WARNINGS") {
        suppressed_warnings
            .split(',')
            .any(|suppressed_id| suppressed_id.trim() == id)
    } else {
        false
    }
}

/// Whether a fatal startup message has been collected (see `defer_startup_fatal!`), clearing the flag.
///
/// Clearing keeps a hot reload from re-evaluating fatals of a previous load (if library is not fully unloaded).
pub fn take_startup_fatal() -> bool {
    std::mem::take(&mut STARTUP_MESSAGES.lock().has_fatal)
}

/// Flush all deferred messages to the Godot editor. Called during `MainLoop` initialization, when editor UI is ready.
///
/// After this returns, [`collect_startup_message`] switches to direct printing so late-firing sites
/// (property accessors, `_ready` callbacks, etc.) are not silently dropped.
pub fn print_deferred_startup_messages() {
    let mut state = STARTUP_MESSAGES.lock();

    for msg in state.deferred.iter() {
        print_message(msg);
    }
    state.deferred.clear();

    // Only after draining: a collector racing with us then either got flushed above, or prints directly.
    state.flushed = true;
}

fn print_preamble(version: GDExtensionGodotVersion) {
    // Check if `--quiet` or `--no-header` flag is present in Godot's command line arguments, before `--` separator that separates Godot from application args.
    let is_quiet = std::env::args()
        .take_while(|arg| arg != "--")
        .any(|arg| arg == "--quiet" || arg == "--no-header");

    if is_quiet {
        return;
    }

    // SAFETY: GDExtensionGodotVersion always contains valid string.
    let runtime_version = unsafe { read_version_string(version.string) };

    let api_version: &'static str = GdextBuild::godot_static_version_string();
    let safeguards_level = safeguards_level_string();
    println!(
        "Initialize godot-rust (API {api_version}, runtime {runtime_version}, safeguards {safeguards_level})"
    );
}

/// # Safety
///
/// - Must be called from the main thread.
/// - The interface must have been initialized with [`initialize`] before calling this function.
/// - Must only be called once for each `api_level`.
#[inline]
pub unsafe fn load_class_method_table(api_level: InitLevel) {
    out!("Load class method table for level '{:?}'...", api_level);
    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    let begin = std::time::Instant::now();

    #[cfg(not(feature = "codegen-lazy-fptrs"))]
    // SAFETY: The interface has been initialized.
    let interface = unsafe { get_interface() };

    #[cfg(not(feature = "codegen-lazy-fptrs"))]
    // SAFETY: The interface has been initialized.
    let mut string_names = StringCache::new(interface, unsafe { builtin_lifecycle_api() });

    let (class_count, method_count);
    match api_level {
        InitLevel::Core => {
            // SAFETY: The interface has been initialized and this function hasn't been called before.
            unsafe {
                #[cfg(feature = "codegen-lazy-fptrs")]
                initialize_class_core_method_table(ClassCoreMethodTable::load());
                #[cfg(not(feature = "codegen-lazy-fptrs"))]
                initialize_class_core_method_table(ClassCoreMethodTable::load(
                    interface,
                    &mut string_names,
                ));
            }
            class_count = ClassCoreMethodTable::CLASS_COUNT;
            method_count = ClassCoreMethodTable::METHOD_COUNT;
        }
        InitLevel::Servers => {
            // SAFETY: The interface has been initialized and this function hasn't been called before.
            unsafe {
                #[cfg(feature = "codegen-lazy-fptrs")]
                initialize_class_servers_method_table(ClassServersMethodTable::load());
                #[cfg(not(feature = "codegen-lazy-fptrs"))]
                initialize_class_servers_method_table(ClassServersMethodTable::load(
                    interface,
                    &mut string_names,
                ));
            }
            class_count = ClassServersMethodTable::CLASS_COUNT;
            method_count = ClassServersMethodTable::METHOD_COUNT;
        }
        InitLevel::Scene => {
            // SAFETY: The interface has been initialized and this function hasn't been called before.
            unsafe {
                #[cfg(feature = "codegen-lazy-fptrs")]
                initialize_class_scene_method_table(ClassSceneMethodTable::load());
                #[cfg(not(feature = "codegen-lazy-fptrs"))]
                initialize_class_scene_method_table(ClassSceneMethodTable::load(
                    interface,
                    &mut string_names,
                ));
            }
            class_count = ClassSceneMethodTable::CLASS_COUNT;
            method_count = ClassSceneMethodTable::METHOD_COUNT;

            // Check if we need to warn about deprecated APIs.
            // SAFETY: The binding has been initialized, so we can access runtime metadata.
            let supports_deprecated_apis = unsafe { runtime_metadata() }.supports_deprecated_apis();
            if !supports_deprecated_apis {
                defer_startup_warn!(
                    id: "GodotWithoutDeprecated",
                    "Your Godot version has disabled deprecated APIs (compiled with `deprecated=no`).\n\
                    This is generally a bad idea, as Godot can no longer run extensions compiled with older\n\
                    versions (e.g. from the asset store). Furthermore, godot-rust does not officially support\n\
                    non-standard builds and can break unexpectedly. This warning may become a hard error.\n\
                    To fix this, use an official stable release, or compile the engine with `deprecated=yes`."
                );
            }
        }
        InitLevel::Editor => {
            // SAFETY: The interface has been initialized and this function hasn't been called before.
            unsafe {
                #[cfg(feature = "codegen-lazy-fptrs")]
                initialize_class_editor_method_table(ClassEditorMethodTable::load());
                #[cfg(not(feature = "codegen-lazy-fptrs"))]
                initialize_class_editor_method_table(ClassEditorMethodTable::load(
                    interface,
                    &mut string_names,
                ));
            }
            class_count = ClassEditorMethodTable::CLASS_COUNT;
            method_count = ClassEditorMethodTable::METHOD_COUNT;

            // Note: Deprecated API warning will be emitted at MainLoop init (Godot 4.5+).
        }
    }

    #[cfg(not(all(target_arch = "wasm32", target_os = "unknown")))]
    {
        let _elapsed = std::time::Instant::now() - begin;
        out!(
            "{:?} level: loaded {} classes and {} methods in {}s.",
            api_level,
            class_count,
            method_count,
            _elapsed.as_secs_f64()
        );
    }
    #[cfg(all(target_arch = "wasm32", target_os = "unknown"))]
    {
        let _ = (class_count, method_count);
        out!(
            "{:?} level: loaded {} classes and {} methods.",
            api_level,
            class_count,
            method_count
        );
    }
}

/// # Safety
///
/// - Must be accessed from the main thread.
/// - The interface must have been initialized.
/// - The `Scene` api level must have been initialized.
/// - `os_class_sname` must be a valid `StringName` pointer.
/// - `tag_string` must be a valid type pointer of a `String` instance.
#[inline]
pub unsafe fn godot_has_feature(
    os_class_sname: GDExtensionConstStringNamePtr,
    tag_string: GDExtensionConstTypePtr,
) -> bool {
    // Issue a raw C call to OS.has_feature(tag_string).

    // SAFETY: Called from main thread, interface has been initialized, and the scene api has been initialized.
    let method_bind = unsafe { class_core_api() }.os__has_feature();

    // SAFETY: Called from main thread, and interface has been initialized.
    let interface = unsafe { get_interface() };
    let get_singleton = interface.global_get_singleton;
    let class_ptrcall = interface.object_method_bind_ptrcall;

    // SAFETY: Interface has been initialized, and `Scene` has been initialized, so `get_singleton` can be called. `os_class_sname` is a valid
    // `StringName` pointer.
    let object_ptr = unsafe { get_singleton(os_class_sname) };
    let mut return_ptr = false;
    let type_ptrs = [tag_string];

    // SAFETY: We are properly passing arguments to make a ptrcall.
    unsafe {
        class_ptrcall(
            method_bind.0,
            object_ptr,
            type_ptrs.as_ptr(),
            return_ptr.sys_mut(),
        )
    }

    return_ptr
}

/// Get the [`ThreadId`](std::thread::ThreadId) of the main thread.
///
/// # Panics
/// - If it is called before the engine bindings have been initialized.
#[cfg(not(wasm_nothreads))]
#[cfg_attr(not(target_family = "wasm"), inline(always))] // Called on every FFI call through is_main_thread(). The assert's panic path stays outlined.
#[cfg_attr(target_family = "wasm", inline(never))]
pub fn main_thread_id() -> std::thread::ThreadId {
    let main_thread_id = main_thread_id_cell();
    assert!(
        main_thread_id.is_initialized(),
        "Godot engine not available; make sure you are not calling it from unit/doc tests"
    );

    // SAFETY: We initialized the cell during library initialization, before any other code is executed.
    let thread_id = unsafe { main_thread_id.get_unchecked() };

    *thread_id
}

/// Check if the current thread is the main thread.
///
/// # Panics
/// - If it is called before the engine bindings have been initialized.
#[inline(always)] // Trivial forwarder, cheap to inline at call-site.
pub fn is_main_thread() -> bool {
    #[cfg(not(wasm_nothreads))]
    {
        current_thread_id() == main_thread_id()
    }

    #[cfg(wasm_nothreads)]
    {
        true
    }
}

atomic_enum! {
    /// Tri-state boolean for flags that are cached during library initialization and thus may not be known yet.
    ///
    /// `Unknown` distinguishes "not yet populated" from a known `False`/`True`. Used to back the editor-hint and editor-binary
    /// flags below; the semantics of `True`/`False` depend on the respective getter.
    #[derive(Copy, Clone, Eq, PartialEq, Debug)]
    pub enum TriBool {
        /// Not yet populated -- the default.
        Unknown = 0,
        False = 1,
        True = 2,
    }
}

impl TriBool {
    fn from_bool(value: bool) -> Self {
        if value { TriBool::True } else { TriBool::False }
    }

    fn to_option(self) -> Option<bool> {
        match self {
            TriBool::Unknown => None,
            TriBool::False => Some(false),
            TriBool::True => Some(true),
        }
    }
}

// Reflects `Engine::is_editor_hint()`: `True` only while the editor UI is shown, `False` in play-mode (even when launched from the editor).
// See `is_editor_hint()`. Populated at `InitLevel::Core` (Godot 4.4+) or `InitLevel::Scene` (Godot < 4.4, Engine singleton not available earlier).
static IS_EDITOR_HINT: AtomicEnum<TriBool> = AtomicEnum::default();

// Reflects `OS::has_feature("editor")`: `True` for editor builds (including play-mode launched from the editor), `False` for export templates.
// See `is_editor_binary()`. Populated at `InitLevel::Core` (Godot 4.4+) or `InitLevel::Scene` (Godot < 4.4, OS method table not available earlier).
static IS_EDITOR_BINARY: AtomicEnum<TriBool> = AtomicEnum::default();

/// Caches the current value of `Engine::is_editor_hint`, populated during library initialization.
///
/// - Godot 4.4+: called at `InitLevel::Core`.
/// - Godot < 4.4: called at `InitLevel::Scene` (Engine singleton not available earlier).
pub fn set_editor_hint(is_editor_hint: bool) {
    IS_EDITOR_HINT.store(TriBool::from_bool(is_editor_hint));
}

/// Returns the cached editor-hint state, or `None` if not yet initialized.
///
/// Returns `None` if called before the level at which the state is populated:
/// - Godot 4.4+: `None` before `InitLevel::Core`.
/// - Godot < 4.4: `None` before `InitLevel::Scene`.
///
/// See also [`is_editor`] for the panicking variant.
pub fn is_editor_or_unknown() -> Option<bool> {
    IS_EDITOR_HINT.load().to_option()
}

/// Returns whether the editor UI is currently shown, mirroring `Engine::is_editor_hint()`.
///
/// This is `false` in play-mode, even when launched from the editor; use [`is_editor_binary`] to detect exported builds instead.
///
/// # Panics
/// If called before the state has been populated. Use [`is_editor_or_unknown`] at call sites that may be reached before initialization
/// is complete.
// Rename to is_editor_hint() or something else to differentiate from is_editor_binary?
pub fn is_editor() -> bool {
    is_editor_or_unknown()
        .expect("editor-hint state not yet known; called before InitLevel::Core (4.4+) or InitLevel::Scene (<4.4)")
}

/// Caches whether the running binary is an editor build, populated during library initialization.
pub fn set_editor_binary(is_editor_binary: bool) {
    IS_EDITOR_BINARY.store(TriBool::from_bool(is_editor_binary));
}

/// Returns whether the running binary is an editor build (as opposed to an exported game), mirroring `OS::has_feature("editor")`.
///
/// Unlike [`is_editor`], this stays `true` during play-mode launched from the editor; it is only `false` for export templates.
///
/// # Panics
/// If called before the state is populated (`InitLevel::Core` on Godot 4.4+, `InitLevel::Scene` on Godot < 4.4).
pub fn is_editor_binary() -> bool {
    IS_EDITOR_BINARY
        .load()
        .to_option()
        .expect("editor-binary state not yet known; called before InitLevel::Core (4.4+) or InitLevel::Scene (<4.4)")
}

/// Assign the current thread id to be the main thread.
///
/// This is required for platforms on which Godot runs the main loop on a different thread than the thread the library was loaded on.
/// Android is one such platform.
///
/// # Safety
///
/// - must only be called after [`initialize`] has been called.
pub unsafe fn discover_main_thread() {
    #[cfg(not(wasm_nothreads))]
    {
        if is_main_thread() {
            // we don't have to do anything if the current thread is already the main thread.
            return;
        }

        let thread_id = current_thread_id();

        // SAFETY: initialize must have already been called before this function is called. By clearing and setting the cell again we can reinitialize it.
        unsafe {
            let main_thread_id = main_thread_id_cell();
            main_thread_id.clear();
            main_thread_id.set(thread_id);
        }
    }
}

/// Construct Godot object.
///
/// "NOTIFICATION_POSTINITIALIZE" must be sent after construction since 4.4.
///
/// # Safety
/// `class_name` is assumed to be valid.
pub unsafe fn classdb_construct_object(
    class_name: GDExtensionConstStringNamePtr,
) -> GDExtensionObjectPtr {
    #[cfg(before_api = "4.4")]
    let f = interface_fn!(classdb_construct_object);

    #[cfg(all(since_api = "4.4", before_api = "4.7"))]
    let f = interface_fn!(classdb_construct_object2);

    #[cfg(since_api = "4.7")]
    let f = interface_fn!(classdb_construct_object3);

    // SAFETY: function pointer is valid since binding is initialized; class_name validity is upheld by caller.
    unsafe { f(class_name) }
}

pub const fn require_send<T: Send>() {}
pub const fn require_send_sync<T: Send + Sync>() {}

// ----------------------------------------------------------------------------------------------------------------------------------------------
// Macros to access low-level function bindings

#[macro_export]
#[doc(hidden)]
macro_rules! builtin_fn {
    ($name:ident $(@1)?) => {
        $crate::builtin_lifecycle_api().$name
    };
}

#[macro_export]
#[doc(hidden)]
macro_rules! builtin_call {
        ($name:ident ( $($args:expr),* $(,)? )) => {
            ($crate::builtin_lifecycle_api().$name)( $($args),* )
        };
    }

#[macro_export]
#[doc(hidden)]
macro_rules! interface_fn {
    ($name:ident) => {{
        // SAFETY: caller ensures that the interface is initialized.
        unsafe { $crate::get_interface().$name }
    }};
}

// ----------------------------------------------------------------------------------------------------------------------------------------------
// Deferred editor message macros

/// Shared body of the `defer_startup_*` macros: parses the optional `once;` and `id:` prefixes.
///
/// `$level` is the [`StartupMessageLevel`] variant, `$ns` a per-level namespace for once-keys, to avoid collisions between levels.
/// `file!()`/`line!()` resolve to the outermost call site, so nesting does not affect the reported location.
#[macro_export]
#[doc(hidden)]
macro_rules! __defer_startup_message {
    ($level:ident, $ns:literal, once_per: $per_id:expr; id: $id:literal, $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, Some($id),
            Some((concat!($ns, ":", $id), Some(&$per_id as &dyn std::fmt::Display))), $($fmt)+)
    };
    ($level:ident, $ns:literal, once_per: $per_id:expr; $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, None,
            Some((concat!($ns, "@", file!(), ":", line!()), Some(&$per_id as &dyn std::fmt::Display))), $($fmt)+)
    };
    ($level:ident, $ns:literal, once; id: $id:literal, $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, Some($id), Some((concat!($ns, ":", $id), None)), $($fmt)+)
    };
    ($level:ident, $ns:literal, once; $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, None, Some((concat!($ns, "@", file!(), ":", line!()), None)), $($fmt)+)
    };
    ($level:ident, $ns:literal, id: $id:literal, $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, Some($id), None, $($fmt)+)
    };
    ($level:ident, $ns:literal, $($fmt:tt)+) => {
        $crate::__defer_startup_message!(@emit $level, None, None, $($fmt)+)
    };

    (@emit $level:ident, $id:expr, $once:expr, $fmt:literal $(, $args:expr)* $(,)?) => {
        $crate::collect_startup_message(
            format!($fmt $(, $args)*),
            $crate::StartupMessageLevel::$level,
            file!(),
            line!(),
            module_path!(),
            $id,
            $once,
        )
    };
}

/// Store a warning for display in Godot editor UI.
///
/// Messages appear in the Godot editor's _Output_ tab: queued before `MainLoop` init and flushed
/// once the UI is ready, then printed immediately for late-firing sites (property accessors,
/// `_ready` callbacks, etc.). Suppressible via the `GDRUST_SUPPRESSED_WARNINGS` environment variable.
///
/// # Example
/// ```no_run
/// use godot_ffi::defer_startup_warn;
/// # fn example() {
/// defer_startup_warn!(id: "FeatureDeprecated", "Feature X is deprecated");
/// // One-time warning only:
/// defer_startup_warn!(once; id: "BadCond", "A runtime condition is bad");
/// // One-time warning per runtime key, e.g. per class:
/// # let class_id = "MyClass";
/// defer_startup_warn!(once_per: class_id; id: "BadCond", "Class {class_id} is bad");
/// # }
/// ```
///
/// Evaluates to `bool`: whether the warning was accepted, i.e. neither suppressed nor already emitted. Useful to gate extra diagnostics.
#[macro_export]
macro_rules! defer_startup_warn {
    // Only the `id:` forms; warnings need an ID for suppression.
    (once_per: $per_id:expr; id: $($tt:tt)+) => {
        $crate::__defer_startup_message!(Warn, "w", once_per: $per_id; id: $($tt)+)
    };
    (once; id: $($tt:tt)+) => {
        $crate::__defer_startup_message!(Warn, "w", once; id: $($tt)+)
    };
    (id: $($tt:tt)+) => {
        $crate::__defer_startup_message!(Warn, "w", id: $($tt)+)
    };
}

/// Store an error for display in Godot editor UI.
///
/// Messages appear in the Godot editor's _Output_ tab: queued before `MainLoop` init and flushed
/// once the UI is ready, then printed immediately for late-firing sites. Errors cannot be suppressed.
///
/// # Example
/// ```no_run
/// use godot_ffi::defer_startup_error;
/// # fn example() {
/// # let reason = "some reason";
/// defer_startup_error!("Failed to initialize: {reason}");
/// // One-time error, deduplicated by call site:
/// defer_startup_error!(once; "A runtime condition is bad");
/// // One-time error, deduplicated by explicit ID (shared across call sites):
/// defer_startup_error!(once; id: "InitFail", "Failed to initialize: {reason}");
/// // One-time error per runtime key, e.g. per class; the key must implement `Display`:
/// # let class_id = "MyClass";
/// defer_startup_error!(once_per: class_id; "Class {class_id} failed: {reason}");
/// # }
/// ```
///
/// Evaluates to `bool`: whether the error was accepted, i.e. not already emitted under its `once` key.
#[macro_export]
macro_rules! defer_startup_error {
    ($($tt:tt)+) => {
        $crate::__defer_startup_message!(Error, "e", $($tt)+)
    };
}

/// Store a fatal error for display in the Godot editor UI, and mark the process for termination.
///
/// Like [`defer_startup_error!`], but once all errors are collected (in MainLoop init), godot-rust aborts the process (except in editor).
#[macro_export]
macro_rules! defer_startup_fatal {
    ($($tt:tt)+) => {
        $crate::__defer_startup_message!(Fatal, "f", $($tt)+)
    };
}
