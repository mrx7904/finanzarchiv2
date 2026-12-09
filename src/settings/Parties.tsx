// The page "Partner" of Einstellungen (knowledge/decision-parties.md): a list of every party, searched by name or
// spelling, with the editor of the chosen one beside it. Every change goes to the core at once, and the evaluations
// follow. The first partner is chosen from the start, so no panel stands empty beside the list.
import { useCallback, useEffect, useState, type ReactNode } from "react";
import { type CategoryRow, type PartyRow, type SpellingRow, commands } from "../bindings";
import type { BookingJump } from "../navigation";
import { Button, ChooseField, Consequences, Dialog, EmptyState, Failure, Icon, List, ListRow, LoadingRows, TextField, type Step } from "../ui";
import { TaxRuleDialog } from "../taxes/TaxRule";
import { ListPage, ListPanel, Panel, Row, Section } from "./Page";
import { categoryMark, findParties, partyListOf, undoEnds } from "./partyRows";
import { chosenOf } from "./steps";

export function PartiesPage({ onBookings }: { onBookings?: (filter: BookingJump) => void }) {
  const { parties, categories, unread, reload } = usePartyList();
  const [search, setSearch] = useState("");
  const [chosen, setChosen] = useState<number | null>(null);
  const { failure, act } = useAct(reload);
  /** The last join or parting, for "Rückgängig". */
  const [change, setChange] = useState<{ id: number; what: string } | null>(null);
  const [renaming, setRenaming] = useState(false);
  const [merging, setMerging] = useState(false);
  const [taxing, setTaxing] = useState(false);
  const shown = parties ? findParties(parties, search) : [];
  const selected = chosenOf(shown, chosen);
  const spellings = useSpellings(selected?.id ?? null, parties);
  const others = (parties ?? []).filter((one) => one.id !== (selected?.id ?? null));
  const undo = async () => {
    if (!change) return;
    // failure: `act` below says the refusal where the owner acted.
    const result = await commands.undoPartyChange(change.id);
    if (undoEnds(result)) setChange(null);
    await act(Promise.resolve(result));
  };
  const split = async (spelling: SpellingRow) => {
    const id = await act(commands.splitSpelling(spelling.id));
    if (id !== null) setChange({ id, what: `${spelling.spelling} abgetrennt` });
  };
  return (
    <PartiesView
      parties={parties}
      shown={shown}
      selected={selected}
      categories={categories}
      search={search}
      onSearch={setSearch}
      onChoose={setChosen}
      unread={unread}
      onRetry={() => void reload()}
      failure={failure}
      change={change?.what ?? null}
      onUndo={() => void undo()}
      spellings={spellings.rows}
      spellingsFailure={spellings.failure}
      onSpellingsRetry={spellings.retry}
      onRename={() => setRenaming(true)}
      onCategory={(category) => {
        if (selected) void act(commands.setPartyCategory(selected.id, category));
      }}
      onMerge={others.length > 0 ? () => setMerging(true) : undefined}
      onTax={() => setTaxing(true)}
      onSplit={split}
      onBookings={onBookings && selected ? () => onBookings({ party: { of: selected.id }, label: selected.name }) : undefined}
    >
      {selected && partyDialogs({ selected, others, renaming, merging, act, setRenaming, setMerging, setChange })}
      {selected && <TaxRuleDialog open={taxing} sender={{ party: selected.id, name: selected.name }} onClose={() => setTaxing(false)} />}
    </PartiesView>
  );
}

type Act = <T>(call: Promise<{ status: "ok"; data: T } | { status: "error"; error: { message: string } }>) => Promise<T | null>;

/** `act` runs a change and reloads, or keeps its refusal in `failure`, shown above the editor where the owner acted. */
function useAct(reload: () => Promise<void>): { failure: string | null; act: Act } {
  const [failure, setFailure] = useState<string | null>(null);
  const act: Act = async (call) => {
    const result = await call;
    if (result.status === "error") {
      setFailure(result.error.message);
      return null;
    }
    setFailure(null);
    await reload();
    return result.data;
  };
  return { failure, act };
}

/** Every party and the categories to choose from, each `null` while it loads or after it failed; `unread` says what could not be read, in the list. */
function usePartyList() {
  const [list, setList] = useState<{ parties: PartyRow[] | null; categories: CategoryRow[] | null; unread: string | null }>({ parties: null, categories: null, unread: null });
  const reload = useCallback(async () => {
    // failure: `partyListOf` keeps nothing of a list that failed and its sentence in `unread`.
    const [listed, known] = await Promise.all([commands.listParties(), commands.listCategories()]);
    setList(partyListOf(listed, known));
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  return { ...list, reload };
}

/** The spellings of the chosen party, `null` while they load, read again after every change of the parties, since a join or a parting moves spellings. */
function useSpellings(selectedId: number | null, parties: PartyRow[] | null) {
  const [spellings, setSpellings] = useState<{ party: number; rows: SpellingRow[] } | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    if (selectedId === null) return;
    let current = true;
    setFailure(null);
    void commands.partySpellings(selectedId).then((result) => {
      if (!current) return;
      if (result.status === "ok") setSpellings({ party: selectedId, rows: result.data });
      setFailure(result.status === "error" ? result.error.message : null);
    });
    return () => {
      current = false;
    };
  }, [selectedId, asked, parties]);
  return { rows: spellings && spellings.party === selectedId ? spellings.rows : null, failure, retry: () => setAsked((times) => times + 1) };
}

