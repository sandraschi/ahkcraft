# Full storytold gate (fmt, clippy, test, assets, layers, wasm, deny).
ci:
    cargo run --manifest-path xtask/Cargo.toml -- ci

# Headless check.
smoke:
    powershell -NoProfile -ExecutionPolicy Bypass -File start.ps1 -Smoke

# Build and stage dist/. Nothing is published.
release-dry:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1

# Same, then tag, push the tag and upload to GitHub (clean, pushed trunk required).
release:
    powershell -NoProfile -ExecutionPolicy Bypass -File scripts/release.ps1 -Publish

# Texts, assets, documents, translations and command list. Needs mcp-central-docs beside this repo.
gates:
    uv run --no-project python ../mcp-central-docs/scripts/craft-gates.py all --app-root .
