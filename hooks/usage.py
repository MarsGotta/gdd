"""Send the usage counters from a plugin's Stop hook to the project layer."""

from datetime import datetime, timedelta, timezone
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import signal
import stat
import subprocess
import sys
import tempfile
import time


COUNTERS = ("input", "output", "cache-read", "cache-write")


def name(value):
    if isinstance(value, str) and re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,127}", value):
        return value
    return None


def obj(value):
    return value if isinstance(value, dict) else {}


def counts(usage, read="cached_input_tokens", write="cache_write_input_tokens"):
    values = tuple(usage.get(key) for key in ("input_tokens", "output_tokens", read, write))
    return tuple(value if type(value) is int and 0 <= value < 2**63 else None for value in values)


def utc_second(stamp):
    if not isinstance(stamp, str):
        return None
    # The layer takes whole UTC seconds. Some providers write nanoseconds or offsets.
    match = re.fullmatch(r"(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.\d+)?(Z|[+-]\d\d:\d\d)", stamp)
    if match:
        try:
            wall_time, offset = match.groups()
            return datetime.fromisoformat(wall_time + offset.replace("Z", "+00:00")).astimezone(timezone.utc)
        except ValueError:
            pass
    return None


def claude_usage(row, stamp, state):
    if row.get("type") != "assistant" or stamp is None:
        return None
    message = obj(row.get("message"))
    message_id = name(message.get("id"))
    values = counts(obj(message.get("usage")), "cache_read_input_tokens", "cache_creation_input_tokens")
    if not message_id or not any(values):
        return None
    # One API response can produce several transcript rows with identical usage.
    request = name(row.get("requestId")) or ""
    key = hashlib.sha256(f"{message_id}:{request}".encode()).hexdigest()
    if key in state["seen"]:
        return None
    state["seen"].add(key)
    return name(message.get("model")), values


def codex_usage(row, stamp, state):
    kind = row.get("type")
    payload = obj(row.get("payload"))
    if kind == "turn_context":
        state["model"] = name(payload.get("model"))
    if stamp is None:
        return None
    if kind == "token_usage_record":
        totals = obj(payload.get("thread_token_usage"))
    elif kind == "event_msg" and payload.get("type") == "token_count":
        totals = obj(obj(payload.get("info")).get("total_token_usage"))
    else:
        return None
    current = counts(totals)
    if current[0] is None or current[1] is None:
        return None
    # Both rollout formats hold cumulative counts. Repeated snapshots contribute zero.
    previous = state.get("totals", (0,) * len(COUNTERS))
    delta = tuple(None if new is None else new - old for new, old in zip(current, previous))
    if any(value is not None and value < 0 for value in delta):
        return None
    fresh, output, cached, writes = delta
    fresh -= (cached or 0) + (writes or 0)
    if fresh < 0:
        return None
    state["totals"] = [old if new is None else new for new, old in zip(current, previous)]
    model = name(payload.get("model")) or state.get("model")
    return model, (fresh, output, cached, writes)


def antigravity_usage(row, stamp, state):
    # Google documents transcriptPath on Stop. The exported usage rows are described in
    # https://github.com/google-antigravity/antigravity-cli/issues/2052.
    if row.get("type") not in ("PLANNER_RESPONSE", "CHECKPOINT") or stamp is None:
        return None
    index = row.get("step_index")
    values = counts(row, "cache_read_tokens", "cache_write_tokens")
    if type(index) is not int or index in state["seen"] or not any(values):
        return None
    state["seen"].add(index)
    return name(row.get("model")), values


READ_USAGE = {"claude": claude_usage, "codex": codex_usage, "agy": antigravity_usage}


def hook_input(environment):
    payload = obj(json.load(sys.stdin))
    if environment == "agy":
        session, transcript, model = (payload.get(key) for key in ("conversationId", "transcriptPath", "modelName"))
    else:
        session, transcript, model = (payload.get(key) for key in ("session_id", "transcript_path", "model"))
    cwd = payload.get("cwd")
    if name(session) and isinstance(transcript, str) and transcript and isinstance(cwd, str) and cwd:
        return Path(cwd), Path(transcript).expanduser(), session, name(model)
    return None


def project_root(cwd):
    cwd = cwd.resolve()
    for folder in (cwd, *cwd.parents):
        if (folder / ".git").exists():
            return folder if (folder / "gdd").is_dir() else None
    return None


def has_exact_name(directory, expected):
    with os.scandir(directory) as entries:
        return any(entry.name == expected for entry in entries)


def path_layer(root, deadline):
    found = shutil.which("gdd")
    if found is None:
        return None
    entry = Path(found)
    directory = entry.parent.resolve(strict=True)
    layer = entry.resolve(strict=True)
    # Compare directory identities so another spelling of the project cannot pass on a Mac.
    if any(parent.samefile(root) for parent in (directory, *directory.parents, *layer.parents)):
        return None
    remaining = deadline - time.monotonic()
    if remaining <= 0:
        return None
    version = subprocess.run(
        [str(layer), "--version"], cwd=root, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL, timeout=min(remaining, 1), check=True,
    ).stdout
    if re.fullmatch(rb"gdd [0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?\r?\n?", version):
        return layer
    return None


