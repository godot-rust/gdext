#!/usr/bin/env bash
# Copyright (c) godot-rust; Bromeon and contributors.
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.

# Small utility to run tests locally
# Similar to minimal-ci

# Note: at the moment, there is some useless recompilation, which could be improved.

################################################################################
# Constants
################################################################################

# Commands to run (in that order) if none are given on the command line.
DEFAULT_COMMANDS=("fmt" "clippy" "test" "itest")

# Store help text in a variable $HELP_TEXT so we don't need weird indentation later on.
read -r -d '' HELP_TEXT <<EOF
Usage: check.sh [OPTION|COMMAND...]

Each specified command will be run (until one fails).
If no commands are specified, the following commands will be run:
    ${DEFAULT_COMMANDS[@]}

Commands:
    fmt           format code, fail if bad
    itest         run integration tests (from within Godot)
    test          run unit tests (no Godot needed)
    test-web-t    run unit tests on web, threaded (requires node.js, emcc, nightly + rust-src)
    test-web-nt   run unit tests on web, nothreads (requires node.js and emcc; uses stable Rust)
    itest-web-t   run Godot Web integration tests, threaded (requires godot4, web templates, emcc, chromium, nightly)
    itest-web-nt  run Godot Web integration tests, nothreads (requires godot4, web templates, emcc, chromium)
    bench         run benchmarks (from within Godot)
    clippy        validate clippy lints
    klippy        validate + fix clippy
    doc           generate docs for 'godot' crate
    dok           generate docs and open in browser

Options:
    -h, --help               print this help text
    --double                 run check with double-precision (implies 'api-custom' feature)
    -f, --filter <arg>       only run integration tests or benchmarks which contain
                             any of the args (comma-separated). requires itest or bench.
        --editor             run integration tests in editor mode (passes -e to Godot). requires itest.
    -a, --api-version <ver>  specify the Godot API version to use (e.g. 4.3, 4.3.1).
    --api-custom             use the local Godot binary's extension API ('godot/api-custom')
    --full                   run check with full codegen (all classes)

Examples:
    check.sh fmt clippy
    check.sh
    check.sh --double clippy
    check.sh test itest -f variant,static
    RUSTUP_TOOLCHAIN=nightly check.sh
EOF

# Terminal color codes.
RED='\033[1;31m'
CYAN='\033[1;36m'
YELLOW='\033[1;33m'
YELLOW_DIM='\033[33m' # Non-bold; for informational asides that shouldn't shout as loud as the bold warnings above.
END='\033[0m'

################################################################################
# Helper functions
################################################################################

# Drop-in replacement for `echo` that outputs to stderr and adds a newline.
# Use `logf` for format strings with color codes (instead of nonportable `echo -e`).
function log() {
    echo "$@" >&2
}
function logf() {
    # shellcheck disable=SC2059
    printf "$@" >&2
}

# Converts a x.x.x version string to a feature string.
# e.g. 4.3.0 -> godot/api-4-3, 4.3.1 -> godot/api-4-3-1
function version_to_feature() {
    echo "godot/api-$(echo "$1" | sed 's/\./-/g' | sed 's/-0$//')"
}

# Validates that the given string is a valid x.x.x version string.
# Allow for .0 to be dropped (e.g. 4.3 is equivalent to 4.3.0).
function validate_version_string() {
    if [[ ! "$1" =~ ^4\.[0-9]+(\.[0-9]+)?$ ]]; then
        log "Invalid Godot version string '$1'."
        log "The version string should be in the form 'x.x.x' or 'x.x' and the major version should be at least 4."
        exit 2
    fi
}

# Echoes the given command to stderr, then executes it.
function run() {
    # https://stackoverflow.com/a/76153233/14637
    echo -n '>' >&2
    for arg in "$@"; do
        printf " %q" "$arg" >&2
    done
    echo >&2
    "$@"
}

