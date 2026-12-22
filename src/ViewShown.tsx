import { Chat } from "./chat/Chat";
import { Documents } from "./documents/Documents";
import { OrdersPage } from "./documents/Orders";
import { Evaluations } from "./evaluations/Evaluations";
import { accountsOverview, type Jumps } from "./jumps";
import { Accounts } from "./money/Accounts";
import { Bookings } from "./money/Bookings";
import { RecurringPage } from "./money/Recurring";
import type { Nav, Places } from "./navigation";
import { Review } from "./review/Review";
import { Settings } from "./settings/Settings";
import { Start } from "./start/Start";
import { Taxes } from "./taxes/Taxes";

type ViewShownProps = {
  nav: Nav;
  jumps: Jumps;
  version: string | null;
  onWaitingChanged: () => void;
  focusing: boolean;
  onFocus: (on: boolean) => void;
};

/** The view of the sidebar the navigation stands on. It comes in once when the owner changes to it. */
export function ViewShown(props: ViewShownProps) {
  return (
    <div key={props.nav.view} className="fa-view flex min-h-0 flex-1 flex-col">
      <ViewAt {...props} />
    </div>
  );
}

/** The view at its place. */
function ViewAt({ nav, jumps, version, onWaitingChanged, focusing, onFocus }: ViewShownProps) {
  const { review, documents, accounts, evaluations, settings } = nav.places;
  const { openDocument, openBooking, openFiltered, openRecurring, openSettings, openEvaluations } = jumps;
  switch (nav.view) {
    case "documents":
      return documents.orders ? (
        <OrdersPage onOpenDocument={openDocument} />
      ) : (
        <Documents
          focus={documents.focus}
          initialState={documents.state}
          onChoose={(focus) => jumps.set({ view: "documents", place: { focus, orders: false } })}
          onJump={openDocument}
          onOpenBooking={openBooking}
          onQuestion={(at) => jumps.jump({ view: "review", place: at })}
          onOrders={() => jumps.set({ view: "documents", place: { ...documents, orders: true } })}
          onWaitingChanged={onWaitingChanged}
        />
      );
    case "chat":
      return <Chat onOpenDocument={openDocument} onOpenBooking={openBooking} onBookings={openFiltered} />;
    case "taxes":
      return <Taxes onOpenDocument={openDocument} onOpenBooking={openBooking} />;
    case "start":
      return <StartShown jumps={jumps} />;
    case "evaluations":
      return (
        <Evaluations
          year={evaluations.year}
          page={evaluations.page}
          onPage={openEvaluations}
          onOpenDocument={openDocument}
          onYear={(year) => jumps.set({ view: "evaluations", place: { ...evaluations, year } })}
          onBookings={openFiltered}
          onRecurring={openRecurring}
          onBooking={openBooking}
        />
      );
    case "settings":
      return <Settings page={settings.page} onPage={openSettings} onBookings={openFiltered} version={version} />;
    case "review":
      return (
        <main className="flex min-h-0 flex-1 flex-col items-center gap-6 overflow-y-auto px-8 py-8">
          <Review at={review} onAt={(at) => jumps.set({ view: "review", place: at })} onAnswered={onWaitingChanged} focusing={focusing} onFocus={onFocus} />
        </main>
      );
    case "accounts":
      return <AccountsShown accounts={accounts} jumps={jumps} />;
  }
}

function StartShown({ jumps }: { jumps: Jumps }) {
  return (
    <Start
      onOpenDocument={jumps.openDocument}
      onBooking={jumps.openBooking}
      onBookings={jumps.openFiltered}
      onRecurring={jumps.openRecurring}
      onSalary={() => jumps.openEvaluations("gehalt")}
      onTarget={(target) => {
        if (target.view === "review") jumps.go("review");
        else if (target.view === "evaluations") jumps.go("evaluations");
        else if (target.view === "orders") jumps.jump({ view: "documents", place: { focus: null, orders: true } });
        else if (target.view === "documents") jumps.jump({ view: "documents", place: { focus: null, orders: false, state: target.state } });
        else if (target.view === "accounts") jumps.jump({ view: "accounts", place: accountsOverview() });
        else jumps.openSettings(target.page);
      }}
    />
  );
}

function AccountsShown({ accounts, jumps }: { accounts: Places["accounts"]; jumps: Jumps }) {
  const keep = (place: Places["accounts"]) => jumps.set({ view: "accounts", place });
  if (accounts.recurring) return <RecurringPage onBookings={(text) => jumps.openBookings(null, text)} onBooking={jumps.openBooking} />;
  if (accounts.bookingsOf === undefined) {
    return (
      <Accounts
        onOpenDocument={jumps.openDocument}
        onReview={() => jumps.go("review")}
        onRecurring={() => keep({ ...accountsOverview(), recurring: true })}
        onOpen={(account) => keep({ bookingsOf: account ? { id: account.id, name: account.name } : null, text: "" })}
        onBookings={(account, filter) => jumps.jump({ view: "accounts", place: { bookingsOf: account, text: "", filter } })}
      />
    );
  }
  return (
    <Bookings
      account={accounts.bookingsOf ?? null}
      text={accounts.text}
      filter={accounts.filter}
      booking={accounts.booking}
      onOpenDocument={jumps.openDocument}
      onClearText={() => keep({ ...accounts, text: "" })}
      onClearFilter={() => keep({ ...accounts, filter: undefined })}
      onRenamed={(name) => accounts.bookingsOf && keep({ ...accounts, bookingsOf: { ...accounts.bookingsOf, name } })}
      onRemoved={() => keep(accountsOverview())}
    />
  );
}
