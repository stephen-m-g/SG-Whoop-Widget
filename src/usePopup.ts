import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Setup } from "./useWhoop";

/** Matches the closing transition on .pop in App.css. */
const CLOSE_MS = 260;

/**
 * Runs `callback` once the window is really drawing. It has only just been
 * shown when the hotkey arrives, and would miss the start of an animation.
 */
const whenDrawing = (callback: () => void) =>
  requestAnimationFrame(() => requestAnimationFrame(callback));

/**
 * Whether the pop-up is out. Each press of the hotkey opens or closes it. It also
 * closes with the other widgets, when you go to another window.
 */
export function usePopup(setup: Setup | null, onOpen: () => void) {
  const [open, setOpen] = useState(false);
  const settingUp = setup === "keys" || setup === "login";
  const latestOnOpen = useRef(onOpen);
  latestOnOpen.current = onOpen;
  // Setting up takes going to the browser and back, so it stays out for that.
  const stay = useRef(settingUp);
  stay.current = settingUp;

  const close = useCallback(() => setOpen(false), []);
  /** Closes this and any other widgets that are out. */
  const closeAll = useCallback(() => {
    setOpen(false);
    if (isTauri()) invoke("close_widgets").catch(console.error);
  }, []);

  useEffect(() => {
    const toggle = () => whenDrawing(() => setOpen((open) => !open));
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") closeAll();
      // A stand-in for the hotkey when previewing in a browser.
      if (!isTauri() && event.key === "F2" && !event.repeat) toggle();
    };
    window.addEventListener("keydown", onKeyDown);
    const subscriptions = isTauri()
      ? [
          listen("hotkey", toggle),
          listen("open", () => whenDrawing(() => setOpen(true))),
          listen("close", () => {
            if (!stay.current) setOpen(false);
          }),
        ]
      : [];
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      for (const subscription of subscriptions) {
        subscription.then((unlisten) => unlisten()).catch(console.error);
      }
    };
  }, [closeAll]);

  useEffect(() => {
    if (open) {
      latestOnOpen.current();
      return;
    }
    if (!isTauri()) return;
    const timer = setTimeout(() => {
      invoke("hide_panel").catch(console.error);
    }, CLOSE_MS);
    return () => clearTimeout(timer);
  }, [open]);

  // There's no other sign of the widget, so it comes out by itself to be set up.
  useEffect(() => {
    if (!settingUp) return;
    if (isTauri()) invoke("show_panel").catch(console.error);
    whenDrawing(() => setOpen(true));
  }, [settingUp]);

  return { open, close, closeAll };
}
