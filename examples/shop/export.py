"""Toy exporter: reads data/items.json and writes a contract v1 export.

Usage: python export.py --root <dir> --out <file>
"""
import argparse, hashlib, json, pathlib

ap = argparse.ArgumentParser()
ap.add_argument("--root", required=True)
ap.add_argument("--out", required=True)
a = ap.parse_args()

rel = "data/items.json"
raw = (pathlib.Path(a.root) / rel).read_bytes()
text = raw.decode("utf-8")
items = json.loads(text)

# Each item is one line of the form `  {...}`; its span is that object, so Portolan can replace it by bytes.
entities, problems, relations = [], [], []
offset, ids = 0, {i["id"] for i in items}
for line in text.splitlines(keepends=True):
    s = line.strip().rstrip(",")
    if s.startswith("{"):
        item = json.loads(s)
        start = offset + line.index("{")
        entities.append({
            "id": f"item:{item['id']}", "type": "item", "name": item["name"],
            "source": {"path": rel, "pointer": f"/{items.index(item)}", "start": start, "end": start + len(s.encode("utf-8"))},
            "fields": {k: v for k, v in item.items() if k != "id"},
        })
        if item["price"] < 0:
            problems.append({"severity": "error", "message": "negative price", "entity": f"item:{item['id']}", "path": rel})
        if item.get("upgradesTo") is not None:
            if item["upgradesTo"] in ids:
                relations.append({"from": f"item:{item['id']}", "to": f"item:{item['upgradesTo']}", "kind": "upgradesTo"})
            else:
                problems.append({"severity": "error", "message": f"upgradesTo {item['upgradesTo']} does not exist", "entity": f"item:{item['id']}", "path": rel})
    offset += len(line.encode("utf-8"))

export = {
    "contractVersion": 1,
    "sources": [{"path": rel, "sha256": hashlib.sha256(raw).hexdigest(), "eol": "lf", "bom": False, "bytes": len(raw)}],
    "types": [{"id": "item", "label": "Items", "fields": [{"name": "price", "kind": "number"}, {"name": "upgradesTo", "kind": "reference"}]}],
    "entities": entities,
    "relations": relations,
    "problems": problems,
    "metrics": [],
}
pathlib.Path(a.out).write_text(json.dumps(export, indent=1), encoding="utf-8")
