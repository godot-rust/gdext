/*
 * Copyright (c) godot-rust; Bromeon and contributors.
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */

/**
 * End-to-end Godot Web (WebAssembly) integration test runner.
 *
 * Exports a Godot project using the Web dlink export template (threads or nothreads),
 * serves it locally with optional COOP/COEP headers, launches headless Chromium over
 * Chrome DevTools Protocol (using Node 24's built-in WebSocket), streams console logs,
 * and checks for test completion, uncaught exceptions, and Godot leak/script errors.
 */

import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { spawn, spawnSync } from "node:child_process";

function parseArgs(argv) {
  const opts = {
    project: "itest/godot",
    threads: false,
    godot: process.env.GDRUST_GODOT_BIN || process.env.GODOT4_BIN || "godot4",
    chromium: process.env.CHROMIUM_BIN || "",
    timeoutSecs: 180,
    expectMarker: null,
    wasmCheckGot: [],
    exportName: "godot_web_runner",
  };

  for (let i = 2; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === "--project") opts.project = argv[++i];
    else if (arg === "--threads") opts.threads = true;
    else if (arg === "--no-threads") opts.threads = false;
    else if (arg === "--godot") opts.godot = argv[++i];
    else if (arg === "--chromium") opts.chromium = argv[++i];
    else if (arg === "--timeout") opts.timeoutSecs = Number(argv[++i]);
    else if (arg === "--expect-marker") opts.expectMarker = argv[++i];
    else if (arg === "--wasm-check-got") opts.wasmCheckGot.push(argv[++i]);
    else if (arg === "--export-name") opts.exportName = argv[++i];
    else {
      console.error(`Unknown argument: ${arg}`);
      process.exit(2);
    }
  }
  return opts;
}

function findChromium(preferred) {
  const candidates = [
    preferred,
    "chromium",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
  ].filter(Boolean);

  for (const bin of candidates) {
    const res = spawnSync("which", [bin], { encoding: "utf8" });
    if (res.status === 0 && res.stdout.trim()) {
      return res.stdout.trim();
    }
  }
  throw new Error(
    `Could not find Chromium/Chrome binary (tried: ${candidates.join(", ")}). Set CHROMIUM_BIN or pass --chromium.`
  );
}

function verifyZeroGodotGotMem(wasmPath) {
  const bytes = fs.readFileSync(wasmPath);
  const mod = new WebAssembly.Module(bytes);
  const imports = WebAssembly.Module.imports(mod);
  const exports = WebAssembly.Module.exports(mod);

  const godotGotMem = imports.filter(
    (i) => i.module === "GOT.mem" && /godot/i.test(i.name)
  );
  const godotGlobalExports = exports.filter(
    (e) => e.kind === "global" && /godot/i.test(e.name)
  );

  if (godotGotMem.length > 0 || godotGlobalExports.length > 0) {
    console.error(`ERROR: ${wasmPath} leaks godot* globals across Wasm side modules:`);
    for (const g of godotGotMem) console.error(`  GOT.mem import: ${g.name}`);
    for (const e of godotGlobalExports) console.error(`  global export: ${e.name}`);
    process.exit(1);
  }
  console.log(
    `[wasm-check] ${path.basename(wasmPath)}: 0 godot* GOT.mem imports, 0 godot* global exports (${(bytes.length / 1024).toFixed(1)} KiB)`
  );
}

function makeExportPresetsCfg(threads, exportName) {
  const presetName = threads ? "WebThreads" : "WebNoThreads";
  return `[preset.0]

name="${presetName}"
platform="Web"
runnable=true
advanced_options=true
dedicated_server=false
custom_features=""
export_filter="all_resources"
include_filter=""
exclude_filter=""
export_path=""
patches=PackedStringArray()
encryption_include_filters=""
encryption_exclude_filters=""
seed=0
encrypt_pck=false
encrypt_directory=false
script_export_mode=2

[preset.0.options]

custom_template/debug=""
custom_template/release=""
variant/extensions_support=true
variant/thread_support=${threads ? "true" : "false"}
vram_texture_compression/for_desktop=true
vram_texture_compression/for_mobile=false
html/export_icon=false
html/custom_html_shell=""
html/head_include=""
html/canvas_resize_policy=2
html/focus_canvas_on_start=true
html/experimental_virtual_keyboard=false
progressive_web_app/enabled=false
progressive_web_app/ensure_cross_origin_isolation_headers=true
progressive_web_app/offline_page=""
progressive_web_app/display=1
progressive_web_app/orientation=0
progressive_web_app/icon_144x144=""
progressive_web_app/icon_180x180=""
progressive_web_app/icon_512x512=""
progressive_web_app/background_color=Color(0, 0, 0, 1)
`;
}

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".pck": "application/octet-stream",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".ico": "image/x-icon",
  ".json": "application/json",
};

