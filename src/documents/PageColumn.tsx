import { useEffect, useState } from "react";
import type { DocumentRow_Serialize as DocumentRow } from "../bindings";
import { Button, type Step } from "../ui";
import { MailText } from "./MailText";
import { PageImage } from "./PageImage";
import { PageView } from "./PageView";
import { StatementTable } from "./StatementTable";
import type { Mark } from "./useDocuments";

type PageColumnProps = {
  selected: DocumentRow | null;
  step: Step;
  wide: boolean;
  /** The value marked on the chosen document, null when none is. */
  mark: Mark | null;
  /** The page the search found the text on. */
  searchedPage?: number | null;
  onOpenBooking?: (booking: number) => void;
  onLarge: () => void;
};

/** The page of the chosen document: the text of a mail, the table of a CSV statement, at XL two pages side by side. */
export function PageColumn({ selected, step, wide, mark, searchedPage, onOpenBooking, onLarge }: PageColumnProps) {
  return (
    <section data-block="page" aria-label="Seite" style={wide ? { gridArea: "page" } : undefined} className="peer/page flex min-h-[320px] flex-col items-center justify-center overflow-hidden rounded-panel bg-surface p-4 shadow-panel">
      {selected ? (
        selected.fileType === "mail" ? (
          <MailText key={selected.id} document={selected.id} />
        ) : selected.fileType === "csv" ? (
          <StatementTable key={selected.id} document={selected.id} onBooking={onOpenBooking} />
        ) : step === "XL" && (selected.pages ?? 1) > 1 ? (
          <TwoPages key={selected.id} document={selected.id} name={selected.name} pages={selected.pages ?? 1} mark={mark} onLarge={onLarge} />
        ) : (
          <PageView
            key={`${selected.id}-${mark ? mark.page : 0}`}
            document={selected.id}
            name={selected.name}
            pages={selected.pages ?? 1}
            page={mark ? mark.page : (searchedPage ?? 1)}
            onLarge={onLarge}
            overlay={(page) => markOn(mark, selected.id, page)}
          />
        )
      ) : (
        <p className="self-center text-fg-muted">Kein Dokument gewählt</p>
      )}
    </section>
  );
}

/** The marked place of a value on its page, drawn as "Prüfen" draws it. */
function markOn(mark: Mark | null, document: number, page: number) {
  if (!mark || mark.document !== document || mark.page !== page || !mark.box) return null;
  const share = (at: number) => `${(mark.box?.[at] ?? 0) * 100}%`;
  return <span aria-hidden data-mark className="absolute rounded-[2px] bg-warn/20 shadow-[0_0_0_2px_var(--warn)]" style={{ left: share(0), top: share(1), width: share(2), height: share(3) }} />;
}

/** The first of the two pages a page stands on, turned two at a time. */
const firstOfTwo = (page: number) => page - ((page - 1) % 2);

/** Two pages side by side at the whole height, turned two at a time; "Groß lesen" reads one large. */
function TwoPages({ document, name, pages, mark, onLarge }: { document: number; name: string; pages: number; mark: Mark | null; onLarge: () => void }) {
  const [first, setFirst] = useState(() => (mark ? firstOfTwo(mark.page) : 1));
  useEffect(() => {
    if (mark) setFirst(firstOfTwo(mark.page));
  }, [mark]);
  const shown = [first, first + 1].filter((page) => page <= pages);
  return (
    <div className="flex min-h-0 w-full flex-1 flex-col items-center gap-2">
      <div className="grid min-h-0 w-full flex-1 grid-cols-2 gap-4">
        {shown.map((page) => (
          <PageImage key={page} document={document} page={page} label={`Seite ${page} von ${name}`} fit overlay={markOn(mark, document, page)} />
        ))}
      </div>
      <div className="flex items-center gap-2 text-small">
        <Button size="small" kind="plain" disabled={first <= 1} onClick={() => setFirst(Math.max(1, first - 2))}>
          ‹ Zurück
        </Button>
        <span className="text-fg-muted tabular-nums">
          {shown.join(" und ")} von {pages}
        </span>
        <Button size="small" kind="plain" disabled={first + 2 > pages} onClick={() => setFirst(first + 2)}>
          Weiter ›
        </Button>
        <Button size="small" kind="plain" onClick={onLarge}>
          Groß lesen
        </Button>
      </div>
    </div>
  );
}
