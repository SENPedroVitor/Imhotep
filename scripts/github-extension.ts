import { send } from "./worker-output";
export function resolveManifest(input: string) {
  const url = new URL(input);
  const [owner, repo, kind, commit, ...parts] = url.pathname
    .slice(1)
    .split("/");
  if (
    url.origin !== "https://github.com" ||
    url.username ||
    url.password ||
    url.search ||
    url.hash ||
    kind !== "blob" ||
    !/^[a-f0-9]{40}$/i.test(commit) ||
    !parts.length ||
    ![owner, repo, ...parts].every((s) => /^[\w.-]+$/.test(s)) ||
    !parts.at(-1)?.endsWith(".json")
  )
    throw Error(
      "Use um link permanente do GitHub para um manifesto JSON. Pressione Y na página do arquivo.",
    );
  return (
    "https://raw.githubusercontent.com/" +
    [owner, repo, commit, ...parts].join("/")
  );
}
if (import.meta.main) {
  try {
    const { url } = await Bun.stdin.json();
    const response = await fetch(resolveManifest(url), {
      redirect: "error",
      signal: AbortSignal.timeout(12000),
    });
    if (!response.ok || !response.body)
      throw Error("GitHub HTTP " + response.status);
    const bytes = [];
    let size = 0;
    for await (const chunk of response.body) {
      size += chunk.length;
      if (size > 1048576) throw Error("Manifesto acima de 1 MiB");
      bytes.push(chunk);
    }
    await send(JSON.parse(Buffer.concat(bytes).toString("utf8")));
  } catch (e) {
    console.error(String(e));
    process.exitCode = 1;
  }
}
