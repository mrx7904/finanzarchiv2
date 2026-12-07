import { type CSSProperties, type ReactNode, type RefObject, useEffect, useRef } from "react";
import type { DocumentRow_Serialize as DocumentRow, SearchHit } from "../bindings";
import { isKey } from "../keys";
import { Capsule, List, ListRow, cn, euros, useWindow } from "../ui";
import { DOCUMENT_COLUMNS, type DocumentColumn, type SortOrder, dayOf, formatDay, kindLabel, marked, rowDetail, rowMark } from "./describe";
import { MailMark } from "./MailText";
import { PageImage } from "./PageImage";
import { TableMark } from "./StatementTable";

type RowsProps = {
  rows: DocumentRow[];
  chosen: number | null;
  picked: number[];
  statesShown: boolean;
  hits: Map<number, SearchHit> | null;
  search: string;
  /** From M on the list is a table with these columns, null for the rows of S. */
  columns?: DocumentColumn[] | null;
  /** The order the head of a column sets, where the column has one. */
  order?: SortOrder;
  onOrder?: (order: SortOrder) => void;
  onChoose: (document: number, mods: { toggle: boolean; range: boolean }) => void;
  onLarge: () => void;
  onOpen: (document: number) => void;
  onRemove: (document: number) => void;
};

/**
 * The rows of Dokumente, drawn only where they are in view, so 5,000 documents open and scroll like fifty. A row
 * chosen from outside, such as by a jump, is scrolled into view.
 */
export function DocumentRows({ rows, chosen, picked, statesShown, hits, search, columns = null, order, onOrder, onChoose, onLarge, onOpen, onRemove }: RowsProps) {
  const view = useRef<HTMLDivElement>(null);
  /** The modifiers of the click that chooses a row; a choice by the keys has none. */
  const mods = useRef({ toggle: false, range: false });
  const chooseRow = (document: number) => {
    onChoose(document, mods.current);
    mods.current = { toggle: false, range: false };
  };
  const drawn = useWindow(view, rows.length);
  useChosenInView(view, drawn.row, rowIndex(rows, chosen));
  const template = columns ? { gridTemplateColumns: `minmax(0,1fr) ${columns.map((key) => `${columnOf(key)?.width ?? 96}px`).join(" ")}` } : undefined;
  const isSelected = (row: DocumentRow) => chosen === row.id || picked.includes(row.id);
  return (
    <div ref={view} className="min-h-0 flex-1 overflow-y-auto" onKeyDownCapture={(event) => toFirstOrLast(event, rows, view, chooseRow)}>
      {columns && <TableHead columns={columns} template={template} order={order} onOrder={onOrder} />}
      <List label="Dokumente">
        {drawn.above > 0 && <div aria-hidden style={{ height: drawn.above }} />}
        {rows.slice(drawn.start, drawn.end).map((row) => (
          <div
            key={row.id}
            className="contents"
            onClickCapture={(event) => {
              mods.current = { toggle: event.ctrlKey || event.metaKey, range: event.shiftKey };
            }}
            onKeyDown={(event) => {
              if (chosen !== row.id) return;
              if (isKey("large", event)) onLarge();
              else if (isKey("open", event)) onOpen(row.id);
              else if (isKey("remove", event)) onRemove(row.id);
              else return;
              event.preventDefault();
            }}
          >
            {columns ? (
              <TableRow row={row} columns={columns} template={template} statesShown={statesShown} selected={isSelected(row)} onSelect={() => chooseRow(row.id)} />
            ) : (
              <ListRow title={row.name} detail={detailOf(row, hits?.get(row.id)?.line, search)} leading={<RowLeading row={row} />} state={statesShown ? rowMark(row) : undefined} selected={isSelected(row)} onSelect={() => chooseRow(row.id)} />
            )}
          </div>
        ))}
        {drawn.below > 0 && <div aria-hidden style={{ height: drawn.below }} />}
      </List>
    </div>
  );
}

function rowIndex(rows: DocumentRow[], chosen: number | null): number | null {
  const index = chosen === null ? -1 : rows.findIndex((row) => row.id === chosen);
  return index < 0 ? null : index;
}

function columnOf(key: DocumentColumn) {
  return DOCUMENT_COLUMNS.find((one) => one.key === key);
}

/** Scrolls the chosen row into view. Only a new choice scrolls, not every move of the window of rows drawn. */
function useChosenInView(view: RefObject<HTMLDivElement | null>, rowHeight: number, index: number | null) {
  useEffect(() => {
    const element = view.current;
    if (!element || index === null || rowHeight <= 0) return;
    const top = index * rowHeight;
    if (top < element.scrollTop || top + rowHeight > element.scrollTop + element.clientHeight) element.scrollTop = top - element.clientHeight / 2;
  }, [index, rowHeight > 0]);
}

