#!/usr/bin/env python3
"""Insert a subtitle entry and shift subsequent indexes."""

import json
import sys
from datetime import datetime, timedelta
from pathlib import Path
from typing import Optional, Sequence


DEFAULT_FILE_TO_EDIT = Path(
    "/Users/willjasen/Application Data/GitHub/wallace-thrasher/"
    "jekyll/assets/json/alive-in-25/notline.json"
)


def parse_time(value: str) -> datetime:
    return datetime.strptime(value, "%H:%M:%S,%f")


def format_time(value: datetime) -> str:
    return value.strftime("%H:%M:%S,%f")[:-3]


def insert_into_subtitles(
    file_to_edit: Path,
    index_to_insert_as: int = 0,
    speaker: str = "LPC",
    time_offset: int = 0,
) -> None:
    path = Path(file_to_edit)
    with path.open("r", encoding="utf-8") as source:
        data = json.load(source)

    if not isinstance(data, list) or any(
        not isinstance(item, dict)
        or not isinstance(item.get("Index"), int)
        or not isinstance(item.get("Start Time"), str)
        or not isinstance(item.get("End Time"), str)
        for item in data
    ):
        raise ValueError("Subtitle data must be a list of entries with Index and time fields")

    previous_index = index_to_insert_as - 1
    insert_at = next(
        (position for position, item in enumerate(data) if item["Index"] == previous_index),
        None,
    )
    if insert_at is None:
        raise ValueError(f"Could not find an object with Index {previous_index}")

    previous = data[insert_at]
    new_time = format_time(
        parse_time(previous["Start Time"]) + timedelta(seconds=time_offset)
    )
    previous_end = previous["End Time"]
    parse_time(previous_end)
    new_object = {
        "Index": index_to_insert_as,
        "Start Time": new_time,
        "End Time": previous_end,
        "Speaker": speaker,
        "Text": "",
    }

    previous["End Time"] = new_time
    data.insert(insert_at + 1, new_object)
    for item in data[insert_at + 2:]:
        item["Index"] += 1

    with path.open("w", encoding="utf-8") as destination:
        json.dump(data, destination, indent=2)

    print("Found object:", previous)
    print("Indexes updated successfully!")


def main(argv: Optional[Sequence[str]] = None) -> int:
    args = list(sys.argv[1:] if argv is None else argv)
    index_to_insert_as = int(args[0]) if len(args) > 0 else 0
    speaker = args[1] if len(args) > 1 else "LPC"
    time_offset = int(args[2]) if len(args) > 2 else 0
    insert_into_subtitles(
        DEFAULT_FILE_TO_EDIT, index_to_insert_as, speaker, time_offset
    )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
