#!/bin/sh
set -eu
python3 - <<'PY'
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time

plugin = Path.cwd()


def hook_command(environment):
    if environment == "agy":
        config = json.loads((plugin / "hooks.json").read_text())
        return config["gdd-usage"]["Stop"][0]["command"]
    manifest = json.loads((plugin / f".{environment}-plugin/plugin.json").read_text())
    config = json.loads((plugin / manifest["hooks"]).read_text())
    return config["hooks"]["Stop"][0]["hooks"][0]["command"]


def run_hook(environment, project, transcript, log, path=None, **git_settings):
    payload = {"cwd": str(project / "src"), "last_assistant_message": "NEVER SEND THIS"}
    if environment == "agy":
        payload.update(conversationId="fixture-session", transcriptPath=str(transcript),
                       modelName="gemini-test", lastUserInput="NEVER SEND THIS")
    else:
        payload.update(session_id="fixture-session", transcript_path=str(transcript), model="model-test")
    result = subprocess.run(
        ["/bin/sh", "-c", hook_command(environment)], cwd=plugin,
        input=json.dumps(payload), text=True, capture_output=True, timeout=4,
        env=dict(os.environ, CLAUDE_PLUGIN_ROOT=str(plugin), PLUGIN_ROOT=str(plugin),
                 PATH=f"{path or project / '.gdd'}:{os.environ['PATH']}", GDD_TEST_CALLS=str(log),
                 **git_settings),
        check=True,
    )
    assert result.stderr == "", result
    if environment == "agy":
        assert json.loads(result.stdout) == {"decision": "allow"}, result
    else:
        assert result.stdout.strip() == ("" if environment == "claude" else "{}"), result


def read_calls(log, expected_count):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        calls = log.read_text().splitlines() if log.exists() else []
        if len(calls) >= expected_count:
            return [json.loads(line) for line in calls]
        time.sleep(0.01)
    raise AssertionError(f"wanted {expected_count} usage calls, saw {calls!r}")


def wait_for_cursor(path, previous=None):
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
        if path.is_file():
            inode = path.stat().st_ino
            if inode != previous:
                return inode
        time.sleep(0.01)
    raise AssertionError(f"cursor did not advance: {path}")


