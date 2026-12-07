import { useEffect, useState } from "react";
import { type BackgroundRow, commands } from "../bindings";
import { Failure, Switch, isMac } from "../ui";
import { LoadFailure, Page, Panel, Row, Section } from "./Page";

/** "Hintergrund": the archive fills while the window is closed. */
export function BackgroundPage() {
  const [row, setRow] = useState<BackgroundRow | null>(null);
  const [unread, setUnread] = useState<string | null>(null);
  /** What the core refused, under the switch the owner turned. */
  const [failure, setFailure] = useState<{ at: "start" | "keep"; text: string } | null>(null);
  const load = () => {
    void commands.backgroundSettings().then((result) => {
      if (result.status === "ok") setRow(result.data);
      setUnread(result.status === "error" ? result.error.message : null);
    });
  };
  useEffect(load, []);
  const setStart = async (on: boolean) => {
    const started = await commands.setStartWithComputer(on);
    setFailure(started.status === "error" ? { at: "start", text: started.error.message } : null);
    load();
  };
  const setKeep = async (on: boolean) => {
    const kept = await commands.setKeepRunning(on);
    setFailure(kept.status === "error" ? { at: "keep", text: kept.error.message } : null);
    load();
  };
  const trayBar = isMac ? "Menüleiste" : "Taskleiste";
  return (
    <Page
      id="hintergrund"
      sections={
        unread && !row
          ? { start: <LoadFailure text={unread} onRetry={load} /> }
          : {
              start: (
                <Section title="Start">
                  <Panel>
                    <Row name="Mit dem Computer starten" info="Ohne Fenster. Ordner und Postfächer werden still gelesen">
                      <Switch label="Mit dem Computer starten" hideLabel checked={row?.startWithComputer ?? false} disabled={row === null} onChange={(on) => void setStart(on)} />
                    </Row>
                  </Panel>
                  <Failure text={failure?.at === "start" ? failure.text : null} className="px-4" />
                </Section>
              ),
              schliessen: (
                <Section title="Schließen">
                  <Panel>
                    <Row name="Beim Schließen weiterlaufen" info={`Ein Symbol in der ${trayBar} öffnet das Fenster, pausiert den Eingang, beendet die App und zeigt, wie viele Dokumente in Prüfen warten. Es meldet sich nie von selbst`}>
                      <Switch label="Beim Schließen weiterlaufen" hideLabel checked={row?.keepRunning ?? false} disabled={row === null} onChange={(on) => void setKeep(on)} />
                    </Row>
                  </Panel>
                  <Failure text={failure?.at === "keep" ? failure.text : null} className="px-4" />
                </Section>
              ),
            }
      }
    />
  );
}
