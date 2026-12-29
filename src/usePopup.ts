import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type { Setup } from "./useWhoop";

/** Matches the closing transition on .pop in App.css. */
const CLOSE_MS = 260;

/**
 * Runs `callback` once the window is really drawing. It has only just been
 * shown when the hotkey arrives, and would miss the start of an animation.
 */
const whenDrawing = (callback: () => void) =>
  requestAnimationFrame(() => requestAnimationFrame(callback));

/** Whether the pop-up is out. Each press of the hotkey opens or closes it. */
export function usePopup(setup: Setup | null, onOpen: () => void) {
  const [open, setOpen] = useState(false);
  const settingUp = setup === "keys" || setup === "login";
  const latestOnOpen = useRef(onOpen);
  latestOnOpen.current = onOpen;

  useEffect(() => {
    const toggle = () => whenDrawing(() => setOpen((open) => !open));
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
      // A stand-in for the hotkey when previewing in a browser.
      if (!isTauri() && event.key === "F2" && !event.repeat) toggle();
    };
    window.addEventListener("keydown", onKeyDown);
    const subscription = isTauri() ? listen("hotkey", toggle) : null;
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      subscription?.then((unlisten) => unlisten()).catch(console.error);
    };
  }, []);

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

  // It mustn't take focus from what you're doing, but typing the keys needs it.
  useEffect(() => {
    if (!isTauri()) return;
    const window = getCurrentWindow();
    window
      .setFocusable(settingUp)
      .then(() => (settingUp && open ? window.setFocus() : undefined))
      .catch(console.error);
  }, [settingUp, open]);

  const close = useCallback(() => setOpen(false), []);
  return { open, close };
}
