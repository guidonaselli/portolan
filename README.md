# Content studio

Native desktop tool to browse, check and edit a game's content files. Nothing in this folder names a game: the game provides an exporter that writes the contract in `contract/content-export.v1.schema.json`, and a `studio.config.json` at the repo root says how to run it.

```
cargo run --release --manifest-path studio/app/Cargo.toml -- --root .
```

- `studio.config.json` (repo root): `exportCommand` (with `{root}` and `{out}`; it runs the built exporter, 0.4 s, so run `dotnet build TWL.Server` after changing the C# side), `copyPaths` (copied to a temp dir to validate an edit before writing), `watch` and `appendPaths`.
- Editing replaces one record by byte span; it is refused if the file's sha256 changed since the export, if the JSON would stop being valid, or if the edit adds an error. BOM and line endings are kept.
- Agents and CI use the same core without a window: `content-studio preview` / `save` read `{path, sha256, start, end, replacement}` (taken from the export) on stdin and print the problem diff; `content-studio check-export <file>` validates an export against the contract; `content-studio bench <file>` times load, index and search.
- Checks: `cargo test --manifest-path studio/app/Cargo.toml`.
- Review captures: `content-studio --shots <folder> [--scale 1.5] [--lang en]` saves every screen in light and dark; F12 saves the current frame next to the executable.
- Interface text is Spanish and English (`app/src/core/strings.rs`); a test fails when a text passed to `tr()` has no English version.
- Design rules: `DESIGN.md`.

## Limits

- Text is laid out left to right: right-to-left scripts (Arabic, Hebrew) show their letters but not in reading order, a limit of the egui text engine. The game content is Spanish and English.
- `exportCommand` runs as written in `studio.config.json`: open only repos you trust, the way you would with a build script.
- The exporter is the built `TWL.Server.dll`; if it is older than the C# source the studio validates with the old rules. Rebuild after changing the C# side.
- A save checks the file hash right before writing, but there is no file lock: an editor that saves in the same few milliseconds can lose its change.
- A file with mixed line endings gets CRLF in the replaced span when it has any CRLF.
- The exporter has no timeout; stop a hung export by closing the app.
