#!/usr/bin/env python3
"""Writes every PromQL expression of the generated alert rules into a Prometheus rule file so
`promtool check rules` can parse them with the official Prometheus parser.

    python3 scripts/check-promql.py chart/files/alerting > /tmp/promql-rules.yaml
    promtool check rules /tmp/promql-rules.yaml
"""
import json
import pathlib
import sys


def expressions(directory: pathlib.Path):
    for path in sorted(directory.glob("rules-*.json")):
        for group in json.loads(path.read_text(encoding="utf-8"))["groups"]:
            for rule in group["rules"]:
                for query in rule["data"]:
                    if query["datasourceUid"] != "__expr__":
                        yield rule["uid"], query["model"]["expr"]


def main() -> int:
    if len(sys.argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    found = list(expressions(pathlib.Path(sys.argv[1])))
    if not found:
        print("no expressions found", file=sys.stderr)
        return 1
    # JSON is valid YAML, and json.dumps escapes every expression safely.
    rules = [{"record": "check:" + uid.replace("-", "_"), "expr": expr} for uid, expr in found]
    print(json.dumps({"groups": [{"name": "starter-pack-promql-check", "rules": rules}]}, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
