# generic-content-model

## Why

Portolan reads any project through the export contract, but the app still knows one project's model: type names and labels, backlog state words, the pipeline on the overview, sample ids in `--shots`, and Spanish as the source language of its strings. A second project would show wrong labels and empty or misleading screens. Everything project-specific must come from the export or from `portolan.config.json`, so the app names no type and the first user (a game with its own exporter) keeps working unchanged.

## Non-goals

- Dynamic plugins, a schema editor, network collaboration, a web version.
- Editable sources other than JSON (YAML, TOML); revisit after the release phase.
- Breaking the contract: changes are additive (v1.1); an old export stays valid.

## Verify

- `cargo test` green on Windows and Linux in CI.
- No project-specific word in `src/` (a grep in CI).
- The first user's export renders as before (captures before and after each phase) and a second, unrelated example renders correctly.
