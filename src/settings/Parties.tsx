import { useCallback, useEffect, useState } from "react";
import { type CategoryRow, type PartyRow, type SpellingRow, commands } from "../bindings";
import type { BookingJump } from "../navigation";
import { Button, ChooseField, Dialog, Failure, List, ListRow, LoadingRows, TextField } from "../ui";
import { categoryMark, findParties, partyCounts } from "./partyRows";
import { useModelMissing } from "../intake/useModelMissing";

// The page "Partner" of Einstellungen (#66, knowledge/decision-parties.md): every party with its category and counts,
// searched by name or spelling. A chosen party shows its spellings with where each was seen, "Umbenennen …", its
// category with who chose it, "Zusammenführen …", "Abtrennen" of a spelling and "Rückgängig" of the last join or
// parting. Every change goes to the core at once, and the evaluations follow.

export function PartiesPage({ onBookings }: { onBookings?: (filter: BookingJump) => void }) {
  const [parties, setParties] = useState<PartyRow[] | null>(null);
  const [categories, setCategories] = useState<CategoryRow[]>([]);
  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<number | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  /** The last join or parting, for "Rückgängig". */
  const [change, setChange] = useState<{ id: number; what: string } | null>(null);
  const modelMissing = useModelMissing();

  const reload = useCallback(async () => {
    const [listed, known] = await Promise.all([commands.listParties(), commands.listCategories()]);
    if (listed.status === "ok") setParties(listed.data);
    if (known.status === "ok") setCategories(known.data);
    setFailure(listed.status === "error" ? listed.error.message : known.status === "error" ? known.error.message : null);
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);

  /** Runs a change and reloads, or shows its failure where the owner acted. */
  const act = async <T,>(call: Promise<{ status: "ok"; data: T } | { status: "error"; error: { message: string } }>): Promise<T | null> => {
    const result = await call;
    if (result.status === "error") {
      setFailure(result.error.message);
      return null;
    }
    setFailure(null);
    await reload();
    return result.data;
  };

  const shown = parties ? findParties(parties, search) : [];
  const selected = parties?.find((party) => party.id === chosen) ?? null;
  return (
    <div className="grid w-full max-w-5xl grid-cols-[minmax(240px,320px)_minmax(0,1fr)] gap-4">
      <section aria-label="Partner" className="flex min-h-0 flex-col gap-2 rounded-panel bg-surface p-3 shadow-panel">
        <TextField label="Suchen" value={search} onChange={setSearch} icon="search" clearable placeholder="Name oder Schreibweise" data-search />
        <span className="text-small text-fg-muted tabular-nums">{parties ? `${shown.length.toLocaleString("de-DE")} Partner` : ""}</span>
        {modelMissing && <span className="text-small text-fg-muted">Kategorien kommen vom lokalen Modell, es fehlt</span>}
        {parties === null ? (
          <LoadingRows loading rows={6} />
        ) : (
          <div className="max-h-[60vh] min-h-0 overflow-y-auto">
            <List label="Partner">
              {shown.map((party) => (
                <ListRow
                  key={party.id}
                  title={party.name}
                  detail={`${categories.find((one) => one.id === party.category)?.name ?? "Ohne Kategorie"} · ${partyCounts(party)}`}
                  selected={party.id === chosen}
                  onSelect={() => setChosen(party.id)}
                />
              ))}
            </List>
          </div>
        )}
      </section>
      <section aria-label="Partner im Einzelnen" className="flex min-w-0 flex-col gap-3">
        <Failure text={failure} />
        {change && (
          <div className="flex items-center justify-between gap-3 rounded-panel bg-surface px-4 py-2 shadow-panel">
            <span className="truncate text-small">{change.what}</span>
            <Button
              size="small"
              kind="plain"
              onClick={() =>
                void act(commands.undoPartyChange(change.id)).then((done) => {
                  if (done !== null) setChange(null);
                })
              }
            >
              Rückgängig
            </Button>
          </div>
        )}
        {selected ? (
          <PartyDetail
            key={selected.id}
            party={selected}
            parties={parties ?? []}
            categories={categories}
            onRename={(name) => act(commands.renameParty(selected.id, name))}
            onCategory={(category) => void act(commands.setPartyCategory(selected.id, category))}
            onMerge={async (other) => {
              const id = await act(commands.mergeParties(other.id, selected.id));
              if (id !== null) setChange({ id, what: `${other.name} in ${selected.name} zusammengeführt` });
            }}
            onSplit={async (spelling) => {
              const id = await act(commands.splitSpelling(spelling.id));
              if (id !== null) setChange({ id, what: `${spelling.spelling} abgetrennt` });
            }}
            onBookings={onBookings ? () => onBookings({ party: selected.id, label: selected.name }) : undefined}
          />
        ) : (
          <p className="pt-6 text-center text-fg-muted">Kein Partner gewählt</p>
        )}
      </section>
    </div>
  );
}

type DetailProps = {
  party: PartyRow;
  parties: PartyRow[];
  categories: CategoryRow[];
  onRename: (name: string) => Promise<unknown>;
  onCategory: (category: number | null) => void;
  onMerge: (other: PartyRow) => Promise<void>;
  onSplit: (spelling: SpellingRow) => Promise<void>;
  onBookings?: () => void;
};

function PartyDetail({ party, parties, categories, onRename, onCategory, onMerge, onSplit, onBookings }: DetailProps) {
  const [spellings, setSpellings] = useState<SpellingRow[] | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(party.name);
  const [merging, setMerging] = useState(false);
  const [other, setOther] = useState("");
  useEffect(() => {
    let current = true;
    void commands.partySpellings(party.id).then((result) => {
      if (!current) return;
      if (result.status === "ok") setSpellings(result.data);
      else setFailed(result.error.message);
    });
    return () => {
      current = false;
    };
  }, [party]);
  const mark = categoryMark(party.categoryBy, party.category);
  const others = parties.filter((one) => one.id !== party.id);
  const otherParty = others.find((one) => String(one.id) === other) ?? null;
  return (
    <div className="flex flex-col gap-4 rounded-panel bg-surface p-4 shadow-panel">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="flex min-w-0 flex-col">
          <span className="text-title font-semibold">{party.name}</span>
          <span className="text-small text-fg-muted tabular-nums">{partyCounts(party)}</span>
        </div>
        <span className="flex flex-wrap gap-1">
          {onBookings && (
            <Button size="small" kind="plain" onClick={onBookings}>
              Buchungen
            </Button>
          )}
          <Button size="small" kind="plain" onClick={() => setRenaming(true)}>
            Umbenennen …
          </Button>
          <Button size="small" kind="plain" disabled={others.length === 0} onClick={() => setMerging(true)}>
            Zusammenführen …
          </Button>
        </span>
      </div>
      <div className="flex items-end gap-3">
        <ChooseField
          label="Kategorie"
          value={party.category === null ? "" : String(party.category)}
          onChange={(value) => onCategory(value === "" ? null : Number(value))}
          options={[{ value: "", label: "Keine" }, { divider: true }, ...categories.map((one) => ({ value: String(one.id), label: one.name }))]}
          className="w-64"
        />
        {mark && <span className="pb-2 text-small text-fg-muted">{mark}</span>}
      </div>
      <section aria-label="Schreibweisen" className="flex flex-col gap-1">
        <h3 className="text-small font-medium text-fg-muted">Schreibweisen</h3>
        <Failure text={failed} />
        {spellings === null && !failed ? <LoadingRows loading rows={2} /> : null}
        {spellings?.map((spelling) => (
          <div key={spelling.id} className="flex min-h-10 items-center gap-3 border-b border-line last:border-b-0">
            <span className="min-w-0 flex-1 truncate">{spelling.spelling}</span>
            <span className="text-small text-fg-muted tabular-nums">{partyCounts(spelling)}</span>
            <Button size="small" kind="plain" disabled={(spellings?.length ?? 0) < 2} onClick={() => void onSplit(spelling)}>
              Abtrennen
            </Button>
          </div>
        ))}
      </section>

      <Dialog
        open={renaming}
        onClose={() => setRenaming(false)}
        size="narrow"
        title="Partner umbenennen"
        actions={
          <>
            <Button onClick={() => setRenaming(false)}>Abbrechen</Button>
            <Button kind="primary" onClick={() => void onRename(name).then(() => setRenaming(false))}>
              Umbenennen
            </Button>
          </>
        }
      >
        <TextField label="Name" value={name} onChange={setName} />
      </Dialog>
      <Dialog
        open={merging}
        onClose={() => setMerging(false)}
        size="narrow"
        title={`Mit ${party.name} zusammenführen`}
        actions={
          <>
            <Button onClick={() => setMerging(false)}>Abbrechen</Button>
            <Button
              kind="primary"
              disabled={otherParty === null}
              onClick={() => {
                if (otherParty) void onMerge(otherParty).then(() => setMerging(false));
              }}
            >
              Zusammenführen
            </Button>
          </>
        }
      >
        <ChooseField label="Partner" value={other} onChange={setOther} options={[{ value: "", label: "Wählen" }, ...others.map((one) => ({ value: String(one.id), label: one.name }))]} />
        {otherParty && <p className="pt-2 text-small text-fg-muted">{`${partyCounts(otherParty)} gehen zu ${party.name}, Name und Kategorie von ${party.name} bleiben`}</p>}
      </Dialog>
    </div>
  );
}
