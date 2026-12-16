#!/usr/bin/env python3
"""Write a deterministic demo progress.json for the README recordings.

Planets 1-3 conquered (every lesson passed), planet 4 is the current one
with a few attempts, so the galaxy map shows every planet state.

Usage: demo/seed-progress.py <output progress.json>
"""
import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
CURRICULUM = (ROOT / "src/core/curriculum.rs").read_text(encoding="utf-8")
LESSON_IDS = re.findall(r'id: "(t\d+-l\d+)"', CURRICULUM)

TIERS = {
    1: "Tier1Foundation",
    2: "Tier2FullAlphabet",
    3: "Tier3SpanishOrthography",
    4: "Tier4NumbersAndSymbols",
}
CPM_BY_TIER = {1: 95.0, 2: 160.0, 3: 230.0, 4: 260.0}
BASE_TIME = 1_765_000_000  # fixed timestamp: the output never changes


def tier_of(lesson_id: str) -> int:
    return int(lesson_id[1 : lesson_id.index("-")])


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit("usage: seed-progress.py <output progress.json>")

    completed, sessions = {}, []
    step = 0
    for lesson_id in LESSON_IDS:
        tier = tier_of(lesson_id)
        if tier > 4:
            continue
        # Planet 4 is in progress: only its first three lessons are done.
        if tier == 4 and int(lesson_id.split("-l")[1]) > 3:
            continue
        step += 1
        cpm = CPM_BY_TIER[tier] + (step % 7) * 3.0
        accuracy = 96.5 + (step % 5) * 0.6
        completed_at = BASE_TIME + step * 900
        completed[lesson_id] = {
            "cpm": cpm,
            "accuracy": accuracy,
            "completed_at": completed_at,
            "passed": True,
        }
        keystrokes = 200
        correct = round(keystrokes * accuracy / 100)
        sessions.append(
            {
                "completed_at": completed_at,
                "duration_secs": 75,
                "summary": {
                    "cpm": cpm,
                    "raw_wpm": cpm / 5,
                    "net_wpm": cpm / 5 - 1,
                    "accuracy": accuracy,
                    "consistency": 78.0 + (step % 9),
                    "total_keystrokes": keystrokes,
                    "correct_keystrokes": correct,
                    "error_count": keystrokes - correct,
                },
                "kind": {
                    "kind": "Lesson",
                    "lesson_id": lesson_id,
                    "tier": TIERS[tier],
                    "passed": True,
                },
            }
        )

    key_stats = {
        ch: {"attempts": 400, "errors": 4 + i % 9, "total_latency_ms": 64_000 + i * 900}
        for i, ch in enumerate("asdfghjklñqwertyuiopzxcvbnmáéíóú")
    }

    progress = {
        "version": 2,
        "unlocked_tier": TIERS[4],
        "total_practice_seconds": len(sessions) * 75,
        "completed_lessons": completed,
        "key_stats": key_stats,
        "sessions": sessions,
    }
    out = Path(sys.argv[1])
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(json.dumps(progress, ensure_ascii=False, indent=1), encoding="utf-8")


if __name__ == "__main__":
    main()
