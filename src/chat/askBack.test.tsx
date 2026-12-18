import { describe, expect, it } from "vitest";
import type { ChatChoice, ChatMessageRow } from "../bindings";
import { chosenLine, countLine, firstPicking, otherToggled, ownTextOf, replyOf, sendable, sidesOf, toggled, withOther } from "./askBackLogic";
import { talkHtml } from "./talkHtml";

const owner = (id: number, text: string, of: Partial<ChatMessageRow> = {}): ChatMessageRow => ({ id, role: "owner", text, sources: [], askedAt: "2026-12-17T10:00:00Z", steps: [], proofs: [], checked: 0, breakdowns: 0, thinking: "", parts: [{ kind: "text", text }], choices: [], choosing: null, chosen: null, replyTo: null, reading: null, model: "", inPlaceOf: null, way: { ms: 0, loadedMs: null, corrected: [], replaced: [], depth: null }, ...of });
const archive = (id: number, text: string, of: Partial<ChatMessageRow> = {}): ChatMessageRow => owner(id, text, { role: "archive", ...of });
const choice = (label: string, of: Partial<ChatChoice> = {}): ChatChoice => ({ label, detail: "", count: null, amount: null, by: "app", preselected: false, ...of });

const parties = [choice("Beispiel Energie GmbH", { detail: "Strom", count: 26, amount: "Ausgaben 1.152,00 €, Einnahmen 84,00 €", preselected: true }), choice("Beispiel Energie Netz", { detail: "Netzentgelt", count: 2, amount: "Ausgaben 96,00 €" })];
const subjects = [choice("Kategorie Auto und Tanken", { count: 31, amount: "Ausgaben 1.420,80 €", preselected: true }), choice("Muster Kfz-Versicherung", { detail: "in Versicherungen", count: 1, amount: "Ausgaben 486,00 €" }), choice("Werkstatt Beispiel", { detail: "in Sonstige Ausgaben", count: 2, amount: "Ausgaben 312,40 €" })];
const asked = owner(1, "Was ging an Beispiel Energie?");
const oneCard = (of: Partial<ChatMessageRow> = {}) => archive(2, "„Beispiel Energie“ passt auf zwei Partner. Welchen Partner meinst du?", { choices: parties, choosing: "one", ...of });
const severalCard = archive(2, "Für das Auto gibt es keine eigene Kategorie.", { choices: subjects, choosing: "several" });