# Finds the Godot binary and stores its path in $godotBin. Logs an error and returns with nonzero
# exit status if not found.
function findGodot() {
    # $godotBin previously detected.
    if [[ -v godotBin ]]; then
        return
    fi

    # User-defined GDRUST_GODOT_BIN (try new name first).
    if [[ -n "$GDRUST_GODOT_BIN" ]]; then
        log "Using environment variable GDRUST_GODOT_BIN=$(printf %q "$GDRUST_GODOT_BIN")"
        godotBin="$GDRUST_GODOT_BIN"

    # User-defined GODOT4_BIN (deprecated, fallback to old name).
    elif [[ -n "$GODOT4_BIN" ]]; then
        logf "${YELLOW}Warning: \`GODOT4_BIN\` is deprecated, use \`GDRUST_GODOT_BIN\` instead.${END}\n"
        log "Using environment variable GODOT4_BIN=$(printf %q "$GODOT4_BIN")"
        godotBin="$GODOT4_BIN"

    # Executable in path.
    elif command -v godot4 >/dev/null; then
        log "Found 'godot4' executable"
        godotBin="godot4"

    # Special case for Windows when there is a .bat file.
    # Also consider that 'cmd /c' would need 'cmd //c' (https://stackoverflow.com/q/21357813)
    elif godot4.bat --version 2>/dev/null; then
        log "Found 'godot4.bat' script"
        godotBin="godot4.bat"

    # This should come last: only use this as a last resort as `godot` may refer to a
    # Godot 3.x installation.
    elif command -v godot >/dev/null; then
        # Check if `godot` actually is Godot 4.x
        godotVersion="$(command godot --version)"
        if [[ "$godotVersion" =~ ^4\. ]]; then
            log "Found 'godot' executable with version $godotVersion"
            godotBin="godot"
        else
            log "Found 'godot' executable, but it has incompatible version $godotVersion"
            return 1
        fi

    # Error case.
    else
        log "Godot executable not found; try setting GDRUST_GODOT_BIN to the full path to the executable"
        return 1
    fi
}

################################################################################
# Commands
################################################################################

# Surrogate namespacing: all commands are prefixed with `cmd_` to avoid confusion with shell
# builtins like `test`.

function cmd_fmt() {
    # Run rustfmt in nightly toolchain if available.
    if [[ $(rustup toolchain list) =~ nightly ]]; then
        run cargo +nightly fmt --all -- --check
    else
        logf "${YELLOW}Warning: nightly toolchain not found; stable rustfmt might not pass CI.${END}\n"
        run cargo fmt --all -- --check
    fi
}

function cmd_clippy() {
    run cargo clippy --all-targets "${extraCargoArgs[@]}" -- \
        -D clippy::suspicious \
        -D clippy::style \
        -D clippy::complexity \
        -D clippy::perf \
        -D clippy::dbg_macro \
        -D clippy::todo \
        -D clippy::unimplemented \
        -D warnings
}

function cmd_klippy() {
    run cargo clippy --fix --all-targets "${extraCargoArgs[@]}" -- \
        -D clippy::suspicious \
        -D clippy::style \
        -D clippy::complexity \
        -D clippy::perf \
        -D clippy::dbg_macro \
        -D clippy::todo \
        -D clippy::unimplemented \
        -D warnings
}

function cmd_test() {
    run cargo test "${extraCargoArgs[@]}"
}

function cmd_itest() {
    # Prefix for the Godot invocation, empty here; see cmd_bench(). Visible to run_itest_in_godot() through dynamic scoping.
    local godotLauncher=()

    findGodot && \
        run cargo build -p itest "${extraCargoArgs[@]}" || return 1

    run_itest_in_godot
}

# Runs the already-built library in Godot, checking the log for errors that are not reflected in the exit code.
# Arguments are passed to the Godot project, before the test filter.
function run_itest_in_godot() {
    local projectArgs=("$@")
    # Keep in sync with: .github/composite/godot-itest/action.yml (steps "Run Godot integration tests" and "Check for memory leaks").

    local logFile
    logFile=$(mktemp)

    local editorArgs=()
    if [[ "$editorMode" -eq 1 ]]; then
        editorArgs+=("-e")
    fi

    cd itest/godot || return 1
    "${godotLauncher[@]}" "$godotBin" "${editorArgs[@]}" --headless -- "${projectArgs[@]}" "[${extraArgs[@]}]" 2>&1 \
    | tee "$logFile"

    # PIPESTATUS[0] is Godot's exit code; $? would only give tee's exit code (masking crashes).
    local exitCode=${PIPESTATUS[0]}

    # Check for unrecoverable errors in log.
    if grep -qE "SCRIPT ERROR:|Can't open dynamic library" "$logFile"; then
      logf "\n${RED}Error: Unrecoverable Godot error detected in logs.${END}\n"
      exitCode=2
    fi

    # Check for memory leaks.
    if grep -q "ObjectDB instances leaked at exit" "$logFile"; then
      logf "\n${RED}Error: Memory leak detected.${END}\n"
      exitCode=3
    fi

    rm -f "$logFile"
    cd ../.. || return 1

    return $exitCode
}

