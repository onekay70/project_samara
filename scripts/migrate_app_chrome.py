#!/usr/bin/env python3
"""Seragamkan chrome admin/pegawai/portal app → ADMIN_TOPCHROME + ADMIN_SCRIPTS."""
from __future__ import annotations

import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DIR = ROOT / "apps" / "samara" / "templates"

CHROME_PATTERNS = [
    re.compile(
        r'(?s)\s*<button class="nav-toggle" id="sidebar-toggle".*?</nav>\s*'
        r'(?:<div id="notif-panel"[^>]*>.*?</div>\s*)?</div>\s*</header>',
    ),
    re.compile(
        r'(?s)\s*<button class="nav-toggle" id="sidebar-toggle".*?</nav>\s*</div>\s*'
        r'<div id="notif-panel"[^>]*>.*?</div>\s*</header>',
    ),
]

SCRIPTS_RE = re.compile(
    r'(?s)<script src="/static/js/theme\.js"></script>\s*'
    r'<script src="/static/js/i18n\.js"></script>\s*'
    r'(?:<script src="/static/js/pagination\.js"></script>\s*)?'
    r'<script src="/static/js/notifications\.js"></script>\s*'
    r'<script src="/static/js/roles\.js"></script>\s*'
    r'<script src="/static/js/user-menu\.js"></script>\s*'
    r'<script src="/static/js/sidebar\.js"></script>'
)

TOGGLE_RE = re.compile(
    r"(?s)\s*<script>\s*document\.getElementById\(['\"]sidebar-toggle['\"]\)"
    r"\?\.addEventListener\(['\"]click['\"].*?</script>"
)


def migrate(path: Path) -> str:
    text = path.read_text(encoding="utf-8")
    orig = text
    if "{{ADMIN_TOPCHROME}}" not in text:
        for pat in CHROME_PATTERNS:
            text2, n = pat.subn("\n    {{ADMIN_TOPCHROME}}\n  </div>\n</header>", text, count=1)
            if n:
                text = text2
                break
    if "{{ADMIN_SCRIPTS}}" not in text:
        text2, n = SCRIPTS_RE.subn("{{ADMIN_SCRIPTS}}", text, count=1)
        if n:
            text = text2
        elif 'sidebar.js' in text and 'icons.js' not in text:
            text = text.replace(
                '<script src="/static/js/theme.js"></script>',
                '<script src="/static/js/theme.js"></script>\n'
                '<script src="/static/js/icons.js"></script>',
                1,
            )
    text = TOGGLE_RE.sub("", text)
    if text != orig:
        path.write_text(text, encoding="utf-8", newline="\n")
        return "updated"
    return "skip"


def main() -> None:
    for path in sorted(DIR.glob("*.html")):
        print(f"{path.name}: {migrate(path)}")


if __name__ == "__main__":
    main()
