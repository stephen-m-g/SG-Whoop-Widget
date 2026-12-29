import { lazy, StrictMode, Suspense } from "react";
import { createRoot } from "react-dom/client";
import App from "./App";

// Left out of the built widget.
const States = import.meta.env.DEV ? lazy(() => import("./States")) : null;
const showStates = new URLSearchParams(location.search).has("states");

createRoot(document.getElementById("root") as HTMLElement).render(
  <StrictMode>
    {States && showStates ? (
      <Suspense>
        <States />
      </Suspense>
    ) : (
      <App />
    )}
  </StrictMode>,
);
