// The rules by sender and period in Steuern: sender, category and period of each, with "Ändern …" and "Entfernen".
import { useEffect, useState } from "react";
import { type TaxCategoryRow, type TaxRuleRow, commands } from "../bindings";
import { Button, Dialog, Failure } from "../ui";
import { TaxRuleDialog } from "./TaxRule";

type RulesProps = { open: boolean; onClose: () => void; onChanged: () => void };

/** "Regeln …" of the top bar of Steuern and the dialog it opens. */
export function TaxRulesAction({ onChanged }: { onChanged: () => void }) {
  const [open, setOpen] = useState(rulesAsked);
  return (
    <>
      <Button kind="plain" onClick={() => setOpen(true)}>
        Regeln …
      </Button>
      <TaxRulesDialog open={open} onClose={() => setOpen(false)} onChanged={onChanged} />
    </>
  );
}

/** The rules open from the start in the stand-in of the core with "rules" in the address, so the check of the views sees them. */
function rulesAsked(): boolean {
  return import.meta.env.DEV && new URLSearchParams(window.location.search).has("rules");
}

export function TaxRulesDialog({ open, onClose, onChanged }: RulesProps) {
  const { rules, categories, failure, setFailure, reload } = useRules(open);
  const [editing, setEditing] = useState<TaxRuleRow | "new" | null>(newAsked);
  const changed = () => {
    reload();
    onChanged();
  };
  const remove = async (rule: TaxRuleRow) => {
    const result = await commands.removeTaxRule(rule.id);
    if (result.status === "error") return setFailure(result.error.message);
    changed();
  };
  return (
    <>
      <Dialog
        open={open && editing === null}
        onClose={onClose}
        title="Regeln nach Absender"
        actions={
          <>
            <Button onClick={onClose}>Schließen</Button>
            <Button kind="primary" onClick={() => setEditing("new")}>
              Neue Regel …
            </Button>
          </>
        }
      >
        <RuleList rules={rules} categories={categories} onChange={setEditing} onRemove={(rule) => void remove(rule)} />
        <Failure text={failure} />
      </Dialog>
      <TaxRuleDialog open={open && editing !== null} rule={editing === "new" || editing === null ? undefined : editing} onClose={() => setEditing(null)} onSaved={changed} />
    </>
  );
}

type ListProps = { rules: TaxRuleRow[] | null; categories: TaxCategoryRow[]; onChange: (rule: TaxRuleRow) => void; onRemove: (rule: TaxRuleRow) => void };

/** One row per rule: its sender, its category, its period and how many entries it made. */
export function RuleList({ rules, categories, onChange, onRemove }: ListProps) {
  if (rules === null) return null;
  if (rules.length === 0) return <p className="text-small text-fg-muted">Keine Regel.</p>;
  const labelOf = (key: string) => categories.find((one) => one.key === key)?.label ?? key;
  return (
    <div data-rules className="flex flex-col">
      {rules.map((rule) => (
        <div key={rule.id} className="flex items-center justify-between gap-3 border-t border-line py-2">
          <div className="flex min-w-0 flex-col">
            <span title={rule.partyName} className="truncate font-medium">
              {rule.partyName}
            </span>
            <span className="truncate text-small text-fg-muted">
              {labelOf(rule.category)} · {rule.period} · {rule.entries} {rule.entries === 1 ? "Eintrag" : "Einträge"}
            </span>
          </div>
          <div className="flex shrink-0 gap-1">
            <Button size="small" onClick={() => onChange(rule)}>
              Ändern …
            </Button>
            <Button size="small" kind="plain" onClick={() => onRemove(rule)}>
              Entfernen
            </Button>
          </div>
        </div>
      ))}
    </div>
  );
}

/** A new rule open from the start in the stand-in of the core with "rules=new" in the address, so the check of the views sees its dialog. */
function newAsked(): "new" | null {
  return import.meta.env.DEV && new URLSearchParams(window.location.search).get("rules") === "new" ? "new" : null;
}

function useRules(open: boolean) {
  const [rules, setRules] = useState<TaxRuleRow[] | null>(null);
  const [categories, setCategories] = useState<TaxCategoryRow[]>([]);
  const [failure, setFailure] = useState<string | null>(null);
  const [asked, setAsked] = useState(0);
  useEffect(() => {
    if (!open) return;
    let current = true;
    void commands.taxRules().then((result) => {
      if (!current) return;
      setRules(result.status === "ok" ? result.data : null);
      setFailure(result.status === "error" ? result.error.message : null);
    });
    // failure: the command has no failure of its own, a fault of the bridge leaves the labels as their keys.
    void commands.taxCategories().then((found) => current && setCategories(found), () => undefined);
    return () => {
      current = false;
    };
  }, [open, asked]);
  return { rules, categories, failure, setFailure, reload: () => setAsked((times) => times + 1) };
}
