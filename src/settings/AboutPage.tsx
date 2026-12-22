import { Kbd, isMac } from "../ui";
import { KEYS, keyLabel } from "../keys";
import { KeyRow, Page, Panel, Pending, Row, Section } from "./Page";

export function AboutPage({ version }: { version: string | null }) {
  return (
    <Page
      id="ueber"
      sections={{
        finanzarchiv: (
          <Section title="Finanzarchiv">
            <Panel>
              <Row name="Version">{version ?? <Pending width="w-16" />}</Row>
            </Panel>
          </Section>
        ),
        tasten: (
          <Section title="Tasten">
            <Panel>
              {Object.values(KEYS).map((entry) => (
                <KeyRow
                  key={entry.what}
                  lead={
                    <span className="inline-flex flex-wrap gap-1">
                      {keyLabel(entry, isMac)
                        .split(" ")
                        .map((key) => (
                          <Kbd key={key}>{key}</Kbd>
                        ))}
                    </span>
                  }
                  text={entry.what}
                  note={entry.where}
                />
              ))}
            </Panel>
          </Section>
        ),
        lizenzen: (
          <Section title="Lizenzen">
            <Panel>
              {licences.map((entry) => (
                <KeyRow key={entry.name} lead={<span className="truncate">{entry.name}</span>} text={entry.what} note={entry.licence} />
              ))}
            </Panel>
          </Section>
        ),
      }}
    />
  );
}

/** The pieces and packages of the window with their sources and licences (knowledge/decision-ui-libraries.md). */
const licences: { name: string; what: string; licence: string }[] = [
  { name: "React 19.3.1", what: "Oberfläche", licence: "MIT" },
  { name: "Tauri 2", what: "Fenster und Kern", licence: "MIT oder Apache-2.0" },
  { name: "motion 14.14.0", what: "Bewegung", licence: "MIT" },
  { name: "cmdk 1.1.1", what: "Schnellsuche", licence: "MIT" },
  { name: "clsx 2.1.1", what: "Klassen", licence: "MIT" },
  { name: "Beautiful UI", what: "Liste, Menü, gleitende Auswahl, Felder, leerer Zustand, der Weg zur Antwort im Chat", licence: "MIT, Shane Levine" },
  { name: "Magic UI", what: "Einblenden des leeren Zustands, Ideen für rollende Zahlen und den Wechsel von Hell und Dunkel", licence: "MIT" },
  { name: "NumberFlow", what: "Idee der rollenden Zahlen", licence: "nur die Idee" },
  { name: "Aceternity UI", what: "Ideen für Dialog, Knopf und den Stapel in Prüfen", licence: "nur die Idee" },
  { name: "RareUI", what: "Ideen für Spinner, Schalter, Segmente", licence: "nur die Idee" },
  { name: "21st.dev", what: "Ideen für Pfad, Tasten, Ladezeilen, Filter", licence: "nur die Idee" },
  { name: "PDFium", what: "Seiten der Dokumente", licence: "BSD-3-Clause und Apache-2.0" },
];
