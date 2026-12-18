# Content studio

Native desktop tool to browse, check and edit a game's content files. Nothing in this folder names a game: the game provides an exporter that writes the contract in `contract/content-export.v1.schema.json`, and a `studio.config.json` at the repo root says how to run it.

```
cargo run --release --manifest-path studio/app/Cargo.toml -- --root .
```

- `studio.config.json` (repo root): `exportCommand` (with `{root}` and `{out}`; it runs the built exporter, 0.4 s, so run `dotnet build TWL.Server` after changing the C# side), `copyPaths` (copied to a temp dir to validate an edit before writing), `watch` and `appendPaths`.
- Editing replaces one record by byte span; it is refused if the file's sha256 changed since the export, if the JSON would stop being valid, or if the edit adds an error. BOM and line endings are kept.
- Agents and CI use the same core without a window: `content-studio preview` / `save` read `{path, sha256, start, end, replacement}` (taken from the export) on stdin and print the problem diff; `content-studio check-export <file>` validates an export against the contract; `content-studio bench <file>` times load, index and search.
- Questions for agents (read-only, short answers, never the whole export): `summary`, `query <type> [--q text] [--where field=value] [--fields a,b] [--limit 20]`, `show <id>`, `neighbors <id> [--depth 2]`, `problems [--entity id] [--severity error|warning]` and `verify [--strict]`. Each takes `--root <dir>` (runs the exporter from `studio.config.json`, the default) or `--export <file>`. `verify` answers "is it well made and connected?": it exits 1 on a contract violation (checked on `--export` files; the exporter output is already parsed against the contract), a duplicate id, a relation to an entity that does not exist or a loader error, and lists cut steps and records linked to nothing; `--strict` also fails on those (not a CI gate yet: most records are still cut or unlinked). Exit 2 means the command itself failed (bad arguments, no export).
- Checks: `cargo test --manifest-path studio/app/Cargo.toml`.
- Review captures: `content-studio --shots <folder> [--scale 1.5] [--lang en]` saves every screen in light and dark; F12 saves the current frame next to the executable.
- Interface text is Spanish and English (`app/src/core/strings.rs`); a test fails when a text passed to `tr()` has no English version.
- Design rules: `DESIGN.md`.

## Reading from a running server

The server serves its own export at `GET /admin/content-export` (same bearer token as the admin panel; `Admin:ContentRoot` picks the content folder, the repo checkout by default). A studio folder with only this `studio.config.json` reads it and cannot write:

```json
{ "readOnly": true, "exportCommand": ["curl", "-sf", "-H", "Authorization: Bearer {env:STUDIO_TOKEN}", "-o", "{out}", "http://localhost:8090/admin/content-export"] }
```

`{env:NAME}` takes a secret from the environment so it never sits in the file. `readOnly` hides every edit control and makes `preview`, `save` and `append` fail with `read-only`. The Reload button asks the server again.

## Limits

- `exportCommand` runs as written in `studio.config.json`: open only repos you trust, the way you would with a build script.
- The exporter is the built `TWL.Server.dll`; if it is older than the C# source the studio validates with the old rules. Rebuild after changing the C# side.
- A save checks the file hash right before writing, but there is no file lock: an editor that saves in the same few milliseconds can lose its change.
- A file with mixed line endings gets CRLF in the replaced span when it has any CRLF.
- The exporter has no timeout; stop a hung export by closing the app.
