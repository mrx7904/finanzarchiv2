// The browser the check of the views drives: the Edge or Chrome of the system, or the Chrome for Testing that
// Playwright keeps in its cache, over the DevTools protocol, so no package is added.
import { existsSync, readdirSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";

/** The folders Playwright keeps its browsers in: the one `PLAYWRIGHT_BROWSERS_PATH` names, and its cache on each system. */
export function cachesOf(env, home) {
  const caches = [path.join(home, "Library/Caches/ms-playwright"), path.join(home, ".cache/ms-playwright"), path.join(home, "AppData/Local/ms-playwright")];
  return env.PLAYWRIGHT_BROWSERS_PATH ? [env.PLAYWRIGHT_BROWSERS_PATH, ...caches] : caches;
}

/** The Chrome for Testing that Playwright keeps in `caches`, newest first, on a machine without Chrome or Edge. */
export function playwrightChromes(caches) {
  return caches.flatMap((cache) => {
    if (!existsSync(cache)) return [];
    return readdirSync(cache)
      .filter((name) => /^chromium-\d+$/.test(name))
      .sort((a, b) => Number(b.split("-")[1]) - Number(a.split("-")[1]))
      .flatMap((name) => [
        path.join(cache, name, "chrome-mac-arm64/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        path.join(cache, name, "chrome-mac/Google Chrome for Testing.app/Contents/MacOS/Google Chrome for Testing"),
        path.join(cache, name, "chrome-linux64/chrome"),
        path.join(cache, name, "chrome-linux/chrome"),
        path.join(cache, name, "chrome-win64/chrome.exe"),
        path.join(cache, name, "chrome-win/chrome.exe"),
      ]);
  });
}

export function browserPath() {
  const candidates = [
    process.env.CHECK_VIEWS_BROWSER,
    "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Microsoft/Edge/Application/msedge.exe",
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ...playwrightChromes(cachesOf(process.env, homedir())),
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
  ].filter(Boolean);
  return candidates.find((candidate) => existsSync(candidate));
}

/** The arguments the browser starts with. Chromium will not start as root with its sandbox, as in a container. */
export function launchArguments({ port, profile, root }) {
  const sandbox = root ? ["--no-sandbox"] : [];
  return ["--headless=new", ...sandbox, `--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, "--no-first-run", "about:blank"];
}

/** The value of an answer of `Runtime.evaluate`. An error of the page is thrown, so the probe that asked fails. */
export function pageValue(answer) {
  if (answer.exceptionDetails) {
    const { exception, text } = answer.exceptionDetails;
    throw new Error(`the page failed: ${exception?.description ?? text}`);
  }
  return answer.result.value;
}

/** A small client of the DevTools protocol over the WebSocket of Node. */
export async function connect(url) {
  const socket = new WebSocket(url);
  await new Promise((resolve, reject) => {
    socket.addEventListener("open", resolve, { once: true });
    socket.addEventListener("error", reject, { once: true });
  });
  let next = 0;
  const waiting = new Map();
  const listeners = new Set();
  socket.addEventListener("message", (event) => {
    const message = JSON.parse(String(event.data));
    if (message.id && waiting.has(message.id)) {
      const { resolve, reject } = waiting.get(message.id);
      waiting.delete(message.id);
      if (message.error) reject(new Error(message.error.message));
      else resolve(message.result);
    } else for (const listener of listeners) listener(message);
  });
  return {
    send(method, params = {}) {
      next += 1;
      const id = next;
      socket.send(JSON.stringify({ id, method, params }));
      return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
    },
    once(method) {
      return new Promise((resolve) => {
        const listener = (message) => {
          if (message.method === method) {
            listeners.delete(listener);
            resolve(message.params);
          }
        };
        listeners.add(listener);
      });
    },
    close: () => socket.close(),
  };
}

export const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
