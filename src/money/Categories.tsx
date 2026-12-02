import { useEffect, useId, useState, type FormEvent, type ReactNode } from "react";
import { type CategoryRow, commands } from "../bindings";
import { ConfirmRemove, ListPage, ListPanel, Panel, Row, Section } from "../settings/Page";
import { categoryGroups, chosenOf, directionLabel, renamed } from "../settings/steps";
import { Button, Dialog, EmptyState, Failure, List, ListRow, LoadingRows, Segmented, TextField, type Step } from "../ui";

// The categories of #25, a page of Einstellungen since #49: rename, remove and add, each sent to the core at once.
// Since #165 they are a list (rule 6) with the editor of the chosen one beside it, as the owner chose in #164: the
// list in the groups Ausgaben and Einnahmen, the editor with the name, the kind and "Entfernen …", adding by the
// button of the bar at every size. No count of bookings and no share stands here.

type Refusal = { at: number | "add"; text: string };

export function CategoriesPage() {
  const [categories, setCategories] = useState<CategoryRow[] | null>(null);
  const [chosen, setChosen] = useState<number | null>(null);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<CategoryRow | null>(null);
  /** The list could not be read: said where it would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, at the editor of the category or at "Kategorie hinzufügen". */
  const [error, setError] = useState<Refusal | null>(null);

  const load = () => {
    void commands.listCategories().then((result) => {
      if (result.status === "ok") setCategories(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);

  const run = async (at: number | "add", call: () => ReturnType<typeof commands.listCategories>) => {
    const result = await call();
    if (result.status === "ok") {
      setCategories(result.data);
      setError(null);
      return result.data;
    }
    setError({ at, text: result.error.message });
    return null;
  };
  const add = async (name: string, direction: string) => {
    const before = new Set((categories ?? []).map((category) => category.id));
    const rows = await run("add", () => commands.addCategory(name, direction));
    if (rows === null) return;
    setAdding(false);
    // The new category is the one to look at next.
    setChosen(rows.find((category) => !before.has(category.id))?.id ?? chosen);
  };
  const closeAdding = () => {
    setAdding(false);
    setError((before) => (before?.at === "add" ? null : before));
  };

  return (
    <CategoriesView
      categories={categories}
      unread={unread}
      chosen={chosen}
      error={error}
      onChoose={setChosen}
      onRetry={load}
      onRename={(category, name) => void run(category.id, () => commands.renameCategory(category.id, name))}
      onRemove={setRemoving}
      onAdd={() => setAdding(true)}
    >
      <AddCategory open={adding} failure={error?.at === "add" ? error.text : null} onClose={closeAdding} onAdd={(name, direction) => void add(name, direction)} />
      <ConfirmRemove
        open={removing !== null}
        title="Kategorie entfernen?"
        goes={[`Die Kategorie ${removing?.name ?? ""}`]}
        stays={["Ihre Buchungen und Partner, ohne Kategorie"]}
        onCancel={() => setRemoving(null)}
        onRemove={() => {
          const category = removing;
          setRemoving(null);
          if (category) void run(category.id, () => commands.removeCategory(category.id));
        }}
      />
    </CategoriesView>
  );
}

type ViewProps = {
  /** `null` while the list loads. */
  categories: CategoryRow[] | null;
  unread: string | null;
  chosen: number | null;
  error: Refusal | null;
  onChoose: (category: number) => void;
  onRetry: () => void;
  onRename: (category: CategoryRow, name: string) => void;
  onRemove: (category: CategoryRow) => void;
  onAdd: () => void;
  /** The dialogs of the page. */
  children?: ReactNode;
  step?: Step;
};

/** What the page shows for what it holds, without the core: the list, and the editor of the chosen category beside it. */
export function CategoriesView({ categories, unread, chosen, error, onChoose, onRetry, onRename, onRemove, onAdd, children, step }: ViewProps) {
  const selected = chosenOf(categories ?? [], chosen);
  const addButton = (kind: "primary" | "secondary") => (
    <Button kind={kind} icon="plus" onClick={onAdd}>
      Kategorie hinzufügen …
    </Button>
  );
  return (
    <ListPage
      id="kategorien"
      step={step}
      actions={addButton("primary")}
      list={
        <ListPanel label="Kategorien">
          {unread && categories === null ? (
            <div className="flex flex-col items-start gap-2 px-4 py-3">
              <Failure text={unread} />
              <Button size="small" onClick={onRetry}>
                Erneut versuchen
              </Button>
            </div>
          ) : categories === null ? (
            <LoadingRows loading rows={8} density="dense" />
          ) : categories.length === 0 ? (
            <EmptyState icon="tag" title="Noch keine Kategorien" actions={addButton("secondary")} className="py-9" />
          ) : (
            <List label="Kategorien">
              {categoryGroups(categories).map((group) => (
                <div key={group.title} role="group" aria-label={group.title} className="flex flex-col gap-px">
                  <div aria-hidden className="px-2.5 pt-3 pb-1 text-small text-fg-muted">
                    {group.title}
                  </div>
                  {group.rows.map((category) => (
                    <ListRow key={category.id} title={category.name} selected={category.id === selected?.id} onSelect={() => onChoose(category.id)} />
                  ))}
                </div>
              ))}
            </List>
          )}
        </ListPanel>
      }
      editor={selected && <CategoryEditor key={`${selected.id}:${selected.name}`} category={selected} failure={error?.at === selected.id ? error.text : null} onRename={(name) => onRename(selected, name)} onRemove={() => onRemove(selected)} />}
    >
      {children}
    </ListPage>
  );
}

/** The editor of one category: its name in a field that sends the new name when it is left, its kind, and removing it. */
function CategoryEditor({ category, failure, onRename, onRemove }: { category: CategoryRow; failure: string | null; onRename: (name: string) => void; onRemove: () => void }) {
  const [name, setName] = useState(category.name);
  const commit = () => {
    const next = renamed(category.name, name);
    if (next !== null) onRename(next);
    // An emptied field takes the name back, a category is never without one.
    else if (name.trim() === "") setName(category.name);
  };
  return (
    <>
      <Section title="Kategorie">
        <Panel>
          <Row name="Name">
            <TextField
              label="Name"
              hideLabel
              value={name}
              onChange={setName}
              onBlur={commit}
              onKeyDown={(event) => {
                if (event.key === "Enter") event.currentTarget.blur();
              }}
              className="w-70 max-w-full"
            />
          </Row>
          <Row name="Art">{directionLabel(category.direction)}</Row>
        </Panel>
        <Failure text={failure} className="px-4" />
      </Section>
      <Panel>
        <Row name="Kategorie entfernen">
          <Button icon="trash" onClick={onRemove}>
            Entfernen …
          </Button>
        </Row>
      </Panel>
    </>
  );
}

/** "Kategorie hinzufügen": one short input, its name and whether it is money out or in (rule 18). */
function AddCategory({ open, failure, onClose, onAdd }: { open: boolean; failure: string | null; onClose: () => void; onAdd: (name: string, direction: string) => void }) {
  const formId = useId();
  const [name, setName] = useState("");
  const [direction, setDirection] = useState<"out" | "in">("out");
  // Each time it opens it starts empty.
  useEffect(() => {
    if (open) {
      setName("");
      setDirection("out");
    }
  }, [open]);
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (name.trim() !== "") onAdd(name, direction);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Kategorie hinzufügen"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button type="submit" form={formId} kind="primary" icon="plus" disabled={name.trim() === ""}>
            Hinzufügen
          </Button>
        </>
      }
    >
      <form id={formId} onSubmit={submit} className="flex flex-col gap-4">
        <TextField label="Name" value={name} onChange={setName} />
        <div className="flex flex-col gap-1">
          <span className="text-small font-medium text-fg-muted">Art</span>
          <span className="flex">
            <Segmented
              label="Art"
              value={direction}
              onChange={setDirection}
              options={[
                { value: "out", label: "Ausgabe" },
                { value: "in", label: "Einnahme" },
              ]}
            />
          </span>
        </div>
        <Failure text={failure} />
      </form>
    </Dialog>
  );
}