function startServer(rootDir, threads) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = decodeURIComponent((req.url || "/").split("?")[0]);
      const rel = urlPath === "/" ? "/index.html" : urlPath;
      const filePath = path.join(rootDir, rel);

      if (!filePath.startsWith(rootDir) || !fs.existsSync(filePath) || fs.statSync(filePath).isDirectory()) {
        res.writeHead(404);
        res.end("Not found");
        return;
      }

      const ext = path.extname(filePath).toLowerCase();
      const headers = {
        "Content-Type": MIME_TYPES[ext] || "application/octet-stream",
        "Cache-Control": "no-store",
      };
      if (threads) {
        headers["Cross-Origin-Opener-Policy"] = "same-origin";
        headers["Cross-Origin-Embedder-Policy"] = "require-corp";
      }
      res.writeHead(200, headers);
      fs.createReadStream(filePath).pipe(res);
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      resolve({ server, port });
    });
  });
}

function stripAnsi(str) {
  return str.replace(/\x1b\[[0-9;]*m/g, "");
}

async function runInChromium(chromiumBin, url, opts) {
  const userDataDir = fs.mkdtempSync(path.join(os.tmpdir(), "gdext-wasm-chrome-"));
  const chromeArgs = [
    "--headless=new",
    "--no-sandbox",
    "--disable-gpu-sandbox",
    "--disable-dev-shm-usage",
    "--enable-unsafe-swiftshader",
    "--use-gl=angle",
    "--use-angle=swiftshader",
    "--ignore-gpu-blocklist",
    "--autoplay-policy=no-user-gesture-required",
    "--remote-debugging-port=0",
    `--user-data-dir=${userDataDir}`,
    "about:blank",
  ];

  const chrome = spawn(chromiumBin, chromeArgs, {
    stdio: ["ignore", "pipe", "pipe"],
  });

  let wsUrl = null;
  const wsPromise = new Promise((resolve, reject) => {
    const onData = (chunk) => {
      const text = chunk.toString();
      const m = text.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (m) resolve(m[1]);
    };
    chrome.stderr.on("data", onData);
    chrome.stdout.on("data", onData);
    chrome.on("exit", (code) => {
      if (!wsUrl) reject(new Error(`Chromium exited early with code ${code}`));
    });
  });

  try {
    wsUrl = await wsPromise;
    const debugOrigin = new URL(wsUrl).origin.replace(/^ws:/, "http:");
    const targetsResp = await fetch(`${debugOrigin}/json/list`);
    const targets = await targetsResp.json();
    const pageTarget = targets.find((t) => t.type === "page");
    if (!pageTarget?.webSocketDebuggerUrl) {
      throw new Error("Could not find page target in Chromium DevTools");
    }

    const ws = new WebSocket(pageTarget.webSocketDebuggerUrl);
    await new Promise((resolve, reject) => {
      ws.addEventListener("open", resolve, { once: true });
      ws.addEventListener("error", reject, { once: true });
    });

    let nextId = 1;
    const pending = new Map();
    const send = (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = nextId++;
        pending.set(id, { resolve, reject });
        ws.send(JSON.stringify({ id, method, params }));
      });

    let finished = false;
    let passed = false;
    let fatalError = null;
    const allLines = [];

    let resolveDone;
    const donePromise = new Promise((resolve) => {
      resolveDone = resolve;
    });

    const handleLine = (line) => {
      allLines.push(line);
      process.stdout.write(line + "\n");
      const clean = stripAnsi(line);

      if (opts.expectMarker) {
        if (clean.includes(opts.expectMarker)) {
          passed = true;
          finished = true;
          setTimeout(() => resolveDone(), 500);
        }
      } else {
        if (/Test result:\s+ok\./i.test(clean)) {
          passed = true;
          finished = true;
          setTimeout(() => resolveDone(), 800);
        } else if (/Test result:\s+FAILED\./i.test(clean)) {
          passed = false;
          finished = true;
          setTimeout(() => resolveDone(), 800);
        }
      }

      if (
        /LinkError:|RuntimeError:\s*(Aborted|unreachable)|Aborted\(|Can't open dynamic library|SCRIPT ERROR:|ObjectDB instances leaked at exit/.test(
          clean
        )
      ) {
        fatalError = clean;
        if (!finished) {
          finished = true;
          setTimeout(() => resolveDone(), 500);
        }
      }
    };

    ws.addEventListener("message", (event) => {
      const msg = JSON.parse(event.data);
      if (msg.id && pending.has(msg.id)) {
        const { resolve, reject } = pending.get(msg.id);
        pending.delete(msg.id);
        if (msg.error) reject(new Error(msg.error.message));
        else resolve(msg.result);
        return;
      }

      if (msg.method === "Runtime.consoleAPICalled") {
        const parts = (msg.params.args || []).map((a) => {
          if (a.value !== undefined) return String(a.value);
          if (a.description !== undefined) return String(a.description);
          return a.type;
        });
        const text = parts.join(" ");
        for (const line of text.split(/\r?\n/)) {
          handleLine(line);
        }
      } else if (msg.method === "Runtime.exceptionThrown") {
        const details = msg.params.exceptionDetails || {};
        const desc =
          details.exception?.description ||
          details.text ||
          "Uncaught JS/Wasm exception";
        // Headless Chromium may tear down AudioContext while `AudioWorkletNode` resolves after `get_tree().quit()`.
        if (finished && passed && /AudioWorkletNode/.test(desc)) {
          return;
        }
        handleLine(`[browser-exception] ${desc}`);
        fatalError = desc;
        if (!finished) {
          finished = true;
          setTimeout(() => resolveDone(), 500);
        }
      } else if (msg.method === "Log.entryAdded") {
        const entry = msg.params.entry || {};
        if (entry.level === "error") {
          handleLine(`[browser-log-error] ${entry.text}`);
        }
      }
    });

    await send("Runtime.enable");
    await send("Log.enable");
    await send("Page.enable");
    await send("Page.navigate", { url });

    const timeout = setTimeout(() => {
      if (!finished) {
        fatalError = `Timed out after ${opts.timeoutSecs}s waiting for Godot Web tests`;
        finished = true;
        resolveDone();
      }
    }, opts.timeoutSecs * 1000);

    await donePromise;
    clearTimeout(timeout);
    ws.close();

    return { passed: passed && !fatalError, fatalError, allLines };
  } finally {
    chrome.kill("SIGKILL");
    fs.rmSync(userDataDir, { recursive: true, force: true });
  }
}