type DialogsOf = {
  selected: PartyRow;
  others: PartyRow[];
  renaming: boolean;
  merging: boolean;
  act: Act;
  setRenaming: (open: boolean) => void;
  setMerging: (open: boolean) => void;
  setChange: (change: { id: number; what: string }) => void;
};

function partyDialogs({ selected, others, renaming, merging, act, setRenaming, setMerging, setChange }: DialogsOf) {
  return (
    <>
      <RenameParty
        key={`rename:${selected.id}:${selected.name}`}
        party={selected}
        open={renaming}
        onClose={() => setRenaming(false)}
        onRename={async (name) => {
          await act(commands.renameParty(selected.id, name));
          setRenaming(false);
        }}
      />
      <MergeParty
        key={`merge:${selected.id}`}
        party={selected}
        others={others}
        open={merging}
        onClose={() => setMerging(false)}
        onMerge={async (other) => {
          const id = await act(commands.mergeParties(other.id, selected.id));
          if (id !== null) setChange({ id, what: `${other.name} in ${selected.name} zusammengeführt` });
          setMerging(false);
        }}
      />
    </>
  );
}

type ViewProps = {
  /** `null` while the list loads. */
  parties: PartyRow[] | null;
  /** The parties the search leaves. */
  shown: PartyRow[];
  /** The party the editor shows. */
  selected: PartyRow | null;
  /** `null` while the categories load or after they could not be read. */
  categories: CategoryRow[] | null;
  search: string;
  onSearch: (search: string) => void;
  onChoose: (party: number) => void;
  /** Why the parties or the categories could not be read. */
  unread: string | null;
  onRetry: () => void;
  failure: string | null;
  /** What the last join or parting did, with "Rückgängig" beside it. */
  change: string | null;
  onUndo: () => void;
  /** The spellings of the chosen party, `null` while they load. */
  spellings: SpellingRow[] | null;
  spellingsFailure: string | null;
  onSpellingsRetry: () => void;
  onRename: () => void;
  onCategory: (category: number | null) => void;
  /** Missing while there is no other party to join. */
  onMerge?: (() => void) | undefined;
  onSplit: (spelling: SpellingRow) => void;
  /** "Für die Steuer …": every document of the party within a period. */
  onTax?: (() => void) | undefined;
  onBookings?: (() => void) | undefined;
  children?: ReactNode;
  step?: Step;
};

/** What the page shows for what it holds, without the core: the seam of `pages.test.tsx`. */
export function PartiesView(props: ViewProps) {
  const { search, onSearch, selected, unread, onRetry, children, step } = props;
  return (
    <ListPage
      id="partner"
      step={step}
      list={
        <ListPanel label="Partner" head={<TextField label="Suchen" hideLabel value={search} onChange={onSearch} icon="search" clearable placeholder="Name oder Schreibweise" data-search />}>
          {unread && (
            <div className="flex flex-col items-start gap-2 px-4 py-3">
              <Failure text={unread} />
              <Button size="small" onClick={onRetry}>
                Erneut versuchen
              </Button>
            </div>
          )}
          <PartyList {...props} />
        </ListPanel>
      }
      editor={selected && <PartyEditor {...props} party={selected} />}
      below={selected && <PartySpellings {...props} />}
    >
      {children}
    </ListPage>
  );
}

/** The rows of the list, each with its category, or what stands in their place. A list that failed is said above it, so nothing stands here then. */
function PartyList({ parties, shown, selected, categories, onSearch, onChoose, unread }: ViewProps) {
  if (parties === null) return unread ? null : <LoadingRows loading rows={6} />;
  if (parties.length === 0) return <EmptyState icon="person" title="Noch keine Partner" className="py-9" />;
  if (shown.length === 0) {
    return (
      <EmptyState
        icon="search"
        title="Kein Partner passt"
        actions={
          <Button size="small" onClick={() => onSearch("")}>
            Suche leeren
          </Button>
        }
        className="py-9"
      />
    );
  }
  // Without the categories no party is called "Ohne Kategorie": the failure above says why none is named.
  const categoryName = (party: PartyRow) => categories && (categories.find((one) => one.id === party.category)?.name ?? "Ohne Kategorie");
  return (
    <List label="Partner">
      {shown.map((party) => (
        <ListRow key={party.id} title={party.name} detail={categoryName(party)} selected={party.id === selected?.id} onSelect={() => onChoose(party.id)} />
      ))}
    </List>
  );
}

