import { useCallback, useEffect, useRef, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

/** Mirrors `Setup` in src-tauri/src/whoop.rs. */
export type Setup = "keys" | "login" | "ready";

/** Mirrors `Day` in src-tauri/src/whoop.rs. */
export type Day = {
  start: string;
  woke: string | null;
  recovery: number | null;
  hrvMs: number | null;
  restingBpm: number | null;
  asleepMs: number | null;
  strain: number | null;
  calories: number | null;
};

const REFRESH_EVERY = 10 * 60_000;
/** Opening the pop-up refreshes too, unless the numbers are newer than this. */
const FRESH_FOR = 60_000;

/** In a browser, /?setup=keys, /?setup=login, /?pending and /?offline preview those states. */
const demo = new URLSearchParams(location.search);

/** The longest reason a sign-in can fail with. Add &refused to a setup preview to see it. */
const REFUSED =
  "Add this redirect URL to your WHOOP app: http://localhost:3000/api/auth/callback";

/** Made-up numbers, oldest first, for working on the UI in a browser. */
function demoWeek(): Day[] {
  const scores = [58, 81, 29, 47, 90, 64, 72];
  return scores.map((recovery, index) => {
    const woke = new Date();
    woke.setDate(woke.getDate() - (scores.length - 1 - index));
    woke.setHours(7, 40, 0, 0);
    const pending = index === scores.length - 1 && demo.has("pending");
    return {
      start: new Date(woke.getTime() - 8 * 3_600_000).toISOString(),
      woke: pending ? null : woke.toISOString(),
      recovery: pending ? null : recovery,
      hrvMs: pending ? null : 38 + recovery * 0.5,
      restingBpm: pending ? null : 62 - recovery / 9,
      asleepMs: pending ? null : (5.4 + recovery / 36) * 3_600_000,
      strain: pending ? 0.1 : 6 + ((index * 37) % 11) * 1.1,
      calories: pending ? 610 : 1850 + ((index * 5309) % 1400),
    };
  });
}

export function useWhoop() {
  const [setup, setSetup] = useState<Setup | null>(null);
  const [days, setDays] = useState<Day[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!isTauri()) {
      setSetup((demo.get("setup") as Setup | null) ?? "ready");
      return;
    }
    const subscription = listen<Setup>("setup", ({ payload }) => {
      setSetup(payload);
      if (payload !== "ready") setDays(null);
    });
    subscription
      .then(() => invoke<Setup>("setup"))
      .then(setSetup)
      .catch((reason) => setError(String(reason)));
    return () => {
      subscription.then((unlisten) => unlisten()).catch(console.error);
    };
  }, []);

  const refresh = useRef(() => {});
  const refreshIfOld = useCallback(() => refresh.current(), []);

  useEffect(() => {
    if (setup !== "ready") return;
    if (!isTauri()) {
      setDays(demoWeek());
      if (demo.has("offline")) setError("Can't reach WHOOP.");
      return;
    }
    let stopped = false;
    // After a failure the last numbers stay up, with the reason beside them.
    let asked = 0;
    const load = () => {
      asked = Date.now();
      invoke<Day[]>("week").then(
        (week) => {
          if (stopped) return;
          setDays(week);
          setError(null);
        },
        (reason) => {
          if (!stopped) setError(String(reason));
        },
      );
    };
    load();
    refresh.current = () => {
      if (Date.now() - asked > FRESH_FOR) load();
    };
    const timer = setInterval(load, REFRESH_EVERY);
    const subscription = listen("refresh", load);
    return () => {
      stopped = true;
      refresh.current = () => {};
      clearInterval(timer);
      subscription.then((unlisten) => unlisten()).catch(console.error);
    };
  }, [setup]);

  const saveKeys = useCallback(async (id: string, secret: string) => {
    setError(null);
    if (!isTauri()) {
      return demo.has("refused") ? setError(REFUSED) : setSetup("login");
    }
    await invoke("save_keys", { id, secret }).catch((reason) =>
      setError(String(reason)),
    );
  }, []);

  const openDashboard = useCallback(() => {
    if (!isTauri()) return;
    invoke("open_dashboard").catch((reason) => setError(String(reason)));
  }, []);

  const clearError = useCallback(() => setError(null), []);

  const connect = useCallback(async () => {
    setError(null);
    if (!isTauri()) {
      return demo.has("refused") ? setError(REFUSED) : setSetup("ready");
    }
    await invoke("connect").catch((reason) => setError(String(reason)));
  }, []);

  return {
    setup,
    setSetup,
    days,
    error,
    clearError,
    refresh: refreshIfOld,
    saveKeys,
    openDashboard,
    connect,
  };
}
