import { describe, expect, it } from "vitest";
import { chatAnswers } from "./chat";
import { playedIn } from "./chatPlay";

type Kept = { id: number; chosen?: unknown };
const cardOf = (chat: number) => ((chatAnswers.chat_messages?.({ chat }) ?? []) as Kept[]).find((row) => row.id === 2);

describe("a question back of the dev answers", () => {
  it("stays open while no message of the owner follows it, and is closed with nothing picked once one does", () => {
    expect(cardOf(3)?.chosen).toBeNull();
    playedIn[3] = [{ id: 100, role: "owner", text: "Und die Miete?", choices: [] }];
    expect(cardOf(3)?.chosen).toEqual({ picked: [], other: "" });
    delete playedIn[3];
  });
});
