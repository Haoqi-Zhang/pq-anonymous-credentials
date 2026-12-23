#!/usr/bin/env python3
"""Print median and mean of each run in results/ as Markdown tables."""
import csv
import json
from pathlib import Path

RESULTS = Path(__file__).resolve().parent / "results"
RUNS = [
    ("parallel_2p31", "2^31, parallel (default)"),
    ("single_2p31", "2^31, single thread"),
    ("single_2p30", "2^30, single thread"),
]
# Show -> (items, items summed for "ShowCred (full)")
SHOWS = {
    "Empty": (
        ["proving tree", "proving forest", "proving linkage", "verifying linkage",
         "proving monolithic", "verifying monolithic"],
        ["proving tree", "proving forest", "proving linkage"],
    ),
    "Expiry": (
        ["proving tree", "proving forest", "proving expiry", "proving linkage",
         "verifying linkage", "proving monolithic", "verifying monolithic"],
        ["proving tree", "proving forest", "proving expiry", "proving linkage"],
    ),
}


def estimates(run, show, item):
    path = RESULTS / run / "criterion" / f"{show} show_ {item}" / "new" / "estimates.json"
    est = json.loads(path.read_text())
    return {k: est[k] for k in ("median", "mean")}


def ms(e):
    ci = e["confidence_interval"]
    return "{:.2f} [{:.2f}, {:.2f}]".format(
        *(x / 1e6 for x in (e["point_estimate"], ci["lower_bound"], ci["upper_bound"]))
    )


for run, title in RUNS:
    if not (RESULTS / run / "run_info.txt").exists():
        continue
    with open(RESULTS / run / "proof_sizes.csv") as f:
        sizes = {r["description"]: r["proof_size_in_bytes"] for r in csv.DictReader(f)}
    print(f"### {title}\n")
    print("| item | median ms [95% CI] | mean ms [95% CI] | proof size (B) |")
    print("|---|---|---|---|")
    for show, (items, full) in SHOWS.items():
        est = {i: estimates(run, show, i) for i in items}
        for i in items:
            size = sizes[show] if i == "proving linkage" else "-"
            print(f"| {show} show: {i} | {ms(est[i]['median'])} | {ms(est[i]['mean'])} | {size} |")
        total = [sum(est[i][k]["point_estimate"] for i in full) / 1e6 for k in ("median", "mean")]
        parts = " + ".join(i.split()[1] for i in full)
        print(f"| **{show} show: {parts}** | **{total[0]:.2f}** | **{total[1]:.2f}** | {sizes[show]} |")
    print()
