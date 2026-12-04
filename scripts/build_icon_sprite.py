#!/usr/bin/env python3
"""Muat ikon Tabler outline (kurasi) + bina sprite SVG lokal."""
from __future__ import annotations

import pathlib
import re
import urllib.request

BASE = "https://raw.githubusercontent.com/tabler/tabler-icons/master/icons/outline"
ROOT = pathlib.Path(__file__).resolve().parents[1]
OUT = ROOT / "crates" / "samara_core" / "static" / "icons"
SPRITE = ROOT / "crates" / "samara_core" / "templates" / "partials" / "icon_sprite.svg"

NEED = [
    "speakerphone",
    "tool",
    "tools",
    "cards",
    "layout-cards",
    "stack-2",
    "compass",
    "folders",
    "folder-open",
    "notes",
    "notebook",
    "shield-check",
    "users-group",
    "user-circle",
    "database",
    "key",
    "history",
    "activity",
    "server",
    "code",
    "puzzle",
    "table",
    "map",
    "calendar",
    "printer",
    "photo",
    "api-app",
    "apps",
    "box",
    "package",
    "report-analytics",
    "chart-bar",
    "adjustments",
    "palette",
    "masks-theater",
    "crown",
    "star",
    "refresh",
    "logout",
    "login",
    "device-desktop",
    "mail",
    "mailbox",
    "lock",
    "lock-open",
    "circle-check",
    "alert-triangle",
    "info-circle",
    "help",
    "bookmark",
    "tag",
    "filter",
    "eye",
    "ban",
    "rocket",
    "sparkles",
    "list-details",
    "edit",
    "link",
    "external-link",
    "arrow-left",
    "circle-dot",
    "dots",
    "certificate",
    "id-badge-2",
    "building-community",
    "building-skyscraper",
    "clipboard-data",
    "file-description",
    "settings-2",
    "menu-2",
    "users",
    "layout-dashboard",
    "clipboard-list",
    "file-text",
    "world",
    "settings",
    "folders",
    "folder",
    "category",
]


def fetch_all() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    ok, fail = 0, []
    for name in NEED:
        dest = OUT / f"{name}.svg"
        if dest.exists() and dest.stat().st_size > 40:
            ok += 1
            continue
        try:
            urllib.request.urlretrieve(f"{BASE}/{name}.svg", dest)
            ok += 1
        except Exception as exc:  # noqa: BLE001
            fail.append((name, str(exc)[:100]))
    print(f"fetch ok={ok} fail={len(fail)}")
    for n, e in fail:
        print(f"  FAIL {n}: {e}")


def rebuild_sprite() -> None:
    svgs = sorted(p for p in OUT.glob("*.svg") if p.name != "sprite.svg")
    parts = ['<svg xmlns="http://www.w3.org/2000/svg" style="display:none">']
    for path in svgs:
        raw = path.read_text(encoding="utf-8")
        m = re.search(r"<svg[^>]*>(.*)</svg>", raw, re.S)
        if not m:
            continue
        inner = m.group(1).strip()
        sid = f"ti-{path.stem}"
        parts.append(
            f'  <symbol id="{sid}" viewBox="0 0 24 24" fill="none" '
            f'stroke="currentColor" stroke-width="2" stroke-linecap="round" '
            f'stroke-linejoin="round">'
        )
        parts.append(f"    {inner}")
        parts.append("  </symbol>")
    parts.append("</svg>")
    sprite = "\n".join(parts) + "\n"
    SPRITE.write_text(sprite, encoding="utf-8")
    (OUT / "sprite.svg").write_text(sprite, encoding="utf-8")
    print(f"sprite symbols={len(svgs)} bytes={len(sprite)} -> {SPRITE}")


if __name__ == "__main__":
    fetch_all()
    rebuild_sprite()
