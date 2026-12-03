import { spawnSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const rootDir = path.resolve(__dirname, "..");

const cargoCmd = process.platform === "win32" ? "cargo.exe" : "cargo";
const res = spawnSync(
  cargoCmd,
  ["build", "--release", "--manifest-path", path.join(rootDir, "native-host", "Cargo.toml")],
  { cwd: rootDir, stdio: "inherit" }
);

if (res.status !== 0) {
  process.exit(res.status ?? 1);
}

const exeSuffix = process.platform === "win32" ? ".exe" : "";
const targetTriple =
  process.platform === "win32"
    ? "x86_64-pc-windows-msvc"
    : process.platform === "darwin"
      ? process.arch === "arm64"
        ? "aarch64-apple-darwin"
        : "x86_64-apple-darwin"
      : "x86_64-unknown-linux-gnu";

const builtHost = path.join(rootDir, "native-host", "target", "release", `turboget-host${exeSuffix}`);
const binDir = path.join(rootDir, "src-tauri", "binaries");
const destHost = path.join(binDir, `turboget-host-${targetTriple}${exeSuffix}`);

fs.mkdirSync(binDir, { recursive: true });
fs.copyFileSync(builtHost, destHost);
console.log(`Prepared sidecar: ${destHost}`);
