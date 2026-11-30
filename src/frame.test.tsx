// What the frame of #44 gives a view.
import { readFileSync } from "node:fs";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { searchEntries } from "./App";
import { AppShell } from "./ui";

const app = readFileSync("src/App.tsx", "utf8");

describe("the frame", () => {
  it("lists only the views that are built and no line about a healthy archive", () => {
    expect(app).not.toContain("Das Archiv ist bereit");
    expect(app).not.toContain("<Intake />");
    const views = searchEntries({ findings: null, go: () => undefined, openDocument: () => undefined, openBookings: () => undefined, openBooking: () => undefined, openSettings: () => undefined, back: null })
      .filter((entry) => entry.group === "Ansichten")
      .map((entry) => entry.label);
    expect(views).toEqual(["Start", "Prüfen", "Dokumente", "Konten", "Auswertungen", "Steuern", "Chat", "Einstellungen"]);
  });

  it("shows the arrow back only while there is a way back", () => {
    const without = renderToStaticMarkup(<AppShell path={[{ label: "Dokumente" }]} system="mac">x</AppShell>);
    expect(without).not.toContain('aria-label="Zurück"');
    const withBack = renderToStaticMarkup(
      <AppShell path={[{ label: "Dokumente" }]} system="mac" onBack={() => undefined}>
        x
      </AppShell>,
    );
    expect(withBack).toContain('aria-label="Zurück"');
  });

  it("shows what the core found and opens each in its view (#80)", () => {
    const openDocument = vi.fn();
    const openBookings = vi.fn();
    const openBooking = vi.fn();
    const openParty = vi.fn();
    const entries = searchEntries({
      findings: {
        documents: [{ id: 4, name: "Rechnung Beispiel Musik", detail: null }],
        accounts: [{ id: 2, name: "Girokonto", detail: "DE89370400440532013000" }],
        parties: [{ id: 7, name: "Beispiel Markt", detail: "12 Buchungen" }],
        bookings: [{ id: 9, name: "Beispiel Markt", detail: "03.11.2026 · -34,12 €" }],
      },
      go: () => undefined,
      openDocument,
      openBookings,
      openBooking,
      openParty,
      openSettings: () => undefined,
      back: () => undefined,
    });
    expect(entries.map((entry) => entry.group)).toEqual(expect.arrayContaining(["Ansichten", "Aktionen", "Dokumente", "Konten", "Partner", "Buchungen"]));
    // The field's filter lets every hit of the core through, whatever matched there.
    expect(entries.filter((entry) => entry.id.includes(":") && !entry.id.startsWith("view") && !entry.id.startsWith("action") && !entry.id.startsWith("settings")).every((entry) => entry.found)).toBe(true);
    entries.find((entry) => entry.id === "document:4")?.onSelect();
    expect(openDocument).toHaveBeenCalledWith(4);
    entries.find((entry) => entry.id === "party:7")?.onSelect();
    expect(openParty).toHaveBeenCalledWith(7, "Beispiel Markt");
    entries.find((entry) => entry.id === "account:2")?.onSelect();
    expect(openBookings).toHaveBeenCalledWith({ id: 2, name: "Girokonto" }, "");
    // A booking found leads to that booking, not to the bookings of its party (#58).
    entries.find((entry) => entry.id === "booking:9")?.onSelect();
    expect(openBooking).toHaveBeenCalledWith(9);
    expect(entries.some((entry) => entry.id === "action:back")).toBe(true);
  });
});
