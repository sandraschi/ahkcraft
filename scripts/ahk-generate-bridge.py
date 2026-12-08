"""One-shot AHK generate for ahkcraft (localhost LLM fallback, no MCP sampling)."""
from __future__ import annotations

import argparse
import asyncio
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


async def _main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--prompt", required=True)
    parser.add_argument("--filename", default=None)
    args = parser.parse_args()
    autohotkey_mcp_src()
    from autohotkey_mcp.depot import resolve_depot_path
    from autohotkey_mcp.scriptlet_generate import generate_ahk_script_to_file

    depot = resolve_depot_path()
    ai_dir = depot / "scriptlets" / "ai_generated"
    result = await generate_ahk_script_to_file(args.prompt, args.filename, ai_dir, None)
    print(json.dumps(result))


if __name__ == "__main__":
    asyncio.run(_main())