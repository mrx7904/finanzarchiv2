// The list of pages of "Einstellungen" (#165): three groups parted by a gap and without a title, as the sidebar is,
// each page with the plain icon that says it. A page with a problem carries the danger dot, the only colour here.
import { Icon, cn, type Step } from "../ui";
import { frameOf, pageGroups, settingsPages, type SettingsPageId } from "./steps";

type PageListProps = {
  page: SettingsPageId;
  /** The pages where something is wrong. */
  problems: ReadonlySet<SettingsPageId>;
  onPage: (page: SettingsPageId) => void;
  step: Step;
};

export function PageList({ page, problems, onPage, step }: PageListProps) {
  const frame = frameOf(step);
  return (
    <nav aria-label="Seiten der Einstellungen" className="flex min-h-0 flex-col overflow-y-auto" style={{ gap: frame.navGap, paddingBottom: frame.pad[2] }}>
      {pageGroups.map((group) => (
        <div key={group[0]} role="group" data-page-group className="flex shrink-0 flex-col gap-0.5">
          {group.map((id) => {
            const entry = settingsPages.find((one) => one.id === id);
            if (!entry) return null;
            const here = id === page;
            return (
              <button
                key={id}
                type="button"
                aria-current={here ? "page" : undefined}
                onClick={() => onPage(id)}
                className={cn("flex shrink-0 items-center gap-2.5 rounded-row px-2.5 text-left text-fg transition-quick", here ? "bg-selected font-medium" : "hover:bg-hover")}
                style={{ height: frame.navRow }}
              >
                <Icon name={entry.icon} size={frame.navIcon} className={here ? undefined : "text-fg-muted"} />
                <span className="min-w-0 flex-1 truncate">{entry.label}</span>
                {problems.has(id) && <span role="img" aria-label="Problem" title="Hier stimmt etwas nicht" className="size-2 shrink-0 rounded-full bg-danger" />}
              </button>
            );
          })}
        </div>
      ))}
    </nav>
  );
}
