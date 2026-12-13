#!/usr/bin/env python3
"""PostToolUse hook: checks edited Rust and Lua files and reminds about docs.

Rust files get a rustfmt check, Lua files a stylua check and a selene lint. The
tools come from mise, so the hook runs them through ``mise exec``.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

# Force UTF-8 output so non-ASCII text does not crash on a cp1251 console.
sys.stdout.reconfigure(encoding="utf-8")
sys.stderr.reconfigure(encoding="utf-8")

CHECKS: dict[str, list[list[str]]] = {
    ".rs": [["rustfmt", "--edition", "2024", "--check"]],
    ".lua": [["stylua", "--check"], ["selene"]],
}


def project_root(file_path: Path) -> Path:
    """Finds the project root, where mise.toml and selene.toml live.

    Args:
        file_path: The edited file.

    Returns:
        CLAUDE_PROJECT_DIR when set, otherwise the nearest parent holding mise.toml.
    """
    env_root = os.environ.get("CLAUDE_PROJECT_DIR")
    if env_root:
        return Path(env_root)
    for parent in file_path.parents:
        if (parent / "mise.toml").exists():
            return parent
    return file_path.parent


def run_check(command: list[str], file_path: Path) -> str:
    """Runs one check through mise and returns a one-block report.

    Args:
        command: The tool and its arguments, without the file.
        file_path: The edited file.

    Returns:
        A short report line, with the tool output when the check failed.
    """
    tool = command[0]
    try:
        result = subprocess.run(
            ["mise", "exec", "--", *command, str(file_path)],
            capture_output=True,
            text=True,
            encoding="utf-8",
            timeout=30,
            stdin=subprocess.DEVNULL,
            cwd=project_root(file_path),
        )
    except FileNotFoundError:
        return "[hook] mise not found on PATH — see .claude/CLAUDE.md"
    except subprocess.TimeoutExpired:
        return f"[{tool}] timed out"
    if result.returncode == 0:
        return f"[{tool}] {file_path.name} OK"
    output = (result.stdout + result.stderr).strip()
    return f"[{tool}] issues in {file_path.name}:\n{output}"


def main() -> None:
    """Reads the hook input from stdin and prints the reports."""
    hook_input = json.loads(sys.stdin.read())
    if hook_input.get("tool_name") not in ("Edit", "Write", "MultiEdit"):
        return
    file_value = hook_input.get("tool_input", {}).get("file_path", "")
    if not file_value:
        return
    file_path = Path(file_value).resolve()
    commands = CHECKS.get(file_path.suffix)
    if commands is None:
        return

    messages = [run_check(command, file_path) for command in commands]
    folder = file_path.parent
    if not (folder / "README.md").exists():
        messages.append(f"[hook] No README.md in {folder.name}/ — create one for this folder")
    else:
        messages.append(f"[hook] Update {folder.name}/README.md if its public parts changed")
    messages.append(f"[hook] Add a CHANGELOG.md entry for {file_path.name}")
    print("\n".join(messages))


if __name__ == "__main__":
    main()
