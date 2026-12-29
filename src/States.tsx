import { Recovery } from "./Orb";
import "./App.css";
import "./States.css";

const SCORES = [100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 0];

/** Every look of the recovery at once, at /?states. For development only. */
export default function States() {
  return (
    <main className="states">
      {SCORES.map((score) => (
        <div key={score}>
          <Recovery score={score} label="recovery" moving />
        </div>
      ))}
    </main>
  );
}
