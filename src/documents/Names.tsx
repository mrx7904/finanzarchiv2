import { useEffect, useState } from "react";
import { type NameTemplates, commands } from "../bindings";
import { LoadFailure, LoadingPanel, Page, Panel, Row, Section } from "../settings/Page";
import { Button, TextField } from "../ui";
import { kindLabel } from "./describe";

// "Namen" of Einstellungen: one template per kind and the placeholders it may use, two sections that stand side by
// side from M on. An empty field shows the template that holds then as its placeholder. A document is renamed by
// "Umbenennen …" at the document.
export function TemplatesPage() {
  const { saved, setSaved, templates, drafts, setDrafts, errors, unread, load, save } = useTemplates();
  return (
    <Page
      id="namen"
      actions={
        <>
          {saved && <span className="text-small text-fg-muted">Gesichert</span>}
          <Button kind="primary" disabled={templates === null} onClick={() => void save()}>
            Sichern
          </Button>
        </>
      }
      sections={
        unread && templates === null
          ? { vorlagen: <LoadFailure text={unread} onRetry={load} /> }
          : templates === null
            ? { vorlagen: <LoadingPanel rows={3} /> }
            : {
                vorlagen: (
                  <TemplateFields
                    templates={templates}
                    drafts={drafts}
                    errors={errors}
                    onDraft={(kind, value) => {
                      setDrafts({ ...drafts, [kind]: value });
                      setSaved(false);
                    }}
                  />
                ),
                platzhalter: templates.placeholders.length > 0 ? <Placeholders templates={templates} /> : undefined,
              }
      }
    />
  );
}

function useTemplates() {
  const [saved, setSaved] = useState(false);
  const [templates, setTemplates] = useState<NameTemplates | null>(null);
  const [drafts, setDrafts] = useState<Record<string, string>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});
  /** The templates could not be read: said where they would stand, with "Erneut versuchen". */
  const [unread, setUnread] = useState<string | null>(null);
  const load = () => {
    void commands.nameTemplates().then((result) => {
      if (result.status === "error") {
        setUnread(result.error.message);
        return;
      }
      setUnread(null);
      setTemplates(result.data);
      setDrafts(Object.fromEntries(result.data.templates.map((entry) => [entry.kind, entry.template])));
      setErrors({});
    });
  };
  useEffect(load, []);
  const save = async () => {
    if (!templates) return;
    const failed: Record<string, string> = {};
    for (const entry of templates.templates) {
      const draft = drafts[entry.kind] ?? "";
      if (draft === entry.template) continue;
      const result = await commands.setNameTemplate(entry.kind, draft);
      if (result.status === "error") failed[entry.kind] = result.error.message;
    }
    setErrors(failed);
    setSaved(Object.keys(failed).length === 0);
    // What is kept now is what the next "Sichern" compares with, else saving back the first template would say
    // "Gesichert" without saving.
    if (Object.keys(failed).length === 0) {
      // failure: the templates stay as they were shown, the next "Sichern" sends what differs from them.
      const result = await commands.nameTemplates();
      if (result.status === "ok") setTemplates(result.data);
    }
  };
  return { saved, setSaved, templates, drafts, setDrafts, errors, unread, load, save };
}

type FieldsProps = { templates: NameTemplates; drafts: Record<string, string>; errors: Record<string, string>; onDraft: (kind: string, value: string) => void };

function TemplateFields({ templates, drafts, errors, onDraft }: FieldsProps) {
  return (
    <Section title="Vorlagen">
      <Panel>
        {templates.templates.map((entry) => (
          <Row key={entry.kind} name={kindLabel(entry.kind)}>
            <TextField label={kindLabel(entry.kind)} hideLabel value={drafts[entry.kind] ?? ""} placeholder={entry.defaultTemplate} onChange={(value) => onDraft(entry.kind, value)} error={errors[entry.kind]} className="w-75 max-w-full" />
          </Row>
        ))}
      </Panel>
    </Section>
  );
}

function Placeholders({ templates }: { templates: NameTemplates }) {
  return (
    <Section title="Platzhalter">
      <Panel>
        {templates.placeholders.map((placeholder) => (
          <Row key={placeholder.name} dense name={<code className="text-fg">{`{${placeholder.name}}`}</code>}>
            {placeholder.meaning}
          </Row>
        ))}
      </Panel>
    </Section>
  );
}
