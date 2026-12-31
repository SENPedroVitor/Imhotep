import { createRoot } from "react-dom/client";
import { Screen } from "./imhotep-generated/Screen";
type Signal = { job: string; event: string };
const bus = {
  subscribe(fn: (s: Signal) => void) {
    const receive = (e: Event) => fn((e as CustomEvent<Signal>).detail);
    window.addEventListener("imhotep", receive);
    return () => window.removeEventListener("imhotep", receive);
  },
};
let current = 0;
function simulate() {
  const job = String(++current);
  const steps = [
    "task.started",
    "tool.started",
    "approval.required",
    current % 2 ? "task.completed" : "task.failed",
  ];
  steps.forEach((event, i) =>
    setTimeout(
      () =>
        window.dispatchEvent(
          new CustomEvent("imhotep", { detail: { event, job } }),
        ),
      i * 1200,
    ),
  );
}
createRoot(document.getElementById("root")!).render(
  <Screen
    bus={bus}
    handlers={{
      review(e) {
        e.preventDefault();
        simulate();
      },
    }}
  />,
);
