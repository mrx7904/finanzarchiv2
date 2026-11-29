// #59: an answer that is overtaken does not count, and a failure is read, never dropped.
import { describe, expect, it } from "vitest";
import { dataOr, firstFailure, newest } from "./answers";

const answer = <T,>(data: T, after: number) => new Promise<{ status: "ok"; data: T }>((resolve) => setTimeout(() => resolve({ status: "ok", data }), after));

describe("answers of the core (#59)", () => {
  it("show the newer of two requests answered in the wrong order", async () => {
    const requests = newest();
    let screen = "";
    const load = async (text: string, after: number) => {
      const isNewest = requests.begin();
      const result = await answer(`Buchungen zu ${text}`, after);
      if (isNewest()) screen = result.data;
    };
    // The search for "Mie" is asked first and answered last.
    await Promise.all([load("Mie", 40), load("Miete", 5)]);
    expect(screen).toBe("Buchungen zu Miete");
  });

  it("give the data or hand the message on", () => {
    const failed: string[] = [];
    expect(dataOr({ status: "ok", data: 3 }, (message) => failed.push(message))).toBe(3);
    expect(dataOr({ status: "error", error: { kind: "internal", message: "Die Liste ließ sich nicht laden." } }, (message) => failed.push(message))).toBeNull();
    expect(failed).toEqual(["Die Liste ließ sich nicht laden."]);
  });

  it("name the first part that failed", () => {
    expect(firstFailure({ status: "ok" }, { status: "ok" })).toBeNull();
    expect(firstFailure({ status: "ok" }, { status: "error", error: { kind: "internal", message: "Erst" } }, { status: "error", error: { kind: "internal", message: "Dann" } })).toBe("Erst");
  });
});
