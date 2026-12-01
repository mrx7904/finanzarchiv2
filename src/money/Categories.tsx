import { useEffect, useState } from "react";
import { type CategoryRow, commands } from "../bindings";
import { EmptyPanel, LoadFailure, LoadingPanel, Page, Panel, Row, Section } from "../settings/Page";
import { Button, Failure, SelectField, TextField } from "../ui";

// The categories of #25, a page of Einstellungen since #49: rename, remove and add, each sent to the core at once.
// Since #114 the spending and the income stand apart under their names, a name is its own field without a label
// repeated on every row, and a refusal stands at the row it concerns.
export function CategoriesPage() {
  const [categories, setCategories] = useState<CategoryRow[] | null>(null);
  const [names, setNames] = useState<Record<number, string>>({});
  const [added, setAdded] = useState("");
  const [direction, setDirection] = useState("out");
  /** The list could not be read: said where it would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, at the row of the category or at "Neue Kategorie". */
  const [error, setError] = useState<{ at: number | "add"; text: string } | null>(null);

  const take = (rows: CategoryRow[]) => {
    setCategories(rows);
    setNames(Object.fromEntries(rows.map((row) => [row.id, row.name])));
  };
  const load = () => {
    void commands.listCategories().then((result) => {
      if (result.status === "ok") take(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);

  const run = async (at: number | "add", call: () => ReturnType<typeof commands.listCategories>) => {
    const result = await call();
    if (result.status === "ok") {
      take(result.data);
      setError(null);
      return true;
    }
    setError({ at, text: result.error.message });
    return false;
  };

  const group = (title: string, rows: CategoryRow[]) =>
    rows.length > 0 && (
      <Section title={`${title} · ${rows.length.toLocaleString("de-DE")}`}>
        <Panel>
          {rows.map((category) => (
            <div key={category.id} className="flex flex-col border-b border-line py-1.5 last:border-b-0">
              <div className="flex items-center gap-2">
                <TextField
                  label={`Name von ${category.name}`}
                  hideLabel
                  value={names[category.id] ?? ""}
                  onChange={(value) => setNames({ ...names, [category.id]: value })}
                  onBlur={() => {
                    if (names[category.id] !== category.name) void run(category.id, () => commands.renameCategory(category.id, names[category.id] ?? ""));
                  }}
                  className="flex-1"
                />
                <Button kind="plain" icon="trash" label={`${category.name} entfernen`} title={`${category.name} entfernen`} onClick={() => void run(category.id, () => commands.removeCategory(category.id))} />
              </div>
              <Failure text={error?.at === category.id ? error.text : null} className="pt-1" />
            </div>
          ))}
        </Panel>
      </Section>
    );

  return (
    <Page>
      <Section title="Neue Kategorie">
        <form
          onSubmit={(event) => {
            event.preventDefault();
            void run("add", () => commands.addCategory(added, direction)).then((done) => {
              if (done) setAdded("");
            });
          }}
        >
          <Panel>
            <Row name="Name und Art">
              <TextField label="Neue Kategorie" hideLabel value={added} onChange={setAdded} placeholder="Name" className="min-w-40 flex-1 basis-40" />
              <SelectField
                label="Art"
                hideLabel
                value={direction}
                onChange={setDirection}
                options={[
                  { value: "out", label: "Ausgabe" },
                  { value: "in", label: "Einnahme" },
                ]}
                className="w-32"
              />
              <Button type="submit" icon="plus" disabled={added.trim() === ""}>
                Hinzufügen
              </Button>
            </Row>
          </Panel>
        </form>
        <Failure text={error?.at === "add" ? error.text : null} className="px-4" />
      </Section>
      {unread && categories === null ? (
        <LoadFailure text={unread} onRetry={load} />
      ) : categories === null ? (
        <LoadingPanel rows={6} />
      ) : categories.length === 0 ? (
        <EmptyPanel icon="receipt" title="Noch keine Kategorien" hint="Eine Kategorie fasst Buchungen für die Auswertungen zusammen. Oben die erste anlegen." />
      ) : (
        <>
          {group("Ausgaben", categories.filter((category) => category.direction !== "in"))}
          {group("Einnahmen", categories.filter((category) => category.direction === "in"))}
        </>
      )}
    </Page>
  );
}
