// "Alle von … für die Steuer …" (knowledge/decision-taxes.md, "By sender and period"): every document of one sender
// within a period, kept as a rule. The core reckons what it takes before it is saved, the dialog only shows it.
import { useEffect, useState } from "react";
import { type PartyRow, type TaxCategoryRow, type TaxRuleInput, type TaxRuleRow, type TaxRuleTally, type TaxSenderRow, commands } from "../bindings";
import { Button, Dialog, Failure, SelectField, Switch, TextField } from "../ui";
import { typedShare } from "./AssignTax";

type RuleProps = {
  open: boolean;
  /** The sender is the party of this document. */
  document?: number;
  /** The sender, as Partner chose it. */
  sender?: TaxSenderRow;
  /** The rule changed, none for a new one. */
  rule?: TaxRuleRow;
  onClose: () => void;
  onSaved?: () => void;
};

const PREVIEW_AFTER_MS = 250;

export function TaxRuleDialog({ open, document, sender, rule, onClose, onSaved }: RuleProps) {
  const form = useRuleForm(open, document, sender, rule);
  const save = async () => {
    const input = form.input();
    if (typeof input === "string") return form.setFailure(input);
    const result = await commands.saveTaxRule(input);
    if (result.status === "error") return form.setFailure(result.error.message);
    onSaved?.();
    onClose();
  };
  const remove = async () => {
    if (!rule) return;
    const result = await commands.removeTaxRule(rule.id);
    if (result.status === "error") return form.setFailure(result.error.message);
    onSaved?.();
    onClose();
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={form.sender ? `Alle von ${form.sender.name} für die Steuer` : "Alle eines Absenders für die Steuer"}
      actions={
        <>
          {rule && (
            <Button kind="plain" onClick={() => void remove()}>
              Regel entfernen
            </Button>
          )}
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={!form.ready} onClick={() => void save()}>
            {rule ? "Ändern" : "Zuordnen"}
          </Button>
        </>
      }
    >
      <RuleForm {...form} />
    </Dialog>
  );
}

export type RuleFields = {
  party: string;
  category: string;
  shareText: string;
  refunded: string;
  from: string;
  until: string;
  withBookings: boolean;
};

type FormProps = {
  fields: RuleFields;
  change: (next: Partial<RuleFields>) => void;
  categories: TaxCategoryRow[];
  /** The parties to choose from, none where the sender is given. */
  parties: PartyRow[] | null;
  tally: TaxRuleTally | null;
  failure: string | null;
};

/** The fields of a rule and what it takes, as the core reckoned it. */
export function RuleForm({ fields, change, categories, parties, tally, failure }: FormProps) {
  const chosen = categories.find((one) => one.key === fields.category);
  return (
    <div className="flex flex-col gap-3">
      {parties && <SelectField label="Absender" value={fields.party} onChange={(party) => change({ party })} options={[{ value: "", label: "Wählen" }, ...parties.map((one) => ({ value: String(one.id), label: one.name }))]} />}
      <SelectField label="Kategorie" value={fields.category} onChange={(category) => change({ category })} options={[{ value: "", label: "Wählen" }, ...categories.map((one) => ({ value: one.key, label: one.label }))]} />
      {chosen && <span className="text-small text-fg-muted">{chosen.elster}</span>}
      <div className="grid grid-cols-2 gap-3">
        <TextField label="Anteil beruflich in %" inputMode="numeric" value={fields.shareText} onChange={(shareText) => change({ shareText })} />
        <TextField label="Erstattet, Anteil" placeholder="2/3" value={fields.refunded} onChange={(refunded) => change({ refunded })} />
        <TextField label="Von" type="date" value={fields.from} onChange={(from) => change({ from })} />
        <TextField label="Bis" type="date" value={fields.until} onChange={(until) => change({ until })} />
      </div>
      <Switch label="Auch Zahlungen ohne Beleg" checked={fields.withBookings} onChange={(withBookings) => change({ withBookings })} />
      {tally && !failure && <TallyRows tally={tally} />}
      <Failure text={failure} />
      <p className="text-small text-fg-muted">Keine Steuerberatung, bitte selbst prüfen.</p>
    </div>
  );
}

function TallyRows({ tally }: { tally: TaxRuleTally }) {
  const rows = [
    { label: "Im Zeitraum", value: `${tally.found} · ${tally.gross.text}` },
    { label: "Zugeordnet", value: String(tally.taken) },
    { label: "Zählt", value: tally.counted.text, counts: true },
    { label: "Ausgelassen, schon zugeordnet", value: String(tally.leftOut) },
  ];
  return (
    <div data-tally className="flex flex-col text-small">
      {rows.map(({ label, value, counts }) => (
        <div key={label} className={`flex justify-between gap-3 border-t border-line py-1 tabular-nums${counts ? " font-semibold" : ""}`}>
          <span className="text-fg-muted">{label}</span>
          <span>{value}</span>
        </div>
      ))}
    </div>
  );
}

