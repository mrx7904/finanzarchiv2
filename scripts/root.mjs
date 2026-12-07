import path from "node:path";
import { fileURLToPath } from "node:url";

export const ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

/** Whether the module of `meta` was started as a command, not imported by another module or a test. */
export function isCommand(meta) {
  return Boolean(process.argv[1]) && path.resolve(process.argv[1]) === fileURLToPath(meta.url);
}
