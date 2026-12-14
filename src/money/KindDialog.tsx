import { useEffect, useState } from "react";
import { type AccountExpects, type AccountKind as Kind, type KindOptions, commands } from "../bindings";
import { Failure, SelectField } from "../ui";
import { FormDialog } from "./FormDialog";

// "Kontoart …" (knowledge/decision-statements.md): what an account is and what statements it expects. The kinds, the
// rhythms and the rhythm a kind starts with come from the core, the window only shows the choice.

export function AccountKind({ open, account, onClose, onSaved }: { open: boolean; account: { id: number; name: string; kind: Kind; expects: AccountExpects; byHand: boolean }; onClose: () => void; onSaved: () => void }) {
  const [kind, setKind] = useState(account.kind);
  const [expects, setExpects] = useState(account.expects);
  const [failed, setFailed] = useState<string | null>(null);
  const options = useOptionsOnOpen(open, () => {
    setKind(account.kind);
    setExpects(account.expects);
    setFailed(null);
  }, setFailed);
  const save = async () => {
    const result = await commands.setAccountKind(account.id, kind, expects);
    if (result.status === "ok") {
      onClose();
      onSaved();
    } else setFailed(result.error.message);
  };
  return (
    <FormDialog
      open={open}
      onClose={onClose}
      size="narrow"
      title={`Welche Art Konto ist ${account.name}?`}
      submit="Sichern"
      submitDisabled={options === null}
      onSubmit={() => {
        if (options !== null) void save();
      }}
      formClassName="flex flex-col gap-3"
    >
      <SelectField
        label="Art"
        value={kind}
        disabled={options === null}
        onChange={(value) => {
          const chosen = options?.kinds.find((one) => one.code === value);
          if (!chosen) return;
          setKind(chosen.code);
          setExpects(chosen.expects);
        }}
        options={(options?.kinds ?? []).map((one) => ({ value: one.code, label: one.label }))}
      />
      {!account.byHand && (
        <SelectField
          label="Kontoauszüge"
          value={expects}
          disabled={options === null}
          onChange={(value) => {
            const chosen = options?.rhythms.find((one) => one.code === value);
            if (chosen) setExpects(chosen.code);
          }}
          options={(options?.rhythms ?? []).map((one) => ({ value: one.code, label: one.label }))}
        />
      )}
      <Failure text={failed} />
    </FormDialog>
  );
}

/** The kinds and rhythms the core offers, asked each time the dialog opens, after `reset` put back the account's own. */
function useOptionsOnOpen(open: boolean, reset: () => void, onFailure: (message: string) => void) {
  const [options, setOptions] = useState<KindOptions | null>(null);
  useEffect(() => {
    if (!open) return;
    let current = true;
    reset();
    void commands.accountKindOptions().then((result) => {
      if (!current) return;
      if (result.status === "ok") setOptions(result.data);
      else onFailure(result.error.message);
    });
    return () => {
      current = false;
    };
    // oxlint-disable-next-line react-hooks/exhaustive-deps -- only when it opens: a reload of the list beside it must not put back what the owner chose
  }, [open]);
  return options;
}