const EMPTY: RuleFields = { party: "", category: "", shareText: "100", refunded: "", from: "", until: "", withBookings: false };

function fieldsOf(rule: TaxRuleRow | undefined, sender: TaxSenderRow | null): RuleFields {
  if (!rule) return { ...EMPTY, party: sender ? String(sender.party) : "" };
  return { party: String(rule.party), category: rule.category, shareText: String(rule.sharePercent), refunded: rule.refunded, from: rule.from ?? "", until: rule.until ?? "", withBookings: rule.withBookings };
}

/** The input the core reads, or why the fields are not one yet. */
export function inputOf(fields: RuleFields, rule: TaxRuleRow | undefined): TaxRuleInput | string {
  const party = Number(fields.party);
  if (fields.party === "" || !Number.isInteger(party)) return "Bitte den Absender wählen.";
  if (fields.category === "") return "Bitte die Kategorie wählen.";
  const sharePercent = typedShare(fields.shareText);
  if (sharePercent === null) return "Bitte den Anteil als ganze Zahl von 1 bis 100 eingeben.";
  return { id: rule?.id ?? null, party, category: fields.category, sharePercent, refunded: fields.refunded, from: fields.from, until: fields.until, withBookings: fields.withBookings };
}

/** Saving waits for fields the core can read and for what it says the rule takes, and stops at its refusal. */
export function canSave(fields: RuleFields, rule: TaxRuleRow | undefined, tally: TaxRuleTally | null, failure: string | null): boolean {
  return typeof inputOf(fields, rule) !== "string" && tally !== null && failure === null;
}

/** The fields, loaded each time the dialog opens, and what the core says the rule takes after every change. */
function useRuleForm(open: boolean, document: number | undefined, given: TaxSenderRow | undefined, rule: TaxRuleRow | undefined) {
  const [fields, setFields] = useState<RuleFields>(EMPTY);
  const [categories, setCategories] = useState<TaxCategoryRow[]>([]);
  const [parties, setParties] = useState<PartyRow[] | null>(null);
  const [sender, setSender] = useState<TaxSenderRow | null>(null);
  const [tally, setTally] = useState<TaxRuleTally | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let current = true;
    setFailure(null);
    setTally(null);
    const known = given ?? (rule ? { party: rule.party, name: rule.partyName } : null);
    setSender(known);
    setFields(fieldsOf(rule, known));
    setParties(null);
    // failure: the command has no failure of its own, a fault of the bridge leaves the list empty and says so.
    void commands.taxCategories().then((found) => current && setCategories(found), () => current && setFailure("Die Kategorien ließen sich nicht laden."));
    if (document !== undefined && !known) void senderOf(document, { setSender, setFields, setFailure, current: () => current });
    else if (!known) void partiesOf({ setParties, setFailure, current: () => current });
    return () => {
      current = false;
    };
  }, [open, document, given, rule]);
  usePreview(open, fields, rule, { setTally, setFailure });
  const input = () => inputOf(fields, rule);
  const change = (next: Partial<RuleFields>) => setFields((before) => ({ ...before, ...next }));
  const ready = canSave(fields, rule, tally, failure);
  return { fields, change, categories, parties, sender, tally, failure, setFailure, input, ready };
}

type Setters = { setFailure: (failure: string | null) => void; current: () => boolean };

async function senderOf(document: number, set: Setters & { setSender: (sender: TaxSenderRow) => void; setFields: (change: (before: RuleFields) => RuleFields) => void }) {
  const result = await commands.taxSenderOf(document);
  if (!set.current()) return;
  if (result.status === "error") return set.setFailure(result.error.message);
  if (!result.data) return set.setFailure("Das Dokument hat noch keinen Absender.");
  const found = result.data;
  set.setSender(found);
  set.setFields((before) => ({ ...before, party: String(found.party) }));
}

async function partiesOf(set: Setters & { setParties: (parties: PartyRow[]) => void }) {
  const result = await commands.listParties();
  if (!set.current()) return;
  if (result.status === "error") return set.setFailure(result.error.message);
  set.setParties(result.data);
}

/** Asks the core what the rule takes a moment after the last change; a refusal of the core stands in its place. */
function usePreview(open: boolean, fields: RuleFields, rule: TaxRuleRow | undefined, set: { setTally: (tally: TaxRuleTally | null) => void; setFailure: (failure: string | null) => void }) {
  const { setTally, setFailure } = set;
  useEffect(() => {
    if (!open) return;
    const input = inputOf(fields, rule);
    if (typeof input === "string") {
      setTally(null);
      return;
    }
    let current = true;
    const timer = setTimeout(() => {
      void commands.taxRulePreview(input).then((result) => {
        if (!current) return;
        setTally(result.status === "ok" ? result.data : null);
        setFailure(result.status === "error" ? result.error.message : null);
      });
    }, PREVIEW_AFTER_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, [open, fields, rule, setTally, setFailure]);
}
