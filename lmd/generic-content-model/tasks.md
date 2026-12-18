# Tareas

## 1. CI on Linux and Windows
- [x] 1.1 verify: portable test exporter and path guard; `cargo test` passes locally
- [ ] 1.2 verify: the CI run on main is green for both systems

## 2. Type metadata in the contract (v1.1, additive)
- [ ] 2.1 verify: schema adds optional `label`, `plural`, `icon`, `idField`, default columns and reference fields to a type; an old export still validates
- [ ] 2.2 verify: the app takes labels, columns and references from the export, not from tables in `core/index.rs`
- [ ] 2.3 verify: the first user's exporter emits the metadata and its export renders as before

## 3. Vocabularies in the export
- [ ] 3.1 verify: `states` (order, label, colour) in the export replace `state_text`
- [ ] 3.2 verify: column names use the export's labels; no column table remains in the code

## 4. Data-driven screens
- [ ] 4.1 verify: pipeline steps on the overview come from entity `status` and `metrics`; no metrics, no section
- [ ] 4.2 verify: Balance and Graph build from the export; a second example shows them with no project-specific assumptions

## 5. Config with a schema
- [ ] 5.1 verify: JSON Schema for `portolan.config.json`; unknown keys are a clear error
- [ ] 5.2 verify: `portolan init` writes a config and a minimal example

## 6. Strings
- [ ] 6.1 verify: English is the source language and Spanish is one more pack
- [ ] 6.2 verify: a project can add `i18n/<lang>.json`; a test fails on a missing key

## 7. Generic examples and captures
- [ ] 7.1 verify: `--shots` picks entities from the export it was given
- [ ] 7.2 verify: a second example (a catalogue or card game) renders every screen without errors

## 8. Exporters
- [ ] 8.1 verify: "write an exporter" guide, and a small helper that computes spans and hashes (Python, notes for C# and Node)

## 9. Distribution
- [ ] 9.1 verify: release binaries for Windows and Linux built in CI
- [ ] 9.2 verify: `CHANGELOG`, contract versioning policy, a CI grep that fails on project-specific words in `src/`
