"""Help text bridge for ahkcraft ahk_dev_ops(operation=help)."""
from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path


def autohotkey_mcp_src() -> Path:
    override = os.environ.get("AUTOHOTKEY_MCP_ROOT", "").strip()
    if override:
        root = Path(override)
    else:
        here = Path(__file__).resolve().parent.parent
        root = here.parent / "autohotkey-mcp"
    src = root / "src"
    if not (root / "pyproject.toml").is_file():
        raise SystemExit(json.dumps({"success": False, "error": f"autohotkey-mcp not found at {root}"}))
    sys.path.insert(0, str(src))
    return src


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--level", default="quick")
    parser.add_argument("--topic", default=None)
    args = parser.parse_args()
    autohotkey_mcp_src()
    from autohotkey_mcp import help_content

    text = help_content.get_help(level=args.level, topic=args.topic)
    levels = list(help_content.LEVELS.keys())
    print(
        json.dumps(
            {
                "level": args.level,
                "topic": args.topic,
                "content": text,
                "available_levels": levels,
            }
        )
    )


if __name__ == "__main__":
    main()