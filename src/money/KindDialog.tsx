import { useEffect, useState } from "react";
import { type KindOptions, commands } from "../bindings";
import { Button, Dialog, Failure, SelectField } from "../ui";

// "Kontoart …" (#159, knowledge/decision-statements.md): what an account is and what statements it expects. The kinds,
// the rhythms and the rhythm a kind starts with come from the core, the window only shows the choice.

export function AccountKind({ open, account, onClose, onSaved }: { open: boolean; account: { id: number; name: string; kind: string; expects: string; byHand: boolean }; onClose: () => void; onSaved: () => void }) {
  const [options, setOptions] = useState<KindOptions | null>(null);
  const [kind, setKind] = useState(account.kind);
  const [expects, setExpects] = useState(account.expects);
  const [failed, setFailed] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    let current = true;
    setKind(account.kind);
    setExpects(account.expects);
    setFailed(null);
    void commands.accountKindOptions().then((result) => {
      if (!current) return;
      if (result.status === "ok") setOptions(result.data);
      else setFailed(result.error.message);
    });
    return () => {
      current = false;
    };
    // Only when it opens: a reload of the list beside it must not put back what the owner chose.
    // oxlint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);
  const save = async () => {
    const result = await commands.setAccountKind(account.id, kind, expects);
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setFailed(result.error.message);
  };
  return (
    <Dialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`Welche Art Konto ist ${account.name}?`}
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button kind="primary" disabled={options === null} onClick={() => void save()}>
            Sichern
          </Button>
        </>
      }
    >
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          if (options !== null) void save();
        }}
      >
        <SelectField
          label="Art"
          value={kind}
          disabled={options === null}
          onChange={(value) => {
            setKind(value);
            // An account by hand never expects a statement, whatever its kind.
            const starts = options?.kinds.find((one) => one.code === value)?.expects;
            if (starts && !account.byHand) setExpects(starts);
          }}
          options={(options?.kinds ?? []).map((one) => ({ value: one.code, label: one.label }))}
        />
        {!account.byHand && <SelectField label="Kontoauszüge" value={expects} disabled={options === null} onChange={setExpects} options={(options?.rhythms ?? []).map((one) => ({ value: one.code, label: one.label }))} />}
        <Failure text={failed} />
      </form>
    </Dialog>
  );
}