/** The editor of one partner: rows of a name and its control, the answer of the last change above them (rule 19 of knowledge/decision-views.md). */
function PartyEditor({ party, categories, failure, change, onUndo, onRename, onCategory, onMerge, onTax, onBookings }: ViewProps & { party: PartyRow }) {
  return (
    <>
      {change && (
        <div role="status" className="flex min-h-11 shrink-0 items-center justify-between gap-3 rounded-panel bg-surface py-1.5 pr-2 pl-4 shadow-panel">
          <span title={change} className="min-w-0 truncate text-small text-fg-muted">
            {change}
          </span>
          <Button size="small" kind="plain" onClick={onUndo}>
            Rückgängig
          </Button>
        </div>
      )}
      <Section title="Partner">
        <Panel>
          <Row name="Name">
            <span title={party.name} className="min-w-0 truncate">
              {party.name}
            </span>
            <Button size="small" onClick={onRename}>
              Umbenennen …
            </Button>
          </Row>
          <Row name="Kategorie">
            {categories ? <CategoryChoice party={party} categories={categories} onCategory={onCategory} /> : <span className="text-small text-fg-muted">Nicht geladen</span>}
          </Row>
          <Row name="Zusammenführen">
            <Button size="small" disabled={!onMerge} onClick={onMerge}>
              Partner wählen …
            </Button>
          </Row>
          {onTax && (
            <Row name="Steuer">
              <Button size="small" onClick={onTax}>
                Für die Steuer …
              </Button>
            </Row>
          )}
          {onBookings && (
            <Row name="Buchungen">
              <Button size="small" kind="plain" className="-mr-2" onClick={onBookings}>
                Zeigen
                <Icon name="chevronRight" size={14} className="text-fg-muted" />
              </Button>
            </Row>
          )}
        </Panel>
        <Failure text={failure} className="px-4" />
      </Section>
    </>
  );
}

/** The category of the party with who chose it, and the field to choose another. */
function CategoryChoice({ party, categories, onCategory }: { party: PartyRow; categories: CategoryRow[]; onCategory: (category: number | null) => void }) {
  const mark = categoryMark(party.categoryBy, party.category);
  return (
    <>
      {mark && <span className="shrink-0 text-small text-fg-muted">{mark}</span>}
      <ChooseField
        label="Kategorie"
        hideLabel
        value={party.category === null || party.category === undefined ? "" : String(party.category)}
        onChange={(value) => onCategory(value === "" ? null : Number(value))}
        options={[{ value: "", label: "Keine" }, { divider: true }, ...categories.map((one) => ({ value: String(one.id), label: one.name }))]}
        className="w-55 max-w-full"
      />
    </>
  );
}

/** The spellings the party was seen under, each with "Abtrennen", which makes it a party of its own again. */
function PartySpellings({ spellings, spellingsFailure, onSpellingsRetry, onSplit }: ViewProps) {
  const only = (spellings?.length ?? 0) < 2;
  return (
    <Section title="Schreibweisen">
      {spellingsFailure ? (
        <Panel>
          <div className="flex flex-wrap items-center justify-between gap-3 py-2">
            <Failure text={spellingsFailure} />
            <Button size="small" onClick={onSpellingsRetry}>
              Erneut versuchen
            </Button>
          </div>
        </Panel>
      ) : spellings === null ? (
        <Panel className="px-2">
          <LoadingRows loading rows={2} density="dense" />
        </Panel>
      ) : (
        <Panel>
          {spellings.map((spelling) => (
            <Row key={spelling.id} name={spelling.spelling} dense>
              <Button size="small" disabled={only} title={only ? "Die einzige Schreibweise bleibt beim Partner" : undefined} onClick={() => onSplit(spelling)}>
                Abtrennen
              </Button>
            </Row>
          ))}
        </Panel>
      )}
    </Section>
  );
}

function RenameParty({ party, open, onClose, onRename }: { party: PartyRow; open: boolean; onClose: () => void; onRename: (name: string) => Promise<void> }) {
  const [name, setName] = useState(party.name);
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title="Partner umbenennen"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={name.trim() === ""} onClick={() => void onRename(name)}>
            Umbenennen
          </Button>
        </>
      }
    >
      <TextField label="Name" value={name} onChange={setName} />
    </Dialog>
  );
}

function MergeParty({ party, others, open, onClose, onMerge }: { party: PartyRow; others: PartyRow[]; open: boolean; onClose: () => void; onMerge: (other: PartyRow) => Promise<void> }) {
  const [other, setOther] = useState("");
  const otherParty = others.find((one) => String(one.id) === other) ?? null;
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`Mit ${party.name} zusammenführen`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button
            kind="primary"
            disabled={otherParty === null}
            onClick={() => {
              if (otherParty) void onMerge(otherParty);
            }}
          >
            Zusammenführen
          </Button>
        </>
      }
    >
      <div className="flex flex-col gap-4">
        <ChooseField label="Partner" value={other} onChange={setOther} options={[{ value: "", label: "Wählen" }, ...others.map((one) => ({ value: String(one.id), label: one.name }))]} />
        {otherParty && <Consequences goes={[`Der Partner ${otherParty.name}`]} stays={[`Name und Kategorie von ${party.name}`, `Die Buchungen und Schreibweisen von ${otherParty.name}, bei ${party.name}`]} />}
      </div>
    </Dialog>
  );
}
