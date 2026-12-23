const sqlite = process.versions.bun
  ? await import("bun:sqlite")
  : await import("node:sqlite");
export const DatabaseSync = sqlite.DatabaseSync ?? sqlite.Database;
export const backup =
  sqlite.backup ?? ((db, file) => db.prepare("VACUUM INTO ?").run(file));
