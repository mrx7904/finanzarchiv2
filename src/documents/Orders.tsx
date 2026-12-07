import { useCallback, useEffect, useState } from "react";
import { type InvoiceCandidate, type OrderRow_Serialize as OrderRow, commands } from "../bindings";
import { formatIsoDay } from "../money/describe";
import { useIntakeChanged } from "../intake/useIntakeChanged";
import { Button, Dialog, EmptyState, Failure, List, ListRow, LoadingRows, cn, columnStyle, useColumn } from "../ui";
import { orderCountsLine, orderState } from "./describe";

// "Bestellungen", a page below Dokumente: every order the mails of Amazon told, "fehlt" or "vollständig", beside it
// its invoice. "Rechnung zuordnen …" lists the invoices no order holds, the likeliest first; "Braucht keine Rechnung"
// ends the "fehlt" of an order that gets none, and "Rückgängig" brings it back. The app never signs in at Amazon.
export function OrdersPage({ onOpenDocument }: { onOpenDocument: (document: number) => void }) {
  const [chosen, setChosen] = useState<number | null>(null);
  const [width, divider] = useColumn({ key: "orders.list", initial: 380, least: 280, most: 560, side: "left", label: "Breite der Liste" });
  const { orders, failure, reload, setNeedsInvoice } = useOrders();
  if (orders !== null && orders.length === 0) {
    return (
      <div className="flex flex-1 items-center justify-center">
        <EmptyState icon="receipt" title="Noch keine Bestellung" hint="Bestellungen kommen aus den Mails von Amazon." />
      </div>
    );
  }
  const selected = orders?.find((order) => order.id === chosen) ?? null;
  return (
    <div style={columnStyle("--list", width)} className="grid min-h-0 flex-1 grid-cols-[var(--list)_minmax(0,1fr)] gap-4 px-6 pt-4 pb-6">
      <section aria-label="Bestellungen" className="relative flex min-h-0 flex-col rounded-panel bg-surface shadow-panel">
        {divider}
        <span className="border-b border-line p-3 text-small text-fg-muted tabular-nums">{orders ? orderCountsLine(orders) : ""}</span>
        <div className="min-h-0 flex-1 overflow-y-auto">
          {orders === null && failure ? (
            <Failure text={failure} className="p-4" />
          ) : orders === null ? (
            <LoadingRows loading />
          ) : (
            <List label="Bestellungen">
              {orders.map((order) => (
                <ListRow key={order.id} title={`${order.shop} ${order.number}`} detail={order.invoiceName ?? (order.noInvoice ? "Braucht keine Rechnung" : dayAndTotal(order))} state={orderState(order)} selected={order.id === chosen} onSelect={() => setChosen(order.id)} />
              ))}
            </List>
          )}
        </div>
      </section>
      <section aria-label="Bestellung" className="flex min-h-0 flex-col gap-3 self-start rounded-panel bg-surface p-4 shadow-panel">
        {selected ? <OrderDetail order={selected} failure={orders !== null ? failure : null} onOpenDocument={onOpenDocument} onNeedsInvoice={(value) => void setNeedsInvoice(selected.id, value)} onAssigned={() => void reload()} /> : <p className="text-fg-muted">Keine Bestellung gewählt</p>}
      </section>
    </div>
  );
}

function useOrders() {
  const [orders, setOrders] = useState<OrderRow[] | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  const reload = useCallback(async () => {
    const result = await commands.listOrders();
    if (result.status === "ok") setOrders(result.data);
    setFailure(result.status === "error" ? result.error.message : null);
  }, []);
  useEffect(() => {
    void reload();
  }, [reload]);
  // A mail read in the background brings orders and invoices, as it brings documents to the other lists.
  useIntakeChanged(() => void reload());
  const setNeedsInvoice = async (order: number, value: boolean) => {
    const result = await commands.setOrderNeedsInvoice(order, value);
    if (result.status === "error") {
      setFailure(result.error.message);
      return;
    }
    await reload();
  };
  return { orders, failure, reload, setNeedsInvoice };
}