async function main() {
  const opts = parseArgs(process.argv);

  for (const wasmPath of opts.wasmCheckGot) {
    verifyZeroGodotGotMem(wasmPath);
  }

  const chromiumBin = findChromium(opts.chromium);
  const projectDir = path.resolve(opts.project);
  const exportDir = fs.mkdtempSync(path.join(os.tmpdir(), "gdext-web-export-"));
  const presetsPath = path.join(projectDir, "export_presets.cfg");
  const hadPresets = fs.existsSync(presetsPath);
  const origPresets = hadPresets ? fs.readFileSync(presetsPath) : null;

  try {
    const presetName = opts.threads ? "WebThreads" : "WebNoThreads";
    fs.writeFileSync(presetsPath, makeExportPresetsCfg(opts.threads, opts.exportName));

    const outHtml = path.join(exportDir, `${opts.exportName}.html`);
    console.log(
      `[wasm-itest] Exporting ${projectDir} (${presetName}) -> ${outHtml}`
    );

    const exportRes = spawnSync(
      opts.godot,
      ["--headless", "--path", projectDir, "--export-debug", presetName, outHtml],
      { encoding: "utf8", stdio: "inherit" }
    );
    if (exportRes.status !== 0) {
      throw new Error(`Godot Web export failed with exit code ${exportRes.status}`);
    }

    // Rename entry HTML to index.html for simple serving while keeping distinct .wasm/.js names.
    fs.copyFileSync(outHtml, path.join(exportDir, "index.html"));

    const { server, port } = await startServer(exportDir, opts.threads);
    const url = `http://127.0.0.1:${port}/index.html`;
    console.log(
      `[wasm-itest] Running in headless Chromium (${chromiumBin}) at ${url} (threads=${opts.threads})`
    );

    try {
      const result = await runInChromium(chromiumBin, url, opts);
      if (!result.passed) {
        console.error(
          `\n[wasm-itest] FAILED${result.fatalError ? `: ${result.fatalError}` : ""}`
        );
        process.exit(1);
      }
      console.log("\n[wasm-itest] PASSED!");
    } finally {
      server.close();
    }
  } finally {
    if (hadPresets) {
      fs.writeFileSync(presetsPath, origPresets);
    } else {
      fs.rmSync(presetsPath, { force: true });
    }
    fs.rmSync(exportDir, { recursive: true, force: true });
  }
}

main().catch((err) => {
  console.error(`[wasm-itest] Fatal error: ${err.stack || err.message}`);
  process.exit(1);
});
