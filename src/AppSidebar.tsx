import { IntakeLine } from "./intake/IntakeLine";
import { KEYS, isMac, keyLabel } from "./keys";
import type { ViewId } from "./navigation";
import { Glide, Icon, Kbd, SidebarRow } from "./ui";
import { VIEW_GROUPS } from "./views";

type AppSidebarProps = {
  rail: boolean;
  view: ViewId;
  waiting: number;
  onSearch: () => void;
  onGo: (view: ViewId) => void;
  onModel: () => void;
};

export function AppSidebar({ rail, view, waiting, onSearch, onGo, onModel }: AppSidebarProps) {
  return (
    <div className={`relative flex min-h-0 flex-1 flex-col gap-4 pb-3 ${rail ? "items-center px-2" : "px-3"}`}>
      <Glide of="aria-current=page" />
      {rail ? (
        <button type="button" aria-label="Suchen" title={`Suchen (${keyLabel(KEYS.quickSearch, isMac)})`} onClick={onSearch} className="flex size-8 items-center justify-center rounded-row bg-field text-fg-muted shadow-[inset_0_0_0_1px_var(--line)]">
          <Icon name="search" size={15} />
        </button>
      ) : (
        <button
          type="button"
          onClick={onSearch}
          className="flex h-(--control-height) items-center gap-2 rounded-control bg-field px-2.5 text-fg-muted shadow-[inset_0_0_0_1px_var(--line)] transition-quick hover:text-fg"
        >
          <Icon name="search" size={15} />
          <span className="flex-1 text-left">Suchen</span>
          <Kbd>{isMac ? "⌘" : "Strg"}</Kbd>
          <Kbd>K</Kbd>
        </button>
      )}
      <nav aria-label="Ansichten" className="flex flex-1 flex-col gap-4">
        {VIEW_GROUPS.map((group) => (
          <ul key={group[0]?.id} className="flex flex-col gap-px">
            {group.map((entry) => (
              <li key={entry.id}>
                <SidebarRow rail={rail} label={entry.label} icon={entry.icon} count={entry.id === "review" ? waiting : undefined} selected={view === entry.id} onSelect={() => onGo(entry.id)} />
              </li>
            ))}
          </ul>
        ))}
      </nav>
      <div className="flex flex-col gap-px">
        <IntakeLine rail={rail} onModel={onModel} />
        <SidebarRow rail={rail} label="Einstellungen" icon="gear" selected={view === "settings"} onSelect={() => onGo("settings")} />
      </div>
    </div>
  );
}
