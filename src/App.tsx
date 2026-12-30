import { invoke, isTauri } from "@tauri-apps/api/core";
import Orb, { type Page } from "./Orb";
import { Connect, KeysForm } from "./SetupScreens";
import { usePopup } from "./usePopup";
import { useWhoop } from "./useWhoop";
import "./App.css";

export default function App() {
  const whoop = useWhoop();
  const { setup, days, error } = whoop;
  const { open, close, closeAll } = usePopup(setup, whoop.refresh);
  const latest = days?.[days.length - 1];

  const changeKeys = () => {
    whoop.clearError();
    whoop.setSetup("keys");
  };

  // It stays on top of other windows, so it gets out of the way of the page.
  const openPage = (page: Page) => {
    const opened = isTauri() ? invoke("open_page", { page }) : Promise.resolve();
    opened.then(close, console.error);
  };

  return (
    <main
      className={open ? "stage open" : "stage"}
      inert={!open}
      // The window is bigger than the shapes in it, so its empty parts count as away.
      onPointerDown={({ target }) => {
        if (target instanceof Element && !target.closest(".circle, .card")) {
          closeAll();
        }
      }}
    >
      {setup === "keys" || setup === "login" ? (
        <div className="pop card">
          <div className="body">
            {setup === "keys" ? (
              <KeysForm
                onSave={whoop.saveKeys}
                onOpenDashboard={whoop.openDashboard}
                error={error}
              />
            ) : (
              <Connect
                onConnect={whoop.connect}
                onChangeKeys={changeKeys}
                error={error}
              />
            )}
          </div>
        </div>
      ) : latest ? (
        <Orb
          day={latest}
          before={days?.[days.length - 2]}
          open={open}
          error={error}
          onOpenPage={openPage}
        />
      ) : (
        <div className="pop card">
          <p className="body message">
            {error ?? (days ? "No WHOOP data yet." : "Loading…")}
          </p>
        </div>
      )}
    </main>
  );
}
