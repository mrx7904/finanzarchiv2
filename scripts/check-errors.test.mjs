import { describe, expect, it } from "vitest";
import { uncheckedCalls } from "./check-errors.mjs";

/** A comment long enough that what stands before it lies further than 80 characters before the call. */
const LONG_COMMENT = "    // the chats of the sidebar, the newest first, in the order the core wrote them into the archive";

describe("the step that holds every call of a command to its failure", () => {
  it("sees the const of a call that stands further than 80 characters before it", () => {
    const text = ["export async function load(): Promise<void> {", "  const chats =", LONG_COMMENT, "    await commands.listChats();", '  if (chats.status === "error") return;', "}", ""].join("\n");

    expect(uncheckedCalls(text)).toEqual([]);
  });

  it("sees the helper a call is handed to further than 80 characters before it", () => {
    const text = ["export function load(): void {", "  run(", LONG_COMMENT, "    () => commands.listChats(),", "  );", "}", ""].join("\n");

    expect(uncheckedCalls(text)).toEqual([]);
  });

  it("names a call whose answer is kept and never read for its failure", () => {
    const text = ["export async function load(): Promise<number> {", "  const chats =", LONG_COMMENT, "    await commands.listChats();", '  return chats.status === "ok" ? chats.data.length : 0;', "}", ""].join("\n");

    expect(uncheckedCalls(text)).toEqual([{ line: 4, command: "listChats" }]);
  });

  it("does not take the const of the statement before for the call", () => {
    const text = ["export async function load(): Promise<void> {", "  const count = 1;", "  await commands.listChats();", "}", ""].join("\n");

    expect(uncheckedCalls(text)).toEqual([{ line: 3, command: "listChats" }]);
  });
});
