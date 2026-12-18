<p align="center"><img src="assets/icon-256.png" width="96" alt="Portolan logo"></p>

<h1 align="center">Portolan</h1>
<p align="center"><em>A content atlas for your project: browse it, check it, edit it safely.</em></p>

<p align="center"><img src="docs/screenshots/home-light.png" width="48%" alt="Overview, light"> <img src="docs/screenshots/home-dark.png" width="48%" alt="Overview, dark"></p>

A native desktop tool (Rust, egui) to browse, check and edit a project's content files: quests, items, monsters, maps, backlog, anything kept as JSON. It also answers questions from the command line, so scripts and coding agents can ask "is the content consistent?" without opening the window.

Portolan knows nothing about your project. Your project provides an **exporter**, any program that writes a JSON file following [`contract/content-export.v1.schema.json`](contract/content-export.v1.schema.json): files with their hashes, typed entities pointing at the bytes they came from, relations, problems and metrics. A `portolan.config.json` at the project root says how to run it.

## Quick start

```
cargo run --release -- --root examples/shop
```

`examples/shop` is a toy project: a Python exporter (`export.py`) over `data/items.json`, with one deliberate dangling reference so you can see a problem.

## Configuration

`portolan.config.json` at the root of the project you open:

| Key | Meaning |
|---|---|
| `exportCommand` | Argument list that writes the export. `{root}` and `{out}` are replaced; `{env:NAME}` takes a value from the environment (for secrets). |
| `copyPaths` | Folders copied to a temp dir to validate an edit before writing it. |
| `watch` | Folders whose changes reload the export. |
| `appendPaths` | Files where the app may append annotation records. |
| `readOnly` | Hides every edit control; `preview`, `save` and `append` fail. |

Editing replaces one record by byte span. It is refused if the file's sha256 changed since the export, if the JSON would stop being valid, or if the edit adds an error. BOM and line endings are kept.

## Command line

Read-only questions with short answers (never the whole export). Each takes `--root <dir>` (runs the exporter) or `--export <file>`.

```
portolan summary
portolan query <type> [--q text] [--where field=value] [--fields a,b] [--limit 20]
portolan show <id>
portolan neighbors <id> [--depth 2]
portolan problems [--entity id] [--severity error|warning]
portolan verify [--strict]        # exit 0 clean, 1 problems, 2 command error
portolan check-export <file>      # validate an export against the contract
portolan bench <file>             # time load, index and search
portolan preview | save           # {path, sha256, start, end, replacement} on stdin
```

## Reading from a running server

An exporter can be a plain HTTP call, so Portolan can read a live server's content without write access:

```json
{ "readOnly": true, "exportCommand": ["curl", "-sf", "-H", "Authorization: Bearer {env:TOKEN}", "-o", "{out}", "http://localhost:8090/export"] }
```

## Interface

English and Spanish (`--lang en|es`). `portolan --shots <folder> [--scale 1.5] [--lang en]` saves every screen in light and dark; F12 saves the current frame. Design rules: [DESIGN.md](DESIGN.md).

## Limits

- `exportCommand` runs as written: open only projects you trust, as with a build script.
- The exporter has no timeout; close the app to stop a hung export.
- A save checks the file hash right before writing but takes no lock: an editor saving in the same few milliseconds can lose its change.
- A file with mixed line endings gets CRLF in the replaced span when it has any CRLF.
- Right-to-left scripts are not shaped (egui has no bidi support).

## Development

```
cargo test
```

A test fails when a text passed to `tr()` has no English version. Licensed under [MIT](LICENSE).