# Usage: testweb <mode: stable|nightly> <rustflags> <extra_features>
function testweb() {
    local mode="$1"
    local rustflags="$2 -C link-args=-g"
    local features="godot/lazy-function-tables"
    if [[ -n "$3" ]]; then
        features="$3,$features"
    fi

    # Avoid problems with emcc potentially writing to read-only dir.
    local cacheDir="$(realpath ./target)/emscripten_cache"
    mkdir -p "${cacheDir}"

    local cargoCmd=(cargo)
    local extraFlags=()
    if [[ "$mode" == "nightly" ]]; then
        cargoCmd=(cargo +nightly)
        extraFlags=(-Zbuild-std)
    fi

    # For runner env var, see https://github.com/rust-lang/cargo/issues/7471.
    # grep: filter out non-suppressable warnings about unstable Wasm features (atomics).
    run env CARGO_TARGET_WASM32_UNKNOWN_EMSCRIPTEN_RUNNER=node \
        RUSTFLAGS="${rustflags}" EM_CACHE="${cacheDir}" \
        "${cargoCmd[@]}" test "${extraCargoArgs[@]}" \
        --features "${features}" \
        "${extraFlags[@]}" --target wasm32-unknown-emscripten --color=always \
        2>&1 | grep -vE "unstable feature specified for \`-Ctarget-feature\`|generated 1 warning"

    # PIPESTATUS[0] is cargo's exit code; $? would only give grep's exit code (masking build/test failures).
    return "${PIPESTATUS[0]}"
}

function cmd_test_web_t() {
    # More memory (256 MiB) needed for parallel godot-cell tests which spawn 70 threads each.
    testweb "nightly" "-C link-args=-pthread -C target-feature=+atomics -C link-args=-sINITIAL_MEMORY=268435456" ""
}

function cmd_test_web_nt() {
    testweb "stable" "" ""
}

function cmd_itest_web_nt() {
    local cacheDir="$(realpath ./target)/emscripten_cache"
    mkdir -p "${cacheDir}"

    run env RUSTFLAGS="-C link-args=-sSIDE_MODULE=2 -C relocation-model=pic -C link-args=-Wl,-Bsymbolic" \
        EM_CACHE="${cacheDir}" \
        cargo build -p itest "${extraCargoArgs[@]}" \
        --features "godot/lazy-function-tables" \
        --target wasm32-unknown-emscripten || return 1

    run node misc/wasm-itest/run_web_itest.mjs \
        --project itest/godot \
        --no-threads \
        --wasm-check-got target/wasm32-unknown-emscripten/debug/itest.wasm
}

function cmd_itest_web_t() {
    local cacheDir="$(realpath ./target)/emscripten_cache"
    local threadsTargetDir="$(realpath ./target)/wasm-threads"
    mkdir -p "${cacheDir}" target/wasm32-unknown-emscripten/debug

    run env RUSTFLAGS="-C link-args=-sSIDE_MODULE=2 -C link-args=-pthread -C target-feature=+atomics -C relocation-model=pic -C link-args=-Wl,-Bsymbolic" \
        EM_CACHE="${cacheDir}" \
        cargo +nightly build -Zbuild-std -p itest "${extraCargoArgs[@]}" \
        --features "itest/experimental-threads,godot/lazy-function-tables" \
        --target wasm32-unknown-emscripten \
        --target-dir "${threadsTargetDir}" || return 1

    cp "${threadsTargetDir}/wasm32-unknown-emscripten/debug/itest.wasm" \
        target/wasm32-unknown-emscripten/debug/itest.threads.wasm

    run node misc/wasm-itest/run_web_itest.mjs \
        --project itest/godot \
        --threads \
        --wasm-check-got target/wasm32-unknown-emscripten/debug/itest.threads.wasm
}

function cmd_doc() {
    run cargo doc --lib -p godot --no-deps "${docCargoArgs[@]}"
}

function cmd_dok() {
    run cargo doc --lib -p godot --no-deps "${docCargoArgs[@]}" --open
}

################################################################################
# Benchmarks
################################################################################

