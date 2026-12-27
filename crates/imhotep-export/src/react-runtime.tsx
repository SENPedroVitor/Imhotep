type Size = {
  width: number;
  boxes: Record<string, (number | null)[]>;
  masks: Record<string, string>;
};
type Scene = {
  events: Record<string, Props["state"]>;
  sizes: Size[];
  avatars: Record<string, Record<string, string>>;
  tracks: Array<{
    id: string;
    ms: number;
    loop: boolean;
    delay: number;
    repeat: number | null;
    trigger: string | null;
    frames: Record<string, number | string | null>[];
  }>;
  links: Array<{
    sourceId: string;
    trigger: string;
    action: string;
    targetId?: string;
    transition?: string;
    condition?: unknown;
  }>;
};
type Props = {
  events?: EventTarget;
  state?: "idle" | "thinking" | "working" | "waiting" | "blocked" | "done";
  play?: boolean;
  onSubmit?: (formId: string, fields: FormData) => void;
  onNavigate?: (target: string, action: string) => void;
};
export default function Design({
  state: controlled,
  events,
  play = true,
  onSubmit,
  onNavigate,
}: Props = {}) {
  const [agent, setAgent] = React.useState<Props["state"]>();
  const state = controlled ?? agent;
  React.useEffect(() => {
    if (!events) return;
    const controller = new AbortController();
    for (const [event, next] of Object.entries(scene.events))
      events.addEventListener(
        event,
        () =>
          setAgent((prev) =>
            event === "animation.completed" && prev !== "done" ? prev : next,
          ),
        { signal: controller.signal },
      );
    return () => controller.abort();
  }, [events]);
  const host = React.useRef<HTMLDivElement>(null);
  React.useLayoutEffect(() => {
    const root = host.current!;
    if (!scene.sizes.length) return;
    const resize = () => {
      const w = root.getBoundingClientRect().width;
      const sizes = scene.sizes;
      const i = sizes.findIndex((s) => s.width >= w);
      const b = sizes[i < 0 ? sizes.length - 1 : i],
        a = i > 0 ? sizes[i - 1] : b;
      const t =
        a === b
          ? 0
          : b.width - a.width <= 1
            ? 1
            : (w - a.width) / (b.width - a.width);
      for (const el of root.querySelectorAll<HTMLElement>("[data-node-id]")) {
        const id = el.dataset.nodeId!,
          lo = a.boxes[id],
          hi = b.boxes[id];
        if (!Array.isArray(lo) || !Array.isArray(hi)) continue;
        const [x, y, width, height, fs] = lo.map(
          (n, k) => (n ?? 0) + ((hi[k] ?? 0) - (n ?? 0)) * t,
        );
        Object.assign(el.style, {
          left: x + "px",
          top: y + "px",
          width: width + "px",
          height: height + "px",
        });
        if (fs > 0)
          Object.assign(el.style, {
            fontSize: fs + "px",
            lineHeight: Math.max(12, fs * 1.35) + "px",
          });
      }
      for (const el of root.querySelectorAll<HTMLElement>("[data-mask]")) {
        const d = (t < 0.5 ? a : b).masks[el.dataset.mask!];
        if (d) el.style.clipPath = "path('" + d + "')";
      }
    };
    resize();
    const observer = new ResizeObserver(resize);
    observer.observe(root);
    return () => observer.disconnect();
  }, []);
  React.useLayoutEffect(() => {
    const undo: Array<() => void> = [];
    for (const img of host.current!.querySelectorAll<HTMLImageElement>(
      "img[data-node-id]",
    )) {
      const svg = state && scene.avatars[img.dataset.nodeId!]?.[state];
      if (!svg) continue;
      const src = img.src;
      img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
      undo.push(() => {
        img.src = src;
      });
    }
    return () => undo.forEach((f) => f());
  }, [state]);
  React.useEffect(() => {
    const root = host.current!,
      controller = new AbortController(),
      signal = controller.signal;
    const elements = new Map(
      Array.from(
        root.querySelectorAll<HTMLElement>("[data-node-id]"),
        (el) => [el.dataset.nodeId!, el] as const,
      ),
    );
    const reduced = matchMedia("(prefers-reduced-motion: reduce)").matches;
    const running = new Set<Animation>();
    if (play && !reduced)
      for (const track of scene.tracks) {
        const el = elements.get(track.id);
        if (!el) continue;
        let current: Animation | undefined;
        const run = () => {
          if (current) {
            current.cancel();
            running.delete(current);
          }
          current = el.animate(
            track.frames.map((f) => {
              const frame: Keyframe = {};
              for (const k of ["width", "height"])
                if (f[k] != null) frame[k] = f[k] + "px";
              if (f.x != null || f.y != null)
                frame.translate = (f.x ?? 0) + "px " + (f.y ?? 0) + "px";
              if (f.rotation != null) frame.rotate = f.rotation + "deg";
              if (f.scale != null) frame.scale = String(f.scale);
              if (f.opacity != null) frame.opacity = f.opacity;
              if (f.fill != null)
                frame[el.tagName === "P" ? "color" : "backgroundColor"] =
                  f.fill;
              return frame;
            }),
            {
              duration: track.ms,
              delay: track.delay,
              iterations: track.repeat ?? (track.loop ? Infinity : 1),
              fill: "both",
            },
          );
          running.add(current);
        };
        if (track.trigger === "click" || track.trigger === "hover")
          el.addEventListener(
            track.trigger === "hover" ? "mouseenter" : "click",
            run,
            { signal },
          );
        else if (track.trigger && track.trigger.includes("."))
          events?.addEventListener(track.trigger, run, { signal });
        else run();
      }
    events?.addEventListener(
      "motion.cancel",
      () => {
        running.forEach((a) => a.cancel());
        running.clear();
      },
      { signal },
    );
    if (onNavigate)
      for (const link of scene.links) {
        const el = elements.get(link.sourceId);
        if (!el || link.condition || !["click", "hover"].includes(link.trigger))
          continue;
        el.addEventListener(
          link.trigger === "hover" ? "mouseenter" : "click",
          async () => {
            const transition = link.transition;
            if (play && !reduced && transition && transition !== "instant") {
              const to: Record<string, string> = {
                slideLeft: "-100% 0",
                slideRight: "100% 0",
                slideUp: "0 -100%",
                slideDown: "0 100%",
              };
              const anim = root.animate(
                [
                  { opacity: 1, translate: "0 0" },
                  { opacity: 0, translate: to[transition] ?? "0 0" },
                ],
                { duration: 240, easing: "ease-out" },
              );
              running.add(anim);
              try {
                await anim.finished;
              } catch {
                return;
              } finally {
                running.delete(anim);
              }
            }
            if (!signal.aborted) onNavigate(link.targetId ?? "", link.action);
          },
          { signal },
        );
      }
    return () => {
      controller.abort();
      running.forEach((a) => a.cancel());
    };
  }, [play, onNavigate, events]);

  return (
    <div
      ref={host}
      onSubmit={(event) => {
        event.preventDefault();
        const form = event.target;
        if (form instanceof HTMLFormElement)
          onSubmit?.(form.dataset.nodeId ?? "", new FormData(form));
      }}
      style={{ width: "100%", position: "relative" }}
    >
      {/* layers */}
    </div>
  );
}
