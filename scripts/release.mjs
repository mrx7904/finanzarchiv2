#!/usr/bin/env node
/**
 * Builds the installer of this system and uploads it to the GitHub release of its version
 * (knowledge/decision-local-builds.md). No GitHub Actions: each system builds its own.
 *
 *   node scripts/release.mjs            check, build, print the installer and its size
 *   node scripts/release.mjs --upload   the same, then upload to the draft release vX.Y.Z
 *
 * Windows builds the NSIS installer, macOS the dmg for Apple silicon, signed ad hoc. The version
 * is read from src-tauri/tauri.conf.json, the one place it lives. A release is created as a
 * draft, the owner publishes it on GitHub. A second system uploads into the same draft. What
 * fails ends the release with one sentence, and leaves no dmg attached and no folder of the probe.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { isCommand, ROOT } from "./root.mjs";

/** A step that failed: its message is the one sentence the release ends with. */
class ReleaseError extends Error {}

function run(command, args, options = {}) {
  console.log(`> ${command} ${args.join(" ")}`);
  // Only npm and npx are scripts on Windows and need the shell. Everything else runs directly, so an
  // argument with a space (the title of a release, the path of the installer) stays one argument.
  const shell = process.platform === "win32" && ["npm", "npx"].includes(command);
  const result = spawnSync(command, args, { cwd: ROOT, stdio: options.capture ? "pipe" : "inherit", shell, encoding: "utf8" });
  if (result.status !== 0 && !options.mayFail) throw new ReleaseError(`${command} failed, nothing was released`);
  return result;
}

/** The installers of `version` among `names`: the version stands whole, with no figure or point beside it. */
export function installerOf(names, version, extension) {
  const whole = new RegExp(`(?<![\\d.])${version.replaceAll(".", "\\.")}(?![\\d.]*\\d)`);
  return names.filter((name) => name.endsWith(extension) && whole.test(name));
}

function versionOfConfig() {
  const version = JSON.parse(readFileSync(path.join(ROOT, "src-tauri", "tauri.conf.json"), "utf8")).version;
  if (!/^\d+\.\d+\.\d+$/.test(version)) throw new ReleaseError(`The version "${version}" in tauri.conf.json is no x.y.z`);
  return version;
}

function platformOfSystem() {
  const platform = { win32: "windows", darwin: "macos" }[process.platform];
  if (!platform) throw new ReleaseError(`No release for ${process.platform} yet, Linux comes later`);
  return platform;
}

function builtInstaller(platform, version) {
  const [folder, extension] = platform === "windows" ? ["nsis", ".exe"] : ["dmg", ".dmg"];
  const dir = path.join(ROOT, "src-tauri", "target", "release", "bundle", folder);
  const installers = existsSync(dir) ? installerOf(readdirSync(dir), version, extension) : [];
  if (installers.length !== 1) throw new ReleaseError(`Expected one installer of ${version} in ${dir}, found ${installers.length}`);
  return path.join(dir, installers[0]);
}

const pdfsIn = (folder) => readdirSync(folder, { withFileTypes: true }).flatMap((entry) => (entry.isDirectory() ? pdfsIn(path.join(folder, entry.name)) : entry.name.endsWith(".pdf") ? [path.join(folder, entry.name)] : []));

/**
 * The built app binds PDFium and reads PDFs as it is signed (knowledge/decision-pdf.md): started with `--probe-pdf`, it
 * reads every PDF of the generated corpus before any window, archive or hand-over to a running app, and fails on a PDF
 * without a page. On the Mac it is the app copied out of the dmg, as the owner installs it.
 */
function probeBuilt(platform, installer) {
  const corpus = path.join(ROOT, "fixtures", "synthetic");
  const pdfs = existsSync(corpus) ? pdfsIn(corpus) : [];
  if (pdfs.length === 0) throw new ReleaseError("The generated corpus is missing, run npm run corpus first");
  const probeRoot = mkdtempSync(path.join(tmpdir(), "finanzarchiv-release-"));
  try {
    const program = platform === "macos" ? appOutOfDmg(installer, probeRoot) : path.join(ROOT, "src-tauri", "target", "release", "finanzarchiv2.exe");
    run(program, ["--probe-pdf", ...pdfs]);
  } finally {
    rmSync(probeRoot, { recursive: true, force: true });
  }
}

/** Copies the app out of the dmg into `probeRoot` and gives its program. The dmg is detached whatever happens. */
function appOutOfDmg(installer, probeRoot) {
  const mount = path.join(probeRoot, "dmg");
  mkdirSync(mount);
  run("diskutil", ["image", "attach", "--mountOptions", "nobrowse", "--readOnly", "--mountPoint", mount, installer]);
  try {
    const app = readdirSync(mount).find((name) => name.endsWith(".app"));
    if (!app) throw new ReleaseError(`${path.basename(installer)} holds no app, nothing was released`);
    run("ditto", [path.join(mount, app), path.join(probeRoot, app)]);
    return path.join(probeRoot, app, "Contents", "MacOS", "finanzarchiv2");
  } finally {
    if (run("diskutil", ["eject", mount], { mayFail: true }).status !== 0) console.error(`The dmg stays attached at ${mount}, diskutil eject failed`);
  }
}

function uploaded(platform, version, installer) {
  const tag = `v${version}`;
  const commit = run("git", ["rev-parse", "HEAD"], { capture: true }).stdout.trim();
  const exists = run("gh", ["release", "view", tag], { capture: true, mayFail: true }).status === 0;
  if (!exists) {
    run("gh", ["release", "create", tag, "--draft", "--target", commit, "--title", `Finanzarchiv ${version}`, "--notes", `Finanzarchiv ${version}. Gebaut lokal auf ${platform === "windows" ? "Windows" : "macOS"}, ohne GitHub Actions.`]);
  }
  run("gh", ["release", "upload", tag, installer, "--clobber"]);
  console.log(`${path.basename(installer)} liegt im Entwurf ${tag}. Veröffentlicht wird er auf GitHub von Hand.`);
}

function release(upload) {
  const version = versionOfConfig();
  const platform = platformOfSystem();
  if (upload && run("git", ["status", "--porcelain"], { capture: true }).stdout.trim()) {
    throw new ReleaseError("The working tree has changes. A release is built from a committed state only.");
  }
  run("node", [path.join("scripts", "check.mjs")]);
  run("node", [path.join("scripts", "fetch-pdfium.mjs")]);
  run("npx", ["tauri", "build"]);
  const installer = builtInstaller(platform, version);
  probeBuilt(platform, installer);
  const megabytes = (statSync(installer).size / 1024 / 1024).toFixed(1);
  console.log(`Installer: ${installer} (${megabytes} MB)`);
  if (upload) uploaded(platform, version, installer);
}

if (isCommand(import.meta)) {
  try {
    release(process.argv.includes("--upload"));
  } catch (error) {
    if (!(error instanceof ReleaseError)) throw error;
    console.error(error.message);
    process.exit(1);
  }
}