# The only platform-specific part of `bench`. All optional, on outside Linux the reads will be empty and `setarch` is absent, so benchmarks
# still run, just noisier. Both CPU knobs need root, hence warnings only. User could additionally pin cores (e.g. `taskset -c 0-7 check.sh bench`,
# depending on CPU topology). Sets $godotLauncher and $benchWarnings for the caller.
function prepare_bench_env() {
    # Address space randomization moves heap and stack between runs, changing cache conflicts and thus timings.
    command -v setarch > /dev/null && godotLauncher=(setarch --addr-no-randomize)

    # 2>/dev/null must precede the input redirect, else a missing path's error prints before it's suppressed.
    local governor boost noTurbo
    read -r governor 2>/dev/null < /sys/devices/system/cpu/cpu0/cpufreq/scaling_governor
    read -r boost 2>/dev/null < /sys/devices/system/cpu/cpufreq/boost      # amd-pstate, acpi-cpufreq.
    read -r noTurbo 2>/dev/null < /sys/devices/system/cpu/intel_pstate/no_turbo

    # cmd_bench() prints these warnings after the run.
    benchWarnings=""
    if [[ -n "$governor" && "$governor" != "performance" ]]; then
        benchWarnings+="${YELLOW_DIM}Warning: CPU governor is '$governor', not 'performance'; clock speed varies with load.${END}\n"
    fi
    if [[ "$boost" == "1" || "$noTurbo" == "0" ]]; then
        benchWarnings+="${YELLOW_DIM}Warning: CPU boost is enabled; clock speed drops as the CPU heats up over the run.${END}\n"
    fi
}

# On top of the `itest-bench` profile (see Cargo.toml). Alignment pins code placement across builds -- without it, untouched benchmarks move
# by several percent. It pads every function, spreading code over more cache lines, so numbers compare across builds but are not absolute.
BENCH_RUSTFLAGS="-C llvm-args=-align-all-functions=6 -C llvm-args=-align-all-nofallthru-blocks=5"

# Library copied to target/debug by cmd_bench(), as an absolute path since the traps can fire with cwd inside the Godot project.
benchLib=

function cmd_bench() {
    # Prefix for the Godot invocation, filled in by prepare_bench_env(). Visible to run_itest_in_godot() through dynamic scoping.
    local godotLauncher=()
    # Warning text collected by prepare_bench_env(), printed below only after the run -- see the comment there.
    local benchWarnings=""

    findGodot || return 1
    prepare_bench_env

    log
    log "> RUSTFLAGS=\"$BENCH_RUSTFLAGS\""
    RUSTFLAGS="$BENCH_RUSTFLAGS" run cargo build -p itest --profile itest-bench "${extraCargoArgs[@]}" || return 1

    # Exactly one of these exists, depending on the platform.
    local lib
    for lib in target/itest-bench/libitest.{so,dylib} target/itest-bench/itest.dll; do
        [[ -f "$lib" ]] && break
        lib=
    done

    # Else Godot silently loads a stale debug lib.
    if [[ -z "$lib" ]]; then
        log "No itest library in target/itest-bench; 'bench' does not support a custom CARGO_TARGET_DIR or --target."
        return 1
    fi

    mkdir -p target/debug || return 1
    benchLib="$PWD/target/debug/${lib##*/}"

    # If a copy is left over, later `itest` runs load the Release lib, because cargo re-creates its hardlink only if that path is absent.
    # So: remove it on return (disarming the handlers there) and on interrupt (where they must exit) -- otherwise the shell resumes and
    # evaluates the log of the aborted run.
    trap 'trap - INT TERM; rm -f "$benchLib"' RETURN
    trap 'rm -f "$benchLib"; exit 130' INT
    trap 'rm -f "$benchLib"; exit 143' TERM

    # itest.gdextension points to target/debug, so copy there (like CI). Cargo hardlinks its artifact to that path, so copying onto it
    # would write through into the artifact itself; unlinking first gives the copy its own inode.
    rm -f "$benchLib" && cp "$lib" "$benchLib" || return 1

    # `--bench-only` skips the test suite, which the benchmarks don't depend on.
    run_itest_in_godot --bench-only
    local exitCode=$?

    # Printed straight after rust-emitted warnings (e.g. Godot debug build).
    [[ -n "$benchWarnings" ]] && logf "$benchWarnings"

    return $exitCode
}

################################################################################
# Argument parsing
################################################################################

# By default, disable `codegen-full` to reduce compile times and prevent flip-flopping between
# `itest` compilations and `check.sh` runs. Note that this means some runs are different from CI.
extraCargoArgs=("--no-default-features" "--features" "godot/upcoming-editor-placeholders,itest/upcoming-editor-placeholders")
# `cargo doc -p godot` cannot resolve `itest/*` features, so docs use a smaller feature set.
docCargoArgs=("--no-default-features" "--features" "godot/upcoming-editor-placeholders")
cmds=()
extraArgs=()
apiVersion=""
editorMode=0

