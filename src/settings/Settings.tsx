// "Einstellungen" (knowledge/decision-views.md "Einstellungen in four steps"): what is set up once, as a view with
// pages, the list of pages at the left and the chosen page at the right.
import { useEffect, useState } from "react";
import { commands } from "../bindings";
import { FoldersPage } from "../documents/Folders";
import { MailboxesPage } from "../documents/Mailboxes";
import { TemplatesPage } from "../documents/Names";
import { useModelMissing } from "../intake/useModelMissing";
import { CategoriesPage } from "../money/Categories";
import type { BookingJump } from "../navigation";
import { PartiesPage } from "./Parties";
import { useViewStep } from "../ui";
import { AboutPage } from "./AboutPage";
import { ArchivePage } from "./ArchivePage";
import { BackgroundPage } from "./BackgroundPage";
import { LookPage } from "./LookPage";
import { ModelPage } from "./ModelPage";
import { PageList } from "./PageList";
import { frameOf, problemPages, settingsPages, type SettingsPageId } from "./steps";

export { settingsPages, type SettingsPageId };

type Listed = Parameters<typeof problemPages>[0];

export function Settings({ page, onPage, onBookings, version }: { page: SettingsPageId; onPage: (page: SettingsPageId) => void; onBookings?: (filter: BookingJump) => void; version: string | null }) {
  const step = useViewStep();
  const frame = frameOf(step);
  const [listed, setListed] = useState<Listed>({});
  const missingReason = useModelMissing();
  /** What the page Modell read last, once it was opened: it is newer than the first look. */
  const [modelMissing, setModelMissing] = useState<boolean | null>(null);
  // Looked at again when the owner comes back to the window, so a problem fixed meanwhile loses its dot.
  const [returns, setReturns] = useState(0);
  useEffect(() => {
    const again = () => setReturns((before) => before + 1);
    window.addEventListener("focus", again);
    window.addEventListener("click", again);
    return () => {
      window.removeEventListener("focus", again);
      window.removeEventListener("click", again);
    };
  }, []);
  useEffect(() => {
    // failure: a list that failed marks nothing here, its own page shows the failure.
    void Promise.all([commands.listFolders(), commands.listMailboxes()]).then(([folders, mailboxes]) => {
      setListed({ folders: folders.status === "ok" ? folders.data : undefined, mailboxes: mailboxes.status === "ok" ? mailboxes.data : undefined });
    });
  }, [page, returns]);
  const problems = problemPages({ ...listed, modelMissing: modelMissing ?? (missingReason !== null) });
  return (
    <div
      data-settings={step}
      className="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)]"
      style={{ gridTemplateColumns: `${frame.nav}px minmax(0, 1fr)`, columnGap: frame.gap, padding: `${frame.pad[0]}px ${frame.pad[1]}px 0`, ["--settings-row" as string]: `${frame.row}px` }}
    >
      <PageList page={page} problems={problems} onPage={onPage} step={step} />
      {/* One pixel of room around what scrolls, so the hairline around a panel is not cut at its edge. */}
      <div className="-m-px flex min-h-0 min-w-0 flex-col overflow-y-auto p-px" style={{ paddingBottom: frame.pad[2] }}>
        {page === "ordner" && <FoldersPage />}
        {page === "postfaecher" && <MailboxesPage />}
        {page === "namen" && <TemplatesPage />}
        {page === "kategorien" && <CategoriesPage />}
        {page === "partner" && <PartiesPage onBookings={onBookings} />}
        {page === "modell" && <ModelPage onMissing={setModelMissing} />}
        {page === "archiv" && <ArchivePage />}
        {page === "hintergrund" && <BackgroundPage />}
        {page === "darstellung" && <LookPage />}
        {page === "ueber" && <AboutPage version={version} />}
      </div>
    </div>
  );
}
