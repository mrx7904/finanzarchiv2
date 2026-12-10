// A table and a list to read, not to pick from, such as the parts of an answer of the chat: no row is chosen, no
// zebra, a hairline under the head only. A table wider than its room scrolls inside its own box, so the page never
// scrolls sideways. The box is `relative`, so the hidden head of the last column stays inside it and the scroll of the
// talk, where it would otherwise stand below the view and let the view scroll.
import type { ReactNode } from "react";
import { cn } from "./motion";

type PlainTableProps = {
  /** Names the table for a screen reader. */
  label?: string;
  columns: string[];
  /** A row with fewer cells than columns leaves the rest empty, one with more drops what has no column. */
  rows: string[][];
  /** The columns of amounts, set right-aligned in tabular digits. */
  amounts?: boolean[];
  /** A last column without a visible head, such as the marks of each row; `label` names it for a screen reader. */
  extra?: { label: string; cells: ReactNode[] };
};

const CELL = "px-3 py-1.5 align-top first:pl-0 last:pr-0";
const AMOUNT_CELL = "text-right whitespace-nowrap tabular-nums";

export function PlainTable({ label, columns, rows, amounts = [], extra }: PlainTableProps) {
  return (
    <div className="relative max-w-full min-w-0 overflow-x-auto">
      <table aria-label={label} className="border-collapse">
        <thead>
          <tr className="border-b border-line">
            {columns.map((column, at) => (
              <th key={at} scope="col" className={cn(CELL, "text-small font-medium whitespace-nowrap text-fg-muted", amounts[at] ? "text-right" : "text-left")}>
                {column}
              </th>
            ))}
            {extra && (
              <th scope="col" className={CELL}>
                <span className="sr-only">{extra.label}</span>
              </th>
            )}
          </tr>
        </thead>
        <tbody>
          {rows.map((row, at) => (
            <tr key={at}>
              {columns.map((_, column) => (
                <td key={column} className={cn(CELL, amounts[column] && AMOUNT_CELL)}>
                  {row[column] ?? ""}
                </td>
              ))}
              {extra && <td className={CELL}>{extra.cells[at]}</td>}
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

export function PlainList({ items }: { items: ReactNode[] }) {
  return (
    <ul className="flex list-disc flex-col gap-1 pl-5 marker:text-fg-muted">
      {items.map((item, at) => (
        <li key={at}>{item}</li>
      ))}
    </ul>
  );
}
