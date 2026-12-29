import type { MouseEvent } from "react";
import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Connect, KeysForm } from "./SetupScreens";
import { useWhoop } from "./useWhoop";
import { Week } from "./Week";
import "./App.css";

/** Drags the widget by any part that isn't a control. */
function drag(event: MouseEvent) {
  const onControl = (event.target as Element).closest("button, input");
  if (event.button !== 0 || onControl || !isTauri()) return;
  getCurrentWindow().startDragging().catch(console.error);
}

export default function App() {
  const { setup, setSetup, days, error, clearError, saveKeys, openDashboard, connect } = useWhoop();

  const changeKeys = () => {
    clearError();
    setSetup("keys");
  };

  return (
    <main className="card" onMouseDown={drag}>
      {setup === "keys" ? (
        <KeysForm
          onSave={saveKeys}
          onOpenDashboard={openDashboard}
          error={error}
        />
      ) : setup === "login" ? (
        <Connect
          onConnect={connect}
          onChangeKeys={changeKeys}
          error={error}
        />
      ) : days?.length ? (
        <Week days={days} error={error} />
      ) : (
        <p className="message">
          {error ?? (days ? "No WHOOP data yet." : "Loading…")}
        </p>
      )}
    </main>
  );
}
