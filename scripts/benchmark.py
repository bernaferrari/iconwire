"""Measure read-only discovery, scanning and migration previews on a local project."""
import argparse
import json
import statistics
import subprocess
import time
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("project", type=Path, nargs="?", default=Path("fixtures/sample-compose-app"))
parser.add_argument("--cli", type=Path, default=Path("cli/target/debug/iconwire"))
parser.add_argument("--iterations", type=int, default=5)
args = parser.parse_args()
if args.iterations < 2:
    parser.error("Use at least two iterations to compare first and repeated calls.")


def measure(*command):
    durations = []
    for _ in range(args.iterations):
        start = time.perf_counter()
        report = json.loads(subprocess.check_output(
            [args.cli.resolve(), *command, "--project", args.project.resolve()]
        ))
        durations.append(round((time.perf_counter() - start) * 1000, 2))
        if report.get("warnings"):
            raise RuntimeError(report["warnings"])
    print(json.dumps(dict(command=command, first_ms=durations[0],
                          median_repeat_ms=round(statistics.median(durations[1:]), 2))))
    return report


manifest = measure("agent")
measure("scan", "--json")
measure("migrate", "--dry-run", "--json")
if manifest["project"].get("kind") != "flutter":
    measure("resolve", "home", "--json")
