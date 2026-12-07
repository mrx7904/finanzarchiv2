import { useEffect, useState } from "react";
import { commands } from "../bindings";
import { TextField } from "../ui";
import { FormDialog } from "./FormDialog";

/** "Konto umbenennen …": the name only, bank and IBAN stay (knowledge/decision-statements.md). */
export function RenameAccount({ open, account, onClose, onRenamed }: { open: boolean; account: { id: number; name: string }; onClose: () => void; onRenamed: (name: string) => void }) {
  const [name, setName] = useState(account.name);
  const [error, setError] = useState<string | undefined>();
  useEffect(() => {
    if (open) {
      setName(account.name);
      setError(undefined);
    }
  }, [open, account.name]);
  const save = async () => {
    const result = await commands.renameAccount(account.id, name);
    if (result.status === "ok") {
      onClose();
      onRenamed(name.trim());
    } else setError(result.error.message);
  };
  return (
    <FormDialog open={open} onClose={onClose} size="narrow" title="Wie soll das Konto heißen?" submit="Umbenennen" onSubmit={() => void save()}>
      <TextField label="Name" value={name} onChange={setName} hint="Bank und IBAN bleiben." error={error} />
    </FormDialog>
  );
}