def git_output(root, deadline, *args):
    remaining = deadline - time.monotonic()
    if remaining <= 0:
        raise TimeoutError
    return subprocess.run(
        ["git", "-c", "core.fsmonitor=false", "-c", "safe.bareRepository=explicit", *args],
        cwd=root, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
        env={key: value for key, value in os.environ.items() if not key.startswith("GIT_")},
        timeout=min(remaining, 1), check=True,
    ).stdout


def collect(environment, transcript, state, fallback_model, deadline):
    # A writer can be appending the last line while Stop runs. Leave it for the next call.
    flags = os.O_RDONLY | os.O_NONBLOCK
    with os.fdopen(os.open(transcript, flags), "rb") as stream:
        info = os.fstat(stream.fileno())
        if not stat.S_ISREG(info.st_mode):
            return None
        identity = [info.st_dev, info.st_ino]
        if state.get("file") == identity and 0 <= state.get("offset", 0) <= info.st_size:
            stream.seek(state.get("offset", 0))
        state["file"] = identity
        state["offset"] = stream.tell()
        first = last = None
        totals = {}
        models = set()
        for line in stream:
            if time.monotonic() >= deadline - 0.5 or not line.endswith(b"\n"):
                break
            state["offset"] += len(line)
            try:
                row = obj(json.loads(line))
            except (ValueError, RecursionError):
                continue
            stamp = utc_second(row.get("created_at" if environment == "agy" else "timestamp"))
            usage = READ_USAGE[environment](row, stamp, state)
            if usage is None or not any(usage[1]):
                continue
            model, values = usage
            models.add(model or (fallback_model if environment == "codex" else None))
            first = min(first, stamp) if first is not None else stamp
            last = max(last, stamp) if last is not None else stamp
            for counter, value in zip(COUNTERS, values):
                if value is not None:
                    totals[counter] = totals.get(counter, 0) + value
    if first is not None:
        model = models.pop() if len(models) == 1 else None
        return first, last + timedelta(seconds=1), model, totals
    return None


def save_state(path, state):
    state["seen"] = sorted(state["seen"])
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as stream:
        tmp = Path(stream.name)
        try:
            json.dump(state, stream)
            stream.close()
            tmp.replace(path)
        finally:
            tmp.unlink(missing_ok=True)


def record(environment, event, deadline):
    cwd, transcript, session, model = event
    root = project_root(cwd)
    if root is None:
        return
    storage = root / ".gdd"
    # A submodule's files are absent from the outer index.
    if storage.is_symlink() or (storage / ".git").exists():
        return
    if storage.exists() and (not storage.is_dir() or not has_exact_name(root, ".gdd")):
        return
    if git_output(root, deadline, "rev-parse", "--show-toplevel") != os.fsencode(root) + b"\n":
        return
    if git_output(root, deadline, "ls-files", "-z", "--", ":(icase).gdd"):
        return
    directory = storage / "usage-hooks"
    if directory.is_symlink():
        return
    layer = storage / "gdd"
    if not (layer.is_file() and os.access(layer, os.X_OK) and has_exact_name(storage, "gdd")):
        layer = path_layer(root, deadline)
    if layer is None:
        return
    storage.mkdir(mode=0o700, exist_ok=True)
    directory.mkdir(mode=0o700, exist_ok=True)
    path = directory / f"{environment}-{session}.json"
    flags = os.O_WRONLY | os.O_CREAT | os.O_NOFOLLOW
    with os.fdopen(os.open(path.with_suffix(".lock"), flags, 0o600), "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        state = json.loads(path.read_text()) if path.is_file() and not path.is_symlink() else {}
        state["seen"] = set(state.get("seen", []))
        usage = collect(environment, transcript, state, model, deadline)
        if usage is not None:
            first, last, model, totals = usage
            args = [str(layer), "usage", "--environment", environment, "--session", session,
                    "--from", first.strftime("%Y-%m-%dT%H:%M:%SZ"), "--to", last.strftime("%Y-%m-%dT%H:%M:%SZ")]
            if model:
                args.extend(("--model", model))
            for counter, value in totals.items():
                args.extend((f"--{counter}", str(value)))
            signal.alarm(0)
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return
            subprocess.run(args, cwd=root, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                           stderr=subprocess.DEVNULL, timeout=min(remaining, 1), check=True)
        save_state(path, state)


def expire(_signal, _frame):
    raise TimeoutError


def main(environment):
    deadline = time.monotonic() + 2
    signal.signal(signal.SIGALRM, expire)
    signal.alarm(2)
    try:
        if environment == "agy":
            os.setsid()
        event = hook_input(environment)
        if event is not None:
            record(environment, event, deadline)
    except (OSError, ValueError, TypeError, RecursionError, subprocess.SubprocessError):
        pass
    finally:
        signal.alarm(0)
        if environment == "codex":
            print("{}")


if __name__ == "__main__":
    main(sys.argv[1])