with tempfile.TemporaryDirectory() as sandbox:
    for environment, provider, model, input_tokens, output, cached, writes in [
        ("claude", "claude", "claude-test", 4, 6, 8, 3),
        ("codex", "codex", "codex-test", 15, 6, 8, 3),
        ("agy", "agy", "gemini-test", 4, 6, 8, None),
    ]:
        project = Path(sandbox) / environment / "project"
        (project / "src").mkdir(parents=True)
        (project / ".gdd").mkdir()
        log = project / ".gdd/calls"
        layer = project / ".gdd/gdd"
        layer.write_text('#!/usr/bin/env python3\nimport json, os, sys\n'
                         'if sys.argv[1:] == ["--version"]:\n'
                         '    print("gdd 0.24.0")\n'
                         '    sys.exit(0)\n'
                         'with open(os.environ["GDD_TEST_CALLS"], "a") as log:\n'
                         '    print(json.dumps(sys.argv[1:]), file=log)\n')
        layer.chmod(0o755)
        transcript = project / ".gdd/session.jsonl"
        fixture = plugin / f"engine/tests/fixtures/usage-{environment}.jsonl"
        first, next_line = fixture.read_bytes().rsplit(b"\n", 2)[:2]
        transcript.write_bytes(first + b"\n" + next_line[:30])

        if environment != "agy":
            run_hook(environment, project, transcript, log)
            assert not log.exists(), "usage outside a GDD project"
        (project / "gdd").mkdir()
        if environment == "codex":
            run_hook(environment, project, transcript, log)
            assert not log.exists(), "usage when Git could not answer"
            subprocess.run(["git", "init", "-q"], cwd=project.parent, check=True)
            run_hook(environment, project, transcript, log)
            assert not log.exists(), "usage when Git answered for the parent repository"

        subprocess.run(["git", "init", "-q"], cwd=project, check=True)
        (project / ".gitignore").write_text(".gdd/\n")
        if environment == "claude":
            subprocess.run(["git", "add", "-f", "--", ".gdd/gdd"], cwd=project, check=True)
            run_hook(environment, project, transcript, log)
            assert not log.exists(), "usage hook executed a tracked .gdd/gdd"
            run_hook(environment, project, transcript, log, GIT_INDEX_FILE=str(project / "empty-index"))
            assert not log.exists(), "usage hook let an alternate index hide a tracked .gdd/gdd"
            run_hook(environment, project, transcript, log, GIT_LITERAL_PATHSPECS="1")
            assert not log.exists(), "usage hook let Git treat the case-insensitive pathspec literally"
            subprocess.run(["git", "rm", "--cached", "-q", "--", ".gdd/gdd"], cwd=project, check=True)

            # Populate the index directly so this also exercises the aliases on case-sensitive disks.
            blob = subprocess.check_output(["git", "hash-object", "-w", ".gdd/gdd"], cwd=project, text=True).strip()
            for alias in (".GDD/gdd", ".gdd/GDD", ".GdD/other"):
                subprocess.run(["git", "update-index", "--add", "--cacheinfo", f"100755,{blob},{alias}"],
                               cwd=project, check=True)
                run_hook(environment, project, transcript, log)
                assert not log.exists(), f"usage when Git tracked {alias}"
                subprocess.run(["git", "update-index", "--force-remove", "--", alias], cwd=project, check=True)

            # The outer index does not list the files inside a nested Git working tree.
            subprocess.run(["git", "init", "-q"], cwd=layer.parent, check=True)
            subprocess.run(["git", "add", "-f", "--", "gdd"], cwd=layer.parent, check=True)
            run_hook(environment, project, transcript, log)
            assert not log.exists(), "usage hook executed a tracked binary in a nested .gdd"
            (layer.parent / ".git").rename(Path(sandbox) / "nested-git")

            for path, alternate in ((layer, "GDD"), (layer.parent, ".GDD")):
                intermediate = path.with_name("case-temp")
                renamed = path.with_name(alternate)
                path.rename(intermediate)
                intermediate.rename(renamed)
                try:
                    run_hook(environment, project, transcript, log)
                    assert not log.exists(), f"usage with the on-disk spelling {alternate}"
                finally:
                    renamed.rename(intermediate)
                    intermediate.rename(path)

        run_hook(environment, project, transcript, log,
                 GIT_DIR=str(project / "missing-repository"), GIT_WORK_TREE=str(project.parent))
        expected = [
            "usage", "--environment", provider, "--session", "fixture-session",
            "--from", "2026-12-06T09:00:00Z", "--to", "2026-12-06T09:00:01Z",
            "--model", model, "--input", str(input_tokens), "--output", str(output),
            "--cache-read", str(cached),
        ] + ([] if writes is None else ["--cache-write", str(writes)])
        calls = read_calls(log, 1)
        assert calls == [expected], (environment, calls)

        # A partial transcript append must be picked up on the next call without recounting old rows.
        with transcript.open("ab") as stream:
            stream.write(next_line[30:] + b"\n")
        # The detached worker can have the session lock until it commits the cursor.
        run_hook(environment, project, transcript, log)
        calls = read_calls(log, 2)
        second = dict(zip(calls[1][1::2], calls[1][2::2]))
        assert second["--from"] == "2026-12-06T09:10:00Z", calls
        assert second["--to"] == "2026-12-06T09:10:01Z", calls
        assert second["--input"] == ("9" if environment == "codex" else "7"), calls
        assert second["--output"] == "2", calls
        assert second.get("--cache-read") == {"agy": "0", "codex": "4"}.get(environment), calls
        assert second.get("--cache-write") == ("0" if environment == "codex" else None), calls
        run_hook(environment, project, transcript, log)
        time.sleep(0.12)
        assert read_calls(log, 2) == calls, "duplicate usage"
        assert "NEVER SEND THIS" not in "".join(
            path.read_text() for path in (project / ".gdd").rglob("*")
            if path.is_file() and path != transcript
        )

        # A fresh PATH-only installation has no .gdd directory for the cursor yet.
        path_project = project.with_name("path-project")
        (path_project / "src/gdd").mkdir(parents=True)
        (path_project / "gdd").mkdir()
        (path_project / ".gitignore").write_text(".gdd/\n")
        subprocess.run(["git", "init", "-q"], cwd=path_project, check=True)
        tools = project.with_name("tools")
        tools.mkdir()
        path_layer = tools / "gdd"
        path_log = tools / "calls"
        transcript.write_bytes(first + b"\n")

        if environment == "codex":
            # An in-project executable must never even get a version probe.
            project_layer = path_project / "src/gdd/gdd"
            project_layer.write_text('#!/bin/sh\nprintf "%s\\n" "$@" >> "$GDD_TEST_CALLS"\n')
            project_layer.chmod(0o755)
            run_hook(environment, path_project, transcript, path_log, path=project_layer.parent)
            assert not path_log.exists(), "executed a PATH entry from the project"
            path_layer.symlink_to(project_layer)
            run_hook(environment, path_project, transcript, path_log, path=tools)
            assert not path_log.exists(), "followed a PATH symlink into the project"
            path_layer.unlink()

            path_layer.write_text('#!/bin/sh\nif [ "$1" = --version ]; then\n'
                                  '  echo "other-program 0.24.0"\n'
                                  'else\n  printf "%s\\n" "$@" >> "$GDD_TEST_CALLS"\nfi\n')
            path_layer.chmod(0o755)
            run_hook(environment, path_project, transcript, path_log, path=tools)
            assert not path_log.exists(), "used a PATH entry that did not identify itself as gdd"

        path_layer.write_bytes(layer.read_bytes())
        path_layer.chmod(0o755)
        if environment == "codex":
            tracked = path_project / ".gdd/other"
            tracked.parent.mkdir()
            tracked.touch()
            subprocess.run(["git", "add", "-f", "--", ".gdd/other"], cwd=path_project, check=True)
            run_hook(environment, path_project, transcript, path_log, path=tools)
            assert not path_log.exists(), "recorded usage under a tracked .gdd"
            subprocess.run(["git", "rm", "--cached", "-q", "--", ".gdd/other"],
                           cwd=path_project, check=True)
            tracked.unlink()
            # An unusable local file should leave the verified PATH option available.
            (tracked.parent / "gdd").touch()
        run_hook(environment, path_project, transcript, path_log, path=tools)
        assert read_calls(path_log, 1) == [expected]
        cursor = path_project / f".gdd/usage-hooks/{environment}-fixture-session.json"
        previous = wait_for_cursor(cursor)
        run_hook(environment, path_project, transcript, path_log, path=tools)
        wait_for_cursor(cursor, previous)
        assert read_calls(path_log, 1) == [expected], "duplicate PATH usage"
PY
