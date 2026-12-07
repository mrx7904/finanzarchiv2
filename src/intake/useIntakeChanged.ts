import { useEffect, useRef } from "react";
import { events } from "../bindings";

/** Two hundred files report two hundred changes, and one reload a moment later shows them all. */
const RELOAD_AT_MOST_EVERY_MS = 150;

/** Calls `reload` when the queue changed, at most every `RELOAD_AT_MOST_EVERY_MS`. */
export function useIntakeChanged(reload: () => void) {
  const latest = useRef(reload);
  latest.current = reload;
  useEffect(() => {
    let timer: ReturnType<typeof setTimeout> | null = null;
    const stop = events.intakeChanged.listen(() => {
      if (timer !== null) return;
      timer = setTimeout(() => {
        timer = null;
        latest.current();
      }, RELOAD_AT_MOST_EVERY_MS);
    });
    return () => {
      if (timer !== null) clearTimeout(timer);
      void stop.then((unlisten) => unlisten());
    };
  }, []);
}
