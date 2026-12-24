import * as React from "react";
import { avatars, events, tracks } from "./motion";

type Signal = { event: string; job: string };
type Bus = { subscribe: (listener: (signal: Signal) => void) => () => void };
type Track = {
  id: string;
  trigger: string;
  delay: number;
  repeat: number;
  frames: Keyframe[];
  ms: number;
};

export function useSession(bus?: Bus) {
  const root = React.useRef<HTMLDivElement>(null);
  const [state, set] = React.useState("idle");
  React.useEffect(() => {
    const rules = new Map<string, string>(events);
    const jobs = new Map<string, string>();
    const playing = new Map<string, Animation>();
    const cleanup: Array<() => void> = [];
    const reduced = matchMedia("(prefers-reduced-motion: reduce)");
    const cancel = () => {
      playing.forEach((a) => a.cancel());
      playing.clear();
    };
    reduced.addEventListener("change", cancel);
    const triggers = new Map<string, Array<() => void>>();
    for (const t of tracks as Track[]) {
      const node = Array.from(
        root.current!.querySelectorAll<HTMLElement>("[data-layer]"),
      ).find((n) => n.dataset.layer === t.id);
      if (!node) continue;
      function run() {
        playing.get(t.id)?.cancel();
        if (!reduced.matches)
          playing.set(
            t.id,
            node!.animate(t.frames, {
              duration: t.ms,
              delay: t.delay,
              iterations: t.repeat || Infinity,
              fill: "both",
            }),
          );
      }
      if (t.trigger === "enter") run();
      else if (
        ["hover", "click", "focus", "pressed", "exit"].includes(t.trigger)
      ) {
        const event =
          (
            {
              hover: "pointerenter",
              focus: "focusin",
              pressed: "pointerdown",
              exit: "pointerleave",
            } as Record<string, string>
          )[t.trigger] ?? "click";
        const stop = () => playing.get(t.id)?.cancel();
        const end =
          event === "focusin"
            ? "focusout"
            : event === "pointerdown"
              ? "pointerup"
              : "pointerleave";
        node.addEventListener(event, run);
        if (["hover", "focus", "pressed"].includes(t.trigger))
          node.addEventListener(end, stop);
        cleanup.push(() => {
          node.removeEventListener(event, run);
          node.removeEventListener(end, stop);
        });
      } else triggers.set(t.trigger, [...(triggers.get(t.trigger) ?? []), run]);
    }
    const unsub = bus?.subscribe(({ event, job }) => {
      if (event === "motion.cancel") {
        cancel();
        return;
      }
      const next = rules.get(event);
      if (next) {
        if (event.startsWith("connection.")) {
          jobs.clear();
          cancel();
        } else if (event === "task.started") jobs.set(job, next);
        else if (jobs.has(job)) {
          const old = jobs.get(job);
          if (
            event === "task.cancelled" ||
            (event === "animation.completed" && old === "done")
          )
            jobs.delete(job);
          else if (
            event !== "animation.completed" &&
            old !== "blocked" &&
            old !== "done"
          )
            jobs.set(job, next);
        }
        const current =
          ["waiting", "working", "thinking", "blocked", "done"].find((v) =>
            Array.from(jobs.values()).includes(v),
          ) ?? "idle";
        set(current);
      }
      triggers.get(event)?.forEach((run) => run());
    });
    return () => {
      unsub?.();
      cancel();
      cleanup.forEach((fn) => fn());
      reduced.removeEventListener("change", cancel);
    };
  }, [bus]);
  return { state, root };
}
export function Mascot({
  layer,
  state,
  ...props
}: React.ComponentProps<"img"> & { layer: string; state: string }) {
  const source = (avatars as Record<string, Record<string, string>>)[layer][
    state
  ];
  return (
    <img
      {...props}
      data-state={state}
      src={"data:image/svg+xml;charset=utf-8," + encodeURIComponent(source)}
    />
  );
}
