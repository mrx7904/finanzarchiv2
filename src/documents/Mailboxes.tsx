import { useEffect, useState, type FormEvent } from "react";
import { type MailboxRow_Serialize as MailboxRow, commands } from "../bindings";
import { ConfirmRemove, EmptyPanel, LoadFailure, LoadingPanel, Page, Panel, Row, Section } from "../settings/Page";
import { Button, Failure, TextField } from "../ui";
import { mailboxLine } from "./describe";

// "Postfächer" of #29: the owner's Gmail, read only. A mailbox is added once its login worked, the
// app password goes to the keychain of the system and is never shown again. Its mails are read every
// 15 minutes and at "Jetzt lesen" (#31).
export function MailboxesPage() {
  const [removing, setRemoving] = useState<MailboxRow | null>(null);
  const [mailboxes, setMailboxes] = useState<MailboxRow[] | null>(null);
  const [address, setAddress] = useState("");
  const [password, setPassword] = useState("");
  /** The list could not be read: said where it would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, at the list or at the form, where the owner acted. */
  const [error, setError] = useState<{ at: "list" | "add"; text: string } | null>(null);
  const [busy, setBusy] = useState<"add" | "read" | number | null>(null);

  const load = () => {
    void commands.listMailboxes().then((result) => {
      if (result.status === "ok") setMailboxes(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);

  const run = async (which: "add" | "read" | number, call: () => ReturnType<typeof commands.listMailboxes>) => {
    setBusy(which);
    const result = await call();
    setBusy(null);
    if (result.status === "ok") {
      setMailboxes(result.data);
      setError(null);
      return true;
    }
    setError({ at: which === "add" ? "add" : "list", text: result.error.message });
    return false;
  };

  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (await run("add", () => commands.addMailbox(address, password))) {
      setAddress("");
    }
    // The password leaves the window's state whatever the login said.
    setPassword("");
  };

  return (
    <Page
      actions={
        mailboxes && mailboxes.length > 0 ? (
          <Button kind="primary" busy={busy === "read"} disabled={busy !== null} onClick={() => void run("read", () => commands.readMailNow())}>
            Jetzt lesen
          </Button>
        ) : undefined
      }
    >
      <Section title="Postfächer">
        {unread && mailboxes === null ? (
          <LoadFailure text={unread} onRetry={load} />
        ) : mailboxes === null ? (
          <LoadingPanel rows={1} />
        ) : mailboxes.length === 0 ? (
          <EmptyPanel icon="mail" title="Noch kein Postfach" hint="Mit Gmail kommen Rechnungen aus Mails von selbst ins Archiv. Darunter anmelden." />
        ) : (
          <Panel>
            <ul className="flex flex-col">
              {mailboxes.map((mailbox) => (
                <li key={mailbox.id} className="flex flex-wrap items-center justify-between gap-x-3 gap-y-1 border-b border-line py-2.5 last:border-b-0">
                  <span className="flex min-w-0 flex-1 basis-56 flex-col">
                    <span title={mailbox.address} className="truncate text-body">
                      {mailbox.address}
                    </span>
                    <span className={mailbox.problem ? "text-small text-danger" : "text-small text-fg-muted"}>{mailboxLine(mailbox)}</span>
                  </span>
                  <span className="-mr-2 flex shrink-0 flex-wrap justify-end gap-1">
                    <Button size="small" kind="plain" busy={busy === mailbox.id} disabled={busy !== null} onClick={() => void run(mailbox.id, () => commands.testMailbox(mailbox.id))}>
                      Anmeldung prüfen
                    </Button>
                    <Button size="small" kind="plain" icon="trash" disabled={busy !== null} onClick={() => setRemoving(mailbox)}>
                      Entfernen …
                    </Button>
                  </span>
                </li>
              ))}
            </ul>
          </Panel>
        )}
        <Failure text={error?.at === "list" ? error.text : null} className="px-4" />
      </Section>
      <Section title="Gmail hinzufügen">
        <form onSubmit={(event) => void add(event)}>
          <Panel>
            <Row name="Adresse">
              <TextField label="Adresse" hideLabel type="email" autoComplete="off" value={address} onChange={setAddress} className="w-full max-w-sm" />
            </Row>
            <Row name="App-Passwort" help="Nicht das Passwort des Google-Kontos, sondern ein App-Passwort. Es entsteht im Google-Konto unter Sicherheit, App-Passwörter.">
              <TextField label="App-Passwort" hideLabel type="password" autoComplete="off" value={password} onChange={setPassword} className="w-full max-w-sm" />
            </Row>
            <Row name="" help="Nur lesend. Das App-Passwort geht in den Schlüsselbund des Systems und wird nie wieder gezeigt.">
              <Button type="submit" kind="secondary" icon="mail" busy={busy === "add"} disabled={busy !== null || !address || !password}>
                Anmelden und hinzufügen
              </Button>
            </Row>
          </Panel>
        </form>
        <Failure text={error?.at === "add" ? error.text : null} className="px-4" />
      </Section>
      <ConfirmRemove
        open={removing !== null}
        title="Postfach entfernen?"
        goes={["Die Anmeldung und das App-Passwort im Schlüsselbund", "Das Lesen neuer Mails"]}
        stays={["Die Mails im Postfach", "Die Dokumente im Archiv"]}
        onCancel={() => setRemoving(null)}
        onRemove={() => {
          const mailbox = removing;
          setRemoving(null);
          if (mailbox) void run(mailbox.id, () => commands.removeMailbox(mailbox.id));
        }}
      />
    </Page>
  );
}
