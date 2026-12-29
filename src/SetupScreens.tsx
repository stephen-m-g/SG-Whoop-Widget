import { useState, type FormEvent } from "react";

/** Mirrors `REDIRECT_URI` in src-tauri/src/login.rs. */
const REDIRECT_URI = "http://localhost:3000/api/auth/callback";

type KeysFormProps = {
  onSave: (id: string, secret: string) => Promise<void>;
  onOpenDashboard: () => void;
  error: string | null;
};

export function KeysForm({ onSave, onOpenDashboard, error }: KeysFormProps) {
  const [id, setId] = useState("");
  const [secret, setSecret] = useState("");
  const [checking, setChecking] = useState(false);
  const [copied, setCopied] = useState(false);

  const copy = () =>
    navigator.clipboard
      .writeText(REDIRECT_URI)
      .then(() => setCopied(true))
      .catch(console.error);

  const submit = async (event: FormEvent) => {
    event.preventDefault();
    setChecking(true);
    await onSave(id, secret);
    setChecking(false);
  };

  return (
    <form className="setup" onSubmit={submit}>
      <header>
        <h1>Add your WHOOP keys</h1>
        <button type="button" className="quiet" onClick={onOpenDashboard}>
          Open dashboard
        </button>
      </header>
      <input
        aria-label="Client ID"
        placeholder="Client ID"
        value={id}
        onChange={(event) => setId(event.target.value)}
        spellCheck={false}
        autoComplete="off"
      />
      <input
        aria-label="Client secret"
        placeholder="Client secret"
        type="password"
        value={secret}
        onChange={(event) => setSecret(event.target.value)}
        autoComplete="off"
      />
      <div className="actions">
        <button
          className="primary"
          disabled={checking || !id.trim() || !secret.trim()}
        >
          {checking ? "Checking…" : "Save keys"}
        </button>
        {error ? (
          <p role="alert">{error}</p>
        ) : (
          <button
            type="button"
            className="quiet"
            title={REDIRECT_URI}
            onClick={copy}
          >
            {copied ? "Copied" : "Copy redirect URL"}
          </button>
        )}
      </div>
    </form>
  );
}

type ConnectProps = {
  onConnect: () => Promise<void>;
  onChangeKeys: () => void;
  error: string | null;
};

export function Connect({ onConnect, onChangeKeys, error }: ConnectProps) {
  const [waiting, setWaiting] = useState(false);

  const connect = async () => {
    setWaiting(true);
    await onConnect();
    setWaiting(false);
  };

  return (
    <div className="setup">
      <h1>Connect WHOOP</h1>
      <p role={error ? "alert" : undefined}>
        {waiting
          ? "Finish signing in in your browser."
          : (error ?? "Sign in once and your recovery shows up here.")}
      </p>
      <div className="actions">
        <button className="primary" onClick={connect} disabled={waiting}>
          Connect
        </button>
        <button className="quiet" onClick={onChangeKeys} disabled={waiting}>
          Change keys
        </button>
      </div>
    </div>
  );
}
