import { useEffect, useState } from "react";
import { api, type Routine } from "../lib/bridge";

const DAYS = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

function when(r: Routine) {
  const days = r.days.length === 7 ? "Every day" : r.days.join() === "1,2,3,4,5" ? "Weekdays" : r.days.map((d) => DAYS[d - 1]).join(", ");
  return `${days} at ${String(r.hour).padStart(2, "0")}:${String(r.minute).padStart(2, "0")}`;
}

/** Settings → Routines: jobs Pixie starts by itself. They're made by asking ("every Monday at 9, …"). */
export function RoutinesPanel() {
  const [list, setList] = useState<Routine[] | null>(null);
  const load = () => api.routines().then(setList).catch(console.error);
  useEffect(() => {
    load();
  }, []);
  return (
    <div className="stack-gap">
      <p className="muted small">Ask Pixie to repeat something: “every Monday and Thursday at 9, check my downloads folder.” It starts a job at that time while Pixie is open, and runs one it missed the same day when your computer wakes.</p>
      {list && list.length === 0 && <p className="muted">No routines yet.</p>}
      <ul className="kv">
        {list?.map((r) => (
          <li key={r.id}>
            <span>
              <b>{r.title}</b>
              <br />
              <span className="muted small">{when(r)}{r.enabled ? "" : " · paused"}</span>
            </span>
            <span className="row-actions">
              <button className="btn btn--ghost" onClick={() => api.routineEnable(r.id, !r.enabled).then(load).catch(console.error)}>{r.enabled ? "Pause" : "Resume"}</button>
              <button className="btn btn--ghost" onClick={() => api.routineRemove(r.id).then(load).catch(console.error)}>Remove</button>
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}