while [[ $# -gt 0 ]]; do
    arg="$1"
    case "$arg" in
        -h | --help | help)
            echo "$HELP_TEXT"
            exit 0
            ;;
        --use-serde)
            extraCargoArgs+=("--features" "serde")
            ;;
        --double)
            extraCargoArgs+=("--features" "godot/double-precision,godot/api-custom")
            ;;
        --full)
            extraCargoArgs+=("--features" "godot/__codegen-full,itest/codegen-full")
            docCargoArgs+=("--features" "godot/__codegen-full")
            ;;
        --api-custom)
            extraCargoArgs+=("--features" "godot/api-custom")
            ;;
        fmt | test | itest | bench | test-web-t | test-web-nt | itest-web-t | itest-web-nt | clippy | klippy | doc | dok)
            cmds+=("$arg")
            ;;
        -f | --filter)
            if [[ "${cmds[*]}" =~ itest || "${cmds[*]}" =~ bench ]]; then
                if [[ -z "$2" ]]; then
                    log "-f/--filter requires an argument."
                    exit 2
                fi

                extraArgs+=("$2")
                shift
            else
                log "-f/--filter requires 'itest' or 'bench' to be specified as a command."
                exit 2
            fi
            ;;
        --editor)
            if [[ "${cmds[*]}" =~ itest ]]; then
                editorMode=1
            else
                log "--editor requires 'itest' to be specified as a command."
                exit 2
            fi
            ;;
        -a | --api-version)
            if [[ -z "$2" || "$2" == -* ]]; then
                log "-a/--api-version requires an argument."
                exit 2
            fi

            apiVersion="$2"
            validate_version_string "$apiVersion"

            apiFeature=$(version_to_feature "$apiVersion")
            extraCargoArgs+=("--features" "$apiFeature")

            log "Using Godot API version $apiVersion with feature $apiFeature"

            # Remove "clippy" from the default commands if the API version is specified
            # since it can produce unexpected errors.
            readarray -t DEFAULT_COMMANDS < <(printf '%s\n' "${DEFAULT_COMMANDS[@]}" | grep -v '^clippy$')

            shift
            ;;
        *)
            log "Unrecognized argument '$arg'. Use '$0 --help' to see what's available."
            exit 2
            ;;
    esac
    shift
done

# Default if no commands are explicitly given.
if [[ ${#cmds[@]} -eq 0 ]]; then
    cmds=("${DEFAULT_COMMANDS[@]}")
fi

# Filter out any empty strings and note if clippy will be run.
filtered_commands=()
runClippy=0
for cmd in "${cmds[@]}"; do
    if [[ -n "$cmd" ]]; then
        filtered_commands+=("$cmd")

        if [[ "$cmd" == "clippy" ]]; then
            runClippy=1
        fi
    fi
done
cmds=("${filtered_commands[@]}")

# Display warning about using clippy if an API version was provided.
if [[ -n "$apiFeature" ]]; then
    log
    # Show different warning depending on if clippy was explicitly requested.
    if [[ "$runClippy" -eq 1 ]]; then
        logf "${YELLOW}Warning: Clippy may produce unexpected errors when testing against a specific API version.${END}\n"
    else
        logf "${YELLOW}Warning: Clippy is disabled by default when using a specific Godot API version.${END}\n"
    fi
    logf "${YELLOW}For more information, see ${CYAN}https://github.com/godot-rust/gdext/pull/1016#issuecomment-2629002047${END}\n"
    log
fi

log "Checks to run: ${cmds[*]}"
log

################################################################################
# Execution and summary
################################################################################

function compute_elapsed() {
    local total=$SECONDS
    local min=$(("$total" / 60))
    if [[ "$min" -gt 0 ]]; then
        min="${min}min "
    else
        min=""
    fi
    local sec=$(("$total" % 60))

    # Don't use echo and call it with $(compute_elapsed), it messes with stdout
    elapsed="${min}${sec}s"
}

for cmd in "${cmds[@]}"; do
    "cmd_${cmd//-/_}" || {
        compute_elapsed
        logf "$RED\n=========================="
        logf "\ngodot-rust: checks FAILED."
        logf "\n==========================\n$END"
        logf "\nTotal duration: $elapsed.\n"
        exit 1
    }
done

compute_elapsed
logf "$CYAN\n=============================="
logf "\ngodot-rust: checks SUCCESSFUL."
logf "\n==============================\n$END"
logf "\nTotal duration: $elapsed.\n"

# If invoked with sh instead of bash, pressing Up arrow after executing `sh check.sh` may cause a `[A` to appear.
# See https://unix.stackexchange.com/q/103608.
