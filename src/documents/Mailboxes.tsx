import { useEffect, useId, useState, type FormEvent } from "react";
import { type MailboxRow_Serialize as MailboxRow, commands } from "../bindings";
import { ConfirmRemove, EmptyPanel, Info, LoadFailure, LoadingPanel, Page, Panel, ProblemLine, Row, Section, StateWord, Tag } from "../settings/Page";
import { firstProblem, mailboxState } from "../settings/steps";
import { Button, Dialog, Failure, Menu, TextField } from "../ui";

// "Postfächer" of Einstellungen: the owner's Gmail, read only. A mailbox is added once its login worked, the app
// password goes to the keychain of the system and is never shown again. Its mails are read every 15 minutes and at
// "Jetzt lesen". A mailbox is one row with "verbunden" as a gray word or the dot of a problem, and Gmail is added by
// the button of the bar in a dialog of two fields.

/** The action whose button turns busy: the two of the page by their name, a mailbox by its number. */
type Busy = "add" | "read" | number | null;

export function MailboxesPage() {
  const [removing, setRemoving] = useState<MailboxRow | null>(null);
  const [adding, setAdding] = useState(false);
  const { mailboxes, unread, error, setError, busy, load, run } = useMailboxes();
  const checkLogin = (mailbox: MailboxRow) => void run(mailbox.id, () => commands.testMailbox(mailbox.id));
  const withProblem = firstProblem(mailboxes ?? []);
  const addButton = (kind: "primary" | "secondary") => (
    <Button kind={kind} icon="plus" disabled={busy !== null} onClick={() => setAdding(true)}>
      Gmail hinzufügen …
    </Button>
  );
  return (
    <Page
      id="postfaecher"
      actions={
        <>
          {mailboxes && mailboxes.length > 0 && (
            <Button busy={busy === "read"} disabled={busy !== null} onClick={() => void run("read", () => commands.readMailNow())}>
              Jetzt lesen
            </Button>
          )}
          {addButton("primary")}
        </>
      }
      problem={withProblem ? <ProblemLine text={withProblem.problem} action={<Button size="small" busy={busy === withProblem.id} disabled={busy !== null} onClick={() => checkLogin(withProblem)}>Anmeldung prüfen</Button>} /> : undefined}
      sections={{
        postfaecher: (
          <Section title="Postfächer">
            {unread && mailboxes === null ? (
              <LoadFailure text={unread} onRetry={load} />
            ) : mailboxes === null ? (
              <LoadingPanel rows={1} />
            ) : mailboxes.length === 0 ? (
              <EmptyPanel icon="mail" title="Noch kein Postfach" actions={addButton("secondary")} />
            ) : (
              <MailboxRows mailboxes={mailboxes} busy={busy} onCheck={checkLogin} onRemove={setRemoving} />
            )}
            <Failure text={error?.at === "list" ? error.text : null} className="px-4" />
          </Section>
        ),
      }}
    >
      <AddMailbox open={adding} busy={busy} failure={error?.at === "add" ? error.text : null} onClose={() => setAdding(false)} forgetFailure={() => setError((before) => (before?.at === "add" ? null : before))} run={run} />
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

type Run = (which: "add" | "read" | number, call: () => ReturnType<typeof commands.listMailboxes>) => Promise<boolean>;

function useMailboxes() {
  const [mailboxes, setMailboxes] = useState<MailboxRow[] | null>(null);
  /** The list could not be read: said where it would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, at the list or at the form, where the owner acted. */
  const [error, setError] = useState<{ at: "list" | "add"; text: string } | null>(null);
  const [busy, setBusy] = useState<Busy>(null);
  const load = () => {
    void commands.listMailboxes().then((result) => {
      if (result.status === "ok") setMailboxes(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);
  const run: Run = async (which, call) => {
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
  return { mailboxes, unread, error, setError, busy, load, run };
}

function MailboxRows({ mailboxes, busy, onCheck, onRemove }: { mailboxes: MailboxRow[]; busy: Busy; onCheck: (mailbox: MailboxRow) => void; onRemove: (mailbox: MailboxRow) => void }) {
  return (
    <Panel>
      {mailboxes.map((mailbox) => (
        <Row key={mailbox.id} name={mailbox.address} icon="mail" tag="nur lesend">
          <StateWord state={mailboxState(mailbox)} />
          <span className="-mr-2 flex shrink-0 items-center gap-0.5">
            <Menu
              align="end"
              entries={[
                { label: "Anmeldung prüfen", onSelect: () => onCheck(mailbox) },
                { label: "Entfernen …", icon: "trash", danger: true, onSelect: () => onRemove(mailbox) },
              ]}
              trigger={(props) => <Button {...props} size="small" kind="plain" icon="more" busy={busy === mailbox.id} disabled={busy !== null} label={`Mehr zu ${mailbox.address}`} title="Mehr" />}
            />
          </span>
        </Row>
      ))}
    </Panel>
  );
}

type AddProps = { open: boolean; busy: Busy; failure: string | null; onClose: () => void; forgetFailure: () => void; run: Run };

/** "Gmail hinzufügen": the address and the app password, sent once at "Anmelden und hinzufügen". */
function AddMailbox({ open, busy, failure, onClose, forgetFailure, run }: AddProps) {
  const formId = useId();
  const [address, setAddress] = useState("");
  const [password, setPassword] = useState("");
  const closeAdding = () => {
    onClose();
    // The password leaves the window's state with the dialog.
    setPassword("");
    forgetFailure();
  };
  const add = async (event: FormEvent) => {
    event.preventDefault();
    if (await run("add", () => commands.addMailbox(address, password))) {
      setAddress("");
      onClose();
    }
    // The password leaves the window's state whatever the login said.
    setPassword("");
  };
  return (
    <Dialog
      open={open}
      onClose={closeAdding}
      size="narrow"
      title="Gmail hinzufügen"
      actions={
        <>
          <Button onClick={closeAdding}>Abbrechen</Button>
          <Button type="submit" form={formId} kind="primary" busy={busy === "add"} disabled={busy !== null || !address || !password}>
            Anmelden und hinzufügen
          </Button>
        </>
      }
    >
      <form id={formId} onSubmit={(event) => void add(event)} className="flex flex-col gap-4">
        <TextField label="Adresse" type="email" autoComplete="off" value={address} onChange={setAddress} />
        <div className="flex flex-col gap-1">
          <span className="flex items-center gap-1.5 text-small font-medium text-fg-muted">
            App-Passwort
            <Info text="Nicht das Passwort des Google-Kontos, sondern ein App-Passwort aus dem Google-Konto unter Sicherheit. Es geht in den Schlüsselbund des Systems und wird nie wieder gezeigt" />
          </span>
          <TextField label="App-Passwort" hideLabel type="password" autoComplete="off" value={password} onChange={setPassword} />
        </div>
        <span className="flex">
          <Tag>nur lesend</Tag>
        </span>
        <Failure text={failure} />
      </form>
    </Dialog>
  );
}
