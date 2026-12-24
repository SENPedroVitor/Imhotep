import type { HarnessBackend } from "../vendor/open-pencil/harness/backends/types";
import { HarnessSessionService } from "../vendor/open-pencil/harness/service";
import { FileResumeStateStore } from "../vendor/open-pencil/harness/session-store";
import { join } from "node:path";
import { createHash } from "node:crypto";
import { mkdir, rmdir } from "node:fs/promises";

function codexBackend(executable: string): HarnessBackend {
  return {
    id: "codex",
    capabilities: {
      adapter: "codex",
      structuredOutput: false,
      turnContinuation: false,
      sessionResume: "persistent",
      sandboxes: ["read-only"],
    },
    async createSession({ sessionId, resumeState }: any) {
      let thread = resumeState?.data?.thread;
      if (thread && !/^[a-zA-Z0-9_-]{1,128}$/.test(thread))
        throw Error("Sessão Codex inválida");
      return {
        sessionId,
        isResume: !!thread,
        async *runTurn(prompt: string, signal?: AbortSignal) {
          const args = [
            executable,
            "exec",
            "--sandbox",
            "read-only",
            "--skip-git-repo-check",
            "--json",
            ...(thread ? ["resume", thread] : []),
            "-",
          ];
          const proc = Bun.spawn(args, {
            stdin: new Blob([prompt]),
            stdout: "pipe",
            stderr: "inherit",
          });
          const stop = () => proc.kill();
          signal?.addEventListener("abort", stop);
          try {
            const lines = new TextDecoderStream();
            let rest = "";
            for await (const chunk of proc.stdout.pipeThrough(lines)) {
              rest += chunk;
              const parts = rest.split("\n");
              rest = parts.pop()!;
              for (const line of parts) {
                if (!line.trim()) continue;
                const event = JSON.parse(line);
                if (event.type === "thread.started") thread = event.thread_id;
                if (event.type === "turn.failed")
                  throw Error("Falha no turno Codex");
                yield event;
              }
            }
            if ((await proc.exited) !== 0 || !thread)
              throw Error("Codex não concluiu o turno");
          } finally {
            signal?.removeEventListener("abort", stop);
            if (proc.exitCode === null) proc.kill();
          }
        },
        async stop() {
          return {
            type: "resume-session",
            harnessId: "codex",
            specificationVersion: "harness-v1",
            data: { thread },
          };
        },
        async destroy() {
          thread = undefined;
        },
        async compact() {
          throw Error("Compactação não disponível");
        },
      };
    },
  };
}
export async function runHarness(
  { directory, projectId, session, prompt, forget }: any,
  executable = "codex",
  emit = (e: unknown) => console.log(JSON.stringify(e)),
) {
  const id = createHash("sha256")
    .update(JSON.stringify([projectId, session]))
    .digest("hex");
  const root = join(directory, "harness");
  await mkdir(root, { recursive: true, mode: 0o700 });
  const lock = join(root, id + ".lock");
  await mkdir(lock, { mode: 0o700 });
  try {
    const store = new FileResumeStateStore(root);
    if (forget) {
      await store.remove(id);
      return;
    }
    const service = new HarnessSessionService(
      new Map([["codex", codexBackend(executable)]]),
      store,
    );
    const { isResume } = await service.createSession(id, {
      adapter: "codex",
      sandbox: "read-only",
      model: "default",
    });
    emit({ type: "imhotep.session", isResume });
    const cancel = () => service.cancelTurn(id);
    process.once("SIGINT", cancel);
    try {
      for await (const event of service.runTurn(
        id,
        "Projeto Imhotep " +
          projectId +
          ". Use o MCP imhotep neste projeto se disponível.\n" +
          prompt,
      ))
        emit(event);
      await service.stopSession(id);
    } finally {
      process.off("SIGINT", cancel);
    }
  } finally {
    await rmdir(lock);
  }
}
if (import.meta.main) {
  try {
    await runHarness(JSON.parse(await Bun.stdin.text()));
  } catch (e) {
    console.error((e as Error).message);
    process.exitCode = 1;
  }
}