/** The card of a talk, from its opening tag to its end. */
const cardOf = (html: string) => html.slice(html.indexOf('aria-label="Rückfrage"'), html.indexOf("</section>", html.indexOf('aria-label="Rückfrage"')));
/** The owner's messages as the talk draws them. */
const bubbles = (html: string) => [...html.matchAll(/<p class="max-w-\[80%\] self-end[^"]*">([^<]*)<\/p>/g)].map((bubble) => bubble[1]);

describe("a question back with one choice", () => {
  it("ticks only the first preselected choice, and a click takes the place of the one ticked", () => {
    const state = firstPicking([...parties, choice("Dritte", { preselected: true })], "one");
    expect(state.picked).toEqual([0]);
    expect(toggled(state, 1, "one").picked).toEqual([1]);
    expect(otherToggled(state, "one")).toEqual({ picked: [], otherOn: true, other: "" });
  });

  it("draws radios with the preselected one ticked, what each holds, Andere with its field and Auswahl senden", () => {
    const card = cardOf(talkHtml({ messages: [asked, oneCard()] }));
    expect(card).toContain("Eine wählen");
    expect(card.match(/type="radio"/g)).toHaveLength(3);
    expect(card).toMatch(/type="radio"[^>]*checked=""/);
    expect(card).toContain("26 Buchungen");
    expect(card).toContain(">Einnahmen</span>");
    expect(card).toContain(">84,00 €</span>");
    expect(card).toContain("Netzentgelt");
    expect(card).toContain("Andere");
    expect(card).toContain('placeholder="Was meinst du?"');
    expect(card).toContain("Auswahl senden");
    expect(card).not.toContain("gewählt");
  });

  it("draws a choice the model wrote as a choice of the card", () => {
    const byTheModel = ["Die Kategorie Auto", "Alles mit dem Wort Auto"].map((label) => choice(label, { by: "model" }));
    const card = cardOf(talkHtml({ messages: [asked, oneCard({ choices: byTheModel })] }));
    expect(card).toContain("Die Kategorie Auto");
    expect(card.match(/type="radio"/g)).toHaveLength(3);
  });
});

describe("a question back with several choices", () => {
  it("turns a choice over and counts the ticked ones without Andere", () => {
    const state = firstPicking(subjects, "several");
    expect(state.picked).toEqual([0]);
    const more = otherToggled(toggled(toggled(state, 2, "several"), 1, "several"), "several");
    expect(more.picked).toEqual([0, 1, 2]);
    expect(countLine(toggled(more, 0, "several"), subjects)).toBe("2 von 3 gewählt");
  });

  it("draws checkboxes with the preselected ones ticked and how many of all are ticked", () => {
    const card = cardOf(talkHtml({ messages: [asked, severalCard] }));
    expect(card).toContain("Mehrere wählen");
    expect(card.match(/type="checkbox"/g)).toHaveLength(4);
    expect(card.match(/checked=""/g)).toHaveLength(1);
    expect(card).toContain("1 von 3 gewählt");
    expect(card).toContain("1 Buchung<");
    expect(card).toContain('placeholder="Was gehört noch dazu?"');
  });
});

describe("what a choice holds", () => {
  it("stands as a line for each side, and an amount without a side alone", () => {
    expect(sidesOf("Ausgaben 2.900,00 €, Einnahmen 3.000,00 €")).toEqual([{ side: "Ausgaben", amount: "2.900,00 €" }, { side: "Einnahmen", amount: "3.000,00 €" }]);
    expect(sidesOf("119,00 €")).toEqual([{ side: "", amount: "119,00 €" }]);
  });
});

describe("Andere with a text", () => {
  it("ticks Andere as the text is typed, for one choice in place of the choices", () => {
    expect(withOther(firstPicking(parties, "one"), "die Netz-Firma", "one")).toEqual({ picked: [], otherOn: true, other: "die Netz-Firma" });
    expect(withOther(firstPicking(subjects, "several"), "Parkhaus", "several")).toEqual({ picked: [0], otherOn: true, other: "Parkhaus" });
  });

  it("sends the text trimmed beside the choices, and no text where Andere is not ticked", () => {
    const typed = withOther(firstPicking(subjects, "several"), " Parkhaus ", "several");
    expect(replyOf(2, typed)).toEqual({ message: 2, chosen: [0], other: "Parkhaus" });
    expect(replyOf(2, otherToggled(typed, "several"))).toEqual({ message: 2, chosen: [0], other: "" });
  });

  it("may be sent with a choice or a text, never with neither", () => {
    expect(sendable({ picked: [], otherOn: false, other: "" })).toBe(false);
    expect(sendable({ picked: [], otherOn: true, other: "  " })).toBe(false);
    expect(sendable({ picked: [], otherOn: true, other: "Parkhaus" })).toBe(true);
    expect(sendable({ picked: [1], otherOn: false, other: "" })).toBe(true);
  });
});

describe("a question back that was sent", () => {
  it("names what was chosen, a shared label with its detail, and an ask on without a choice", () => {
    expect(chosenLine(subjects, { picked: [0, 2], other: "" })).toBe("Gewählt: Kategorie Auto und Tanken, Werkstatt Beispiel");
    expect(chosenLine(subjects, { picked: [1], other: "nur 2025" })).toBe("Gewählt: Muster Kfz-Versicherung, „nur 2025“");
    expect(chosenLine([choice("Beispiel Laden", { detail: "Lebensmittel" }), choice("Beispiel Laden", { detail: "Drogerie" })], { picked: [1], other: "" })).toBe("Gewählt: Beispiel Laden (Drogerie)");
    expect(chosenLine(subjects, { picked: [], other: "" })).toBe("Ohne Auswahl weitergefragt");
  });

  it("shows its choice and cannot be sent again when the chat is opened anew", () => {
    const card = cardOf(talkHtml({ messages: [asked, oneCard({ chosen: { picked: [1], other: "" } }), owner(3, "Gemeint: Beispiel Energie Netz", { replyTo: 2 })] }));
    expect(card).toContain('data-asked-back="sent"');
    expect(card).toContain("Gewählt: Beispiel Energie Netz");
    expect(card).toMatch(/<fieldset disabled=""/);
    expect(card).not.toContain("Auswahl senden");
    const ticked = [...card.matchAll(/<label[^>]*><input type="radio"[^>]*>/g)].map((row) => row[0].includes('checked=""'));
    // "Andere" stands no more where nothing was written in it.
    expect(ticked).toEqual([false, true]);
  });

  it("keeps the text of Andere ticked in its field", () => {
    const card = cardOf(talkHtml({ messages: [asked, oneCard({ chosen: { picked: [], other: "die Netz-Firma" } }), owner(3, "die Netz-Firma", { replyTo: 2 })] }));
    expect(card).toContain('value="die Netz-Firma"');
    expect(card).toContain("Gewählt: „die Netz-Firma“");
    expect(card.match(/checked=""/g)).toHaveLength(1);
  });
});

describe("where the question back stands", () => {
  it("stands in the answer's column under its sentence, never in the owner's message", () => {
    const html = talkHtml({ messages: [asked, oneCard()] });
    const answerAt = html.indexOf('aria-label="Antwort');
    expect(html.indexOf("Welchen Partner meinst du?", answerAt)).toBeLessThan(html.indexOf('aria-label="Rückfrage"'));
    expect(html.indexOf('aria-label="Rückfrage"')).toBeGreaterThan(answerAt);
    expect(bubbles(html)).toEqual(["Was ging an Beispiel Energie?"]);
  });

  it("draws no message of the owner for a reply of choices alone", () => {
    const html = talkHtml({ messages: [asked, oneCard({ chosen: { picked: [0], other: "" } }), owner(3, "Gemeint: Beispiel Energie GmbH", { replyTo: 2 }), archive(4, "An Beispiel Energie GmbH gingen 1.152,00 €.")] });
    expect(bubbles(html)).toEqual(["Was ging an Beispiel Energie?"]);
    expect(html).not.toContain("Gemeint:");
  });

  it("draws the text of Andere as the owner's own message after the card", () => {
    const html = talkHtml({ messages: [asked, oneCard({ chosen: { picked: [0], other: "nur 2026" } }), owner(3, "Gemeint: Beispiel Energie GmbH. nur 2026", { replyTo: 2 })] });
    expect(bubbles(html)).toEqual(["Was ging an Beispiel Energie?", "nur 2026"]);
    expect(html.indexOf(">nur 2026</p>")).toBeGreaterThan(html.indexOf('aria-label="Rückfrage"'));
  });

  it("takes the owner's own text of a reply from its card, and none from a sentence of choices without one", () => {
    expect(ownTextOf(owner(3, "Parkhaus", { replyTo: 2 }), oneCard({ chosen: { picked: [], other: "Parkhaus" } }))).toBe("Parkhaus");
    expect(ownTextOf(owner(3, "Gemeint: Beispiel Energie GmbH", { replyTo: 2 }), undefined)).toBe("");
  });
});

describe("the reading an answer took", () => {
  const reading = { taken: "Sommer als Juni bis August 2026", offers: [{ label: "Juli bis September", question: "Und für Juli bis September 2026?" }, { label: "Sommer 2025", question: "Und für Juni bis August 2025?" }] };

  it("is named under the answer with one button per other reading, and no question back", () => {
    const html = talkHtml({ messages: [owner(1, "Wie viel habe ich im Sommer ausgegeben?"), archive(2, "Von Juni bis August 2026 hast du 4.812,30 € ausgegeben.", { reading })] });
    expect(html).toContain("Gelesen als Sommer als Juni bis August 2026 · Anders gemeint?");
    expect(html).toMatch(/<button[^>]*title="Und für Juli bis September 2026\?"[^>]*>Juli bis September<\/button>/);
    expect(html).toMatch(/<button[^>]*>Sommer 2025<\/button>/);
    expect(html).not.toContain('aria-label="Rückfrage"');
  });

  it("offers nothing more where it has no other reading", () => {
    const html = talkHtml({ messages: [archive(2, "2026 waren es 4.812,30 €.", { reading: { taken: "das Jahr als 2026", offers: [] } })] });
    expect(html).toContain("Gelesen als das Jahr als 2026<");
    expect(html).not.toContain("Anders gemeint?");
  });
});