/** Home and End lead to the first and the last of all rows, not of the rows drawn. */
function toFirstOrLast(event: React.KeyboardEvent, rows: DocumentRow[], view: RefObject<HTMLDivElement | null>, chooseRow: (document: number) => void) {
  const target = event.key === "Home" ? rows[0] : event.key === "End" ? rows.at(-1) : undefined;
  if (!target || !(event.target instanceof HTMLElement) || event.target.getAttribute("role") !== "option") return;
  event.preventDefault();
  event.stopPropagation();
  chooseRow(target.id);
  const focus = () => view.current?.querySelector<HTMLElement>('[aria-selected="true"]')?.focus();
  requestAnimationFrame(() => requestAnimationFrame(focus));
}

/**
 * A row found by its text shows the line that matched, its words marked. Else its detail as text, which the row also
 * gives as its title.
 */
function detailOf(row: DocumentRow, line: string | null | undefined, search: string): ReactNode {
  if (!line) return rowDetail(row);
  return marked(line, search).map((part, place) => (part.hit ? <mark key={place} className="rounded-[3px] bg-selected px-0.5 text-fg">{part.text}</mark> : <span key={place}>{part.text}</span>));
}

function RowLeading({ row }: { row: DocumentRow }) {
  if (row.fileType === "mail") return <MailMark className="h-10 w-8 rounded-[3px] shadow-panel" />;
  if (row.fileType === "csv") return <TableMark className="h-10 w-8 rounded-[3px] shadow-panel" />;
  return <PageImage document={row.id} width={160} label={`Erste Seite von ${row.name}`} className="h-10 w-8 rounded-[3px] shadow-panel" />;
}

function TableHead({ columns, template, order, onOrder }: { columns: DocumentColumn[]; template?: CSSProperties; order?: SortOrder; onOrder?: (order: SortOrder) => void }) {
  return (
    <div className="sticky top-0 z-10 grid gap-3 bg-surface/95 px-3.5 pt-2 pb-1 text-small text-fg-muted backdrop-blur-sm" style={template}>
      <HeadCell label="Name" order="name" current={order} onOrder={onOrder} />
      {columns.map((key) => (
        <HeadCell key={key} label={columnOf(key)?.label ?? key} order={key === "day" ? "day" : key === "amount" ? "amount" : undefined} current={order} onOrder={onOrder} right={key === "amount" || key === "paid"} />
      ))}
    </div>
  );
}

/** The head of a column of the table: a button where the column has an order, else its name. */
function HeadCell({ label, order, current, onOrder, right = false }: { label: string; order?: SortOrder; current?: SortOrder; onOrder?: (order: SortOrder) => void; right?: boolean }) {
  if (!order || !onOrder) return <span className={cn("truncate", right && "text-right")}>{label}</span>;
  return (
    <button type="button" aria-pressed={current === order} onClick={() => onOrder(order)} className={cn("truncate rounded-[4px] text-left hover:text-fg", right && "text-right", current === order && "font-medium text-fg")}>
      {label}
    </button>
  );
}

/** A row of the table of Dokumente: the name and the columns that fit, in one line. */
function TableRow({ row, columns, template, statesShown, selected, onSelect }: { row: DocumentRow; columns: DocumentColumn[]; template?: CSSProperties; statesShown: boolean; selected: boolean; onSelect: () => void }) {
  return (
    <div
      role="option"
      aria-selected={selected}
      tabIndex={selected ? 0 : -1}
      onClick={onSelect}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return;
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault();
          onSelect();
        }
      }}
      className={cn("grid h-11 cursor-default items-center gap-3 rounded-row px-2.5 text-body outline-offset-[-2px] transition-quick select-none", selected ? "bg-selected" : "hover:bg-hover")}
      style={template}
    >
      <span className="truncate font-medium">{row.name}</span>
      {columns.map((key) => (
        <span key={key} className="flex min-w-0 flex-col">
          <TableCell row={row} column={key} statesShown={statesShown} />
        </span>
      ))}
    </div>
  );
}

function TableCell({ row, column, statesShown }: { row: DocumentRow; column: DocumentColumn; statesShown: boolean }) {
  if (column === "state") return statesShown ? <Capsule tone={rowMark(row).tone}>{rowMark(row).label}</Capsule> : <span />;
  if (column === "day") return <span className="tabular-nums text-fg-muted">{formatDay(dayOf(row))}</span>;
  if (column === "amount") return <span className="text-right font-medium tabular-nums">{row.cents === null ? "" : euros(row.cents)}</span>;
  if (column === "kind") return <span className="truncate text-fg-muted">{kindLabel(row.kind)}</span>;
  if (column === "sender") return <span className="truncate text-fg-muted">{row.sender ?? ""}</span>;
  return <span className="text-right tabular-nums text-fg-muted">{row.payment === "paid" && row.paymentDay ? formatDay(row.paymentDay) : ""}</span>;
}
