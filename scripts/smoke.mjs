// Starts a built app on sample data, and fails unless its page asks for the settings and stays up.
//   node scripts/smoke.mjs <program> <screenshot.png>
import { spawn, spawnSync } from "node:child_process";
import { mkdtempSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const [program, shot] = process.argv.slice(2);
const data = mkdtempSync(join(tmpdir(), "signal-desk-"));
writeFileSync(join(data, "settings.toml"), "sample_data = true\n");
const app = spawn(program, { env: { ...process.env, SIGNAL_DESK_DATA: data }, stdio: ["ignore", "inherit", "pipe"] });
let output = "";
let ended;
app.stderr.on("data", (d) => (output += d));
app.on("error", (e) => (ended = e.message));
app.on("exit", (code, signal) => (ended ??= `exit ${code ?? signal}`));

const loaded = () => output.includes("[signal-desk] sent the settings");
for (let i = 0; i < 120 && !loaded() && !ended; i++) await sleep(500);
const ok = loaded();
if (ok) await sleep(5000); // to draw it

const powershell = `Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$s = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$b = New-Object System.Drawing.Bitmap $s.Width, $s.Height
[System.Drawing.Graphics]::FromImage($b).CopyFromScreen($s.Location, [System.Drawing.Point]::Empty, $s.Size)
$b.Save("${shot}")`;
const [tool, args] = {
  darwin: ["screencapture", ["-x", shot]],
  win32: ["powershell", ["-NoProfile", "-Command", powershell]],
  linux: ["import", ["-window", "root", shot]],
}[process.platform];
if (shot && spawnSync(tool, args, { stdio: "inherit" }).status !== 0) console.warn("no screenshot");

const crashed = ok && ended;
app.kill();
console.log(output.trim());
if (!ok || crashed) {
  console.error(`error: ${crashed ? "the app ended early" : "the page did not get the settings"} (${ended ?? "still running"})`);
  process.exit(1);
}