function dayAndTotal(order: OrderRow): string {
  return [order.day ? formatIsoDay(order.day) : null, order.total].filter(Boolean).join(" · ");
}

type DetailProps = { order: OrderRow; failure: string | null; onOpenDocument: (document: number) => void; onNeedsInvoice: (value: boolean) => void; onAssigned: () => void };

function OrderDetail({ order, failure, onOpenDocument, onNeedsInvoice, onAssigned }: DetailProps) {
  const [assigning, setAssigning] = useState(false);
  const invoice = order.invoice;
  return (
    <>
      <span className="font-medium tabular-nums">
        {order.shop} {order.number}
      </span>
      <span className="text-small text-fg-muted tabular-nums">{dayAndTotal(order)}</span>
      <div className="flex items-center gap-2.5 rounded-row border border-line px-3 py-2">
        <span className={cn("size-2 shrink-0 rounded-full", invoice !== null ? "bg-ok" : order.noInvoice ? "bg-fg-muted" : "bg-danger")} />
        {invoice !== null ? (
          <button type="button" className="min-w-0 flex-1 truncate text-left hover:underline" onClick={() => onOpenDocument(invoice)}>
            {order.invoiceName ?? "Rechnung"}
          </button>
        ) : order.noInvoice ? (
          <>
            <span className="flex-1 text-fg-muted">Braucht keine Rechnung</span>
            <Button size="small" kind="plain" onClick={() => onNeedsInvoice(true)}>
              Rückgängig
            </Button>
          </>
        ) : (
          <span className="flex-1">Rechnung fehlt</span>
        )}
      </div>
      {invoice === null && (
        <div className="flex justify-end gap-2">
          {!order.noInvoice && (
            <Button kind="plain" onClick={() => onNeedsInvoice(false)}>
              Braucht keine Rechnung
            </Button>
          )}
          <Button onClick={() => setAssigning(true)}>Rechnung zuordnen …</Button>
        </div>
      )}
      <Failure text={failure} />
      <AssignDialog
        open={assigning}
        order={order.id}
        onClose={() => setAssigning(false)}
        onAssigned={() => {
          setAssigning(false);
          onAssigned();
        }}
      />
    </>
  );
}

/** Picking one of the invoices is the answer of the dialog. */
function AssignDialog({ open, order, onClose, onAssigned }: { open: boolean; order: number; onClose: () => void; onAssigned: () => void }) {
  const [candidates, setCandidates] = useState<InvoiceCandidate[] | null>(null);
  const [picked, setPicked] = useState<number | null>(null);
  const [failure, setFailure] = useState<string | null>(null);
  useEffect(() => {
    if (!open) return;
    setPicked(null);
    setFailure(null);
    void commands.orderInvoiceCandidates(order).then((result) => {
      if (result.status === "ok") setCandidates(result.data);
      else setFailure(result.error.message);
    });
  }, [open, order]);
  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Welche Rechnung gehört zur Bestellung?"
      actions={
        <>
          <Button onClick={onClose}>Abbrechen</Button>
          <Button
            kind="primary"
            disabled={picked === null}
            onClick={() => {
              if (picked !== null)
                void commands.assignOrderInvoice(order, picked).then((result) => {
                  if (result.status === "ok") onAssigned();
                  else setFailure(result.error.message);
                });
            }}
          >
            Zuordnen
          </Button>
        </>
      }
    >
      <Failure text={failure} />
      {candidates && candidates.length === 0 ? (
        <p className="text-fg-muted">Keine Rechnung ohne Bestellung</p>
      ) : (
        <List label="Rechnungen">
          {(candidates ?? []).map((candidate) => (
            <ListRow key={candidate.document} title={candidate.name} detail={candidate.day ? formatIsoDay(candidate.day) : undefined} figure={candidate.gross ?? ""} selected={picked === candidate.document} onSelect={() => setPicked(candidate.document)} />
          ))}
        </List>
      )}
    </Dialog>
  );
}
