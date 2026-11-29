#!/usr/bin/env python3
"""Check that the GDD skills keep to their contract and to their design.

Usage:
  python3 scripts/check_skills.py           check, and exit 1 if anything is off
  python3 scripts/check_skills.py --write   first copy every template of
                                            skills/CONTRACT.md into the assets
                                            of the skills that use it
  uv run --with pyyaml python3 scripts/check_skills.py
                                            the same check, where PyYAML isn't
                                            installed

What it checks:
  - every asset is identical to its template in skills/CONTRACT.md, the three
    roles that run as their own agent end with the report block of the
    contract, and the skills the orchestrator runs itself carry none;
  - the command of the seal check is the same in the contract, in the
    blueprint's template and in gdd-review;
  - the brief's approval message and the layer use the same word limit;
  - each SKILL.md has front matter that parses as YAML (this needs PyYAML, and
    without it the check fails instead of passing unchecked), a name equal to
    its folder, a description in the third person, the MIT license, a version
    and the contract gdd/1;
  - the sizes of decision 19 of skills/DESIGN.md: gdd-build about 200 words,
    the GDD block of AGENTS.md under 100, every SKILL.md under 500 lines and
    14,500 bytes, and under 400 characters of description for every skill
    but gdd, the only one that is found by its description;
  - no skill ships scripts, but the templates of the project's runner and
    counter in the assets of gdd-prepare, and only gdd can be invoked
    implicitly in Codex;
  - the Claude Code adapters: the plugin names every one and each one exists,
    is named as its file, inherits its model, has the tools of its work and
    no more, and, when it plays a role, preloads its skill, which exists. The two that only read can't
    write or run, and only who judges starts without the project's
    instruction files;
  - eval cases use the contract's GDD block and give no target to an LLM grader;
  - what the contract names reaches the skills, and the other way round: every
    file of the contract, every check of the blueprint and every event and
    step of the log is named in some SKILL.md, the orchestrator knows the
    markers the roles answer with, and no skill names a gdd/ path the
    contract doesn't have;
  - every file a SKILL.md points to exists, in its own folder or in another
    skill's, shared references are identical, the reviewer asks a brief the
    same seven questions gdd-brief answers, and no file has a long or medium
    dash;
  - no skill tells an agent to append to gdd/log/ by hand, because only the
    layer writes it;
  - skill bodies, references and assets avoid run anecdotes and shop examples
    (decision 83);
  - every `gdd <command>` a skill or a reference names in backticks is a
    command the layer has, with flags its help lists. This builds the layer
    from engine/ with engine/build.sh, and is skipped, saying so, where there
    is no Rust toolchain.

Exit codes: 0 when everything passes, 1 when a check fails, 2 when the
repository can't be read. Each failure names the file and, when it can, the
line. It reads skills/ and evals/, builds the layer outside the repository,
and writes only with --write, into skills/*/assets.
"""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

try:
    import yaml
except ImportError:
    yaml = None

ROOT = Path(__file__).resolve().parent.parent
SKILLS = ROOT / "skills"
EVALS = ROOT / "evals"
CONTRACT = SKILLS / "CONTRACT.md"
ENGINE = ROOT / "engine"
ROLES = ["gdd-prepare", "gdd-brief", "gdd-checks", "gdd-build", "gdd-review", "gdd-close", "gdd-adjust"]
ALL = ["gdd"] + ROLES
LAUNCHED = ["gdd-checks", "gdd-build", "gdd-review"]
ADAPTERS = SKILLS / "adapters" / "claude-code" / "agents"
READS = {"Read", "Grep", "Glob"}
WORKS = READS | {"Edit", "Write", "Bash"}
ONLY_READ = {"gdd-read", "gdd-scout"}  # the reading of a brief and the orchestrator's search write nothing and run nothing
JUDGES = {"gdd-review", "gdd-read"}  # they start without the project's instruction files: the layer's prompt carries the constitution
NO_SKILL = {"gdd-scout"}  # the orchestrator's search is no role: its file says all it does
SHARED = [
    ("gdd-checks/references/scripts.md", "gdd-review/references/scripts.md"),
]
PROJECT_SCRIPTS = {"gdd-prepare/assets/check.sh", "gdd-prepare/assets/limits.sh"}  # templates the project copies and owns: the skills never run them
SCRIPTS = {".sh", ".bash", ".zsh", ".py", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl", ".ps1"}
BUILD_WORDS = 230
BLOCK_WORDS = 100
MAX_LINES = 500
MAX_BYTES = 14_500  # an agent keeps the first 20,000 characters of a skill after a compaction: this leaves room
DESCRIPTION_CHARS = 400
SEAL = re.compile(r"git diff --exit-code <start> HEAD -- [^`\n\"]+")
# Look for reports about past runs. A run count alone can be a limit or part of a filled-in proof.
RUN_COUNT = r"(?:\d+|one|two|three|four|five|six|seven|eight|nine|ten|several)"
DOMAIN_EXAMPLE = re.compile(
    rf"""\b(?:
        (?:T-minus\s+pilot|Orbit\s+run|method\s+benchmark)
        | (?:in|during|across|from|on)\s+(?:the|our|a)\s+(?:pilot|benchmark)
        | (?:pilot|benchmark)(?:['’]s|\s+(?:showed|found|revealed)|\s+\d+\.\d+)
        | (?:in|during|across|on)\s+(?:
              (?:an?\s+|the\s+)?(?:real|previous|earlier|prior|separate|first|second|last)
              | another | {RUN_COUNT}(?:\s+of\s+{RUN_COUNT})?
          )\s+(?:benchmark\s+)?runs?
          (?=,(?!\s*(?:then|and|or)\b)|:|\s+(?:a|an|the|these|those|it|we|that|out\s+of|[a-z]+\s+(?:had|was|were|got|took|added|needed))\b)
        | (?:stopped|blocked)\s+{RUN_COUNT}\s+changes\s+in\s+{RUN_COUNT}\s+runs?
        | (?:a|one)\s+(?:agent|reviewer|builder|orchestrator)\s+once
        # Shop vocabulary. actions/checkout is the GitHub action that fetches the repository.
        | (?:cart|shop|(?<!actions/)checkout|refund|coupon|discount)s? | out[-\s]of[-\s]stock\s+(?:goods|items|products)
        | carritos?\s+de\s+(?:la\s+)?compra | códigos?\s+de\s+descuento
    )\b""",
    re.I | re.X,
)
NO_YAML = (
    "scripts/check_skills.py: PyYAML is missing, so no front matter was checked as YAML. "
    "Run it as: uv run --with pyyaml python3 scripts/check_skills.py"
)

problems = []


def problem(path, message, line=None):
    where = str(path.relative_to(ROOT)) if isinstance(path, Path) else path
    if line:
        where += f":{line}"
    problems.append(f"{where}: {message}")


def templates():
    """Return {destination: text} from the template markers in CONTRACT.md."""
    text = CONTRACT.read_text(encoding="utf-8")
    found = {}
    pattern = re.compile(r"<!-- template: ([^>]+?) -->\n(`{3,})[^\n]*\n(.*?)\n\2\n", re.S)
    for match in pattern.finditer(text):
        for destination in match.group(1).split():
            found[destination] = match.group(3) + "\n"
    if not found:
        problem(CONTRACT, "no templates found")
    return found


def front_matter(path):
    text = path.read_text(encoding="utf-8")
    match = re.match(r"---\n(.*?)\n---\n(.*)", text, re.S)
    if not match:
        problem(path, "no YAML front matter", 1)
        return {}, text
    if yaml is None:  # a check that can't run must fail, so this one isn't skipped
        if NO_YAML not in problems:
            problems.append(NO_YAML)
    else:
        try:
            yaml.safe_load(match.group(1))
        except Exception as error:  # a YAML error, which agents would hit too
            problem(path, f"the front matter isn't valid YAML: {str(error).splitlines()[0]}", 1)
    fields = {}
    for line in match.group(1).splitlines():
        item = re.match(r"\s*([a-z_-]+):\s*(.*)", line)
        if item:
            fields[item.group(1)] = item.group(2).strip().strip('"')
    return fields, match.group(2)


def listed(head, key):
    """The items of a front matter key, written on its line or as a list beneath it."""
    inline = re.search(rf"^{key}:[ \t]*(\S[^\n]*)$", head, re.M)
    if inline:
        return [item.strip() for item in inline.group(1).strip("[]").split(",") if item.strip()]
    block = re.search(rf"^{key}:[ \t]*\n((?:[ \t]+-[^\n]*\n?)+)", head, re.M)
    return re.findall(r"-[ \t]*(\S+)", block.group(1)) if block else []


def report_block(body):
    match = re.search(r"```gdd-report\n(.*?)\n```", body, re.S)
    return match.group(1) + "\n" if match else None


def words(text):
    return len(re.findall(r"[\w'`./<>@-]+", text))


def scenario_proof_examples(path):
    """A checks agent can copy either the blank proof or its worked example."""
    body = path.read_text(encoding="utf-8")
    required = {"scenario", "example", "check", "test", "wrong", "case", "command", "exit", "tail"}
    for label in ("Template", "Filled in"):
        match = re.search(rf"{label}: `(\[.*?\])`", body)
        try:
            proofs = json.loads(match[1]) if match else []
        except ValueError:
            proofs = []
        if not proofs or not all(isinstance(p, dict) and required <= p.keys() for p in proofs):
            problem(path, f"{label} needs a complete JSON scenario proof")


def layer():
    """Build the layer and return its path, or None, saying why, when it can't be built here."""
    if binary := os.environ.get("GDD_BIN"):
        return binary
    if shutil.which("cargo") is None or shutil.which("sh") is None:
        print("scripts/check_skills.py: no Rust toolchain here, so the layer's commands the skills name weren't checked")
        return None
    built = subprocess.run(["sh", str(ENGINE / "build.sh")], capture_output=True, text=True)
    lines = built.stdout.strip().splitlines()
    if built.returncode != 0 or not lines or not Path(lines[-1]).is_file():
        problem(ENGINE / "build.sh", f"the layer doesn't build: {(built.stderr.strip().splitlines() or ['no output'])[-1][:200]}")
        return None
    return lines[-1]


def layer_help(binary, *words):
    """The commands and the flags the help of `gdd <words>` lists, or None when it doesn't parse."""
    shown = subprocess.run([binary, *words, "--help"], capture_output=True, text=True)
    if shown.returncode != 0:
        return None
    commands, inside = set(), False
    for line in shown.stdout.splitlines():
        if line.startswith("Commands:"):
            inside = True
            continue
        if inside and not line.startswith("  "):
            inside = False
        if inside and line.strip():
            commands.add(line.split()[0])
    flags = set(re.findall(r"(?<![\w-])--[a-z][a-z-]*", shown.stdout))
    return commands - {"help"}, flags


BY_HAND = [
    re.compile(r"\bappend\w*\b[^.\n]*\b(?:gdd/log|the log|its log)", re.I),
    re.compile(r"\bwrite\w*\b[^.\n]*\bto (?:`gdd/log[^`]*`|the log\b|its log\b)", re.I),
    re.compile(r">>\s*gdd/log"),
    re.compile(r"date -u \+"),
]


def main():
    if "--help" in sys.argv or "-h" in sys.argv:
        print(__doc__.strip())
        return 0
    if not CONTRACT.is_file():
        print(f"cannot read {CONTRACT}", file=sys.stderr)
        return 2

    scenario_proof_examples(SKILLS / "gdd-checks" / "SKILL.md")
    person = SKILLS / "gdd/references/person.md"
    glossary = person.read_text(encoding="utf-8")
    for tag in ("@property", "@preserve"):
        if not re.search(rf"^\| `{tag}` \| [^|@]+ \|$", glossary, re.M):
            problem(person, f"give {tag} its own plain-language explanation in the table")

    found = templates()
    report = found.pop("report", "")
    role_reports = {"gdd-build": found.pop("build-report", ""), "gdd-review": found.pop("review-report", "")}
    if "--write" in sys.argv:
        for destination, text in found.items():
            target = SKILLS / destination
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(text, encoding="utf-8")

    for destination, text in found.items():
        target = SKILLS / destination
        if not target.is_file():
            problem(target, "missing: its template is in skills/CONTRACT.md")
        elif target.read_text(encoding="utf-8") != text:
            problem(target, "differs from its template in skills/CONTRACT.md")

    for name in ALL:
        folder = SKILLS / name
        skill = folder / "SKILL.md"
        if not skill.is_file():
            problem(skill, "missing")
            continue
        fields, body = front_matter(skill)
        if fields.get("name") != name:
            problem(skill, f"name is {fields.get('name')!r}, not {name!r}", 2)
        description = fields.get("description", "")
        if not description or len(description) > 1024:
            problem(skill, "the description is missing or longer than 1024 characters", 3)
        if name != "gdd" and len(description) > DESCRIPTION_CHARS:
            problem(skill, f"a description of {len(description)} characters, the limit is {DESCRIPTION_CHARS}", 3)
        if re.search(r"\b(you|your)\b", description, re.I) or re.match(r"(Use|Load|Run)\b", description):
            problem(skill, "the description isn't in the third person", 3)
        if fields.get("license") != "MIT":
            problem(skill, "the license is missing or isn't MIT", 1)
        version = fields.get("version")
        if not version:
            problem(skill, "metadata has no version")
        if fields.get("contract") != "gdd/1":
            problem(skill, "metadata doesn't say contract: gdd/1")

        block = report_block(body)
        template = role_reports.get(name, report)
        expected = template.replace("<skill> <version>", f"{name} {version}")
        if name in LAUNCHED:
            if block is None:
                problem(skill, "doesn't end with the gdd-report block")
            elif block != expected:
                problem(skill, "its gdd-report block differs from the one in skills/CONTRACT.md")
        elif block is not None:
            problem(skill, "has a gdd-report block, and the orchestrator runs this skill itself")

        lines = skill.read_text(encoding="utf-8").count("\n")
        if lines >= MAX_LINES:
            problem(skill, f"{lines} lines, the limit is {MAX_LINES}")
        size = skill.stat().st_size
        if size > MAX_BYTES:
            problem(skill, f"{size} bytes, the limit is {MAX_BYTES}")
        if name == "gdd-build":
            prose = re.sub(r"```gdd-report\n.*?\n```", "", body, flags=re.S)
            count = words(prose)
            if count > BUILD_WORDS:
                problem(skill, f"{count} words, about 200 is the target and {BUILD_WORDS} the limit")

        for referenced in re.findall(r"`((?:references|assets)/[^`\s]+)`", body):
            if not (folder / referenced).exists():
                problem(skill, f"points to {referenced}, which doesn't exist")

        if (folder / "scripts").exists():
            problem(folder / "scripts", "skills ship no scripts")
        for script in sorted(folder.rglob("*")):
            if script.is_file() and script.suffix in SCRIPTS and script.relative_to(SKILLS).as_posix() not in PROJECT_SCRIPTS:
                problem(script, "skills ship no scripts: the only ones are the templates of the project's runner and counter")
        policy = folder / "agents" / "openai.yaml"
        wanted = "true" if name == "gdd" else "false"
        if not policy.is_file():
            problem(policy, "missing")
        elif not re.search(rf"allow_implicit_invocation:\s*{wanted}\b", policy.read_text(encoding="utf-8")):
            problem(policy, f"allow_implicit_invocation must be {wanted}")

    block = found.get("gdd-prepare/assets/agents-block.md", "")
    count = words(re.sub(r"<!--.*?-->", "", block))
    if count >= BLOCK_WORDS:
        problem("skills/gdd-prepare/assets/agents-block.md", f"{count} words, the limit is {BLOCK_WORDS}")

    commands = {}
    for path in (CONTRACT, SKILLS / "gdd-prepare/assets/blueprint.md", SKILLS / "gdd-review/SKILL.md"):
        if path.is_file():
            commands[path] = {match.group(0).strip() for match in SEAL.finditer(path.read_text(encoding="utf-8"))}
    wanted = commands.get(CONTRACT, set())
    if len(wanted) != 1:
        problem(CONTRACT, f"gives {len(wanted)} commands for the seal check, and there must be one")
    for path, got in commands.items():
        if got != wanted:
            problem(path, "its command for the seal check differs from the one in skills/CONTRACT.md")

    block_lines = [line.strip() for line in re.sub(r"<!--.*?-->", "", block).splitlines() if line.strip()]
    carriers = sorted(EVALS.rglob("case.yaml")) + [EVALS / "fixtures" / "shop.sh"] if EVALS.is_dir() else []
    for path in carriers:
        if not path.is_file():
            continue
        source = path.read_text(encoding="utf-8")
        if path.name == "case.yaml" and yaml is not None:
            try:
                case = yaml.safe_load(source)
                for index, grader in enumerate(case.get("graders", [])):
                    if grader.get("type") == "llm" and "target" in grader:
                        problem(path, f"invalid case.yaml:   graders.{index}: Unrecognized key(s) in object: 'target'")
            except (yaml.YAMLError, AttributeError, TypeError) as error:
                problem(path, f"invalid case.yaml: {error}")
        if "## GDD" not in source:
            continue  # a case about a project without GDD carries no block
        text = [line.strip() for line in source.splitlines()]
        missing = [line for line in block_lines if line not in text]
        if missing:
            problem(path, f"its GDD block differs from the one in skills/CONTRACT.md: {missing[0][:60]!r} is missing")

    contract = CONTRACT.read_text(encoding="utf-8")
    installed = {}
    for name in ALL:
        folder = SKILLS / name
        installed[name] = "\n".join(
            path.read_text(encoding="utf-8")
            for path in sorted(folder.rglob("*"))
            if path.is_file() and path.suffix in {".md", ".feature", ".jsonl"}
        )
    everything = "\n".join(installed.values())
    files = sorted(set(re.findall(r"^\| `((?:gdd|features)/[^`<]*)", contract, re.M)))
    blueprint = found.get("gdd-prepare/assets/blueprint.md", "")
    checks = sorted(set(re.findall(r"^  - id: ([a-z-]+)$", blueprint, re.M)))
    log = found.get("gdd/assets/log-events.jsonl", "")
    steps = sorted(set(re.findall(r'"step":"([a-z]+)"', log)))
    events = sorted(set(re.findall(r'"event":"([a-z]+)"', log)) - {"step"})
    prose = "\n".join((SKILLS / name / "SKILL.md").read_text(encoding="utf-8") for name in ALL)
    examples = {"tests", "lint"}  # checks of the template that stand for a project's own, not the method's
    for kind, names in (("file", files), ("check", [c for c in checks if c not in examples])):
        for item in names:
            if f"`{item}" not in prose:
                problem(CONTRACT, f"the {kind} `{item}` of the contract is named in no SKILL.md")
    for kind, names in (("step", steps), ("event", events)):
        for item in names:
            if not re.search(rf"\b{item}\b", prose, re.I):
                problem(CONTRACT, f"the {kind} `{item}` of the log is named in no SKILL.md")
    orchestrator = installed.get("gdd", "")
    for marker in ("CANNOT:", "COLOR:", "MISSING:", "gdd-report", "`pass`", "`fix`", "`stop`"):
        if marker not in orchestrator:
            problem(SKILLS / "gdd" / "SKILL.md", f"doesn't know the marker {marker}, which the roles answer with")
    for name in ALL:
        for path in sorted(set(re.findall(r"`(gdd/[a-z]+(?:\.md)?)[/`]", installed[name]))):
            if path not in contract:
                problem(SKILLS / name / "SKILL.md", f"names `{path}`, which the contract doesn't have")

    for name in ALL:
        for path in sorted((SKILLS / name).rglob("*.md")):
            text = path.read_text(encoding="utf-8")
            for other in re.findall(r"`((?:gdd(?:-[a-z]+)?)/(?:references|assets)/[^`\s]+)`", text):
                if not (SKILLS / other).exists():
                    problem(path, f"points to {other}, which doesn't exist")
            for sentence in re.split(r"(?<=[.:;])\s+|\n", text):
                if re.search(r"\bnever\b|the layer|`(?:\.gdd/)?gdd [a-z]", sentence, re.I):
                    continue
                if any(pattern.search(sentence) for pattern in BY_HAND):
                    problem(path, f"tells an agent to write the log by hand, which only the layer writes: {sentence.strip()[:80]!r}")

    # A path to another folder of the skills, such as a recipe, is read from the folder of the
    # skill or recipe that names it, and must be there.
    for name in ALL + ["gdd-recipes"]:
        for path in sorted((SKILLS / name).rglob("*.md")):
            for other in re.findall(r"`\.\./(gdd(?:-[a-z]+)?/[^`\s]+)`", path.read_text(encoding="utf-8")):
                if not (SKILLS / other).exists():
                    problem(path, f"points to ../{other}, which doesn't exist")
    if (SKILLS / "gdd-recipes" / "SKILL.md").exists():
        problem(SKILLS / "gdd-recipes", "the recipes are no skill: a SKILL.md there would make a ninth")

    binary = layer()
    if binary:
        top = layer_help(binary)
        if top is None:
            problem(ENGINE, "the layer's --help doesn't parse")
        else:
            helps = {(): top}
            for name in ALL:
                for path in sorted((SKILLS / name).rglob("*.md")):
                    for span in re.findall(r"`(?:\.gdd/)?gdd ([^`]+)`", path.read_text(encoding="utf-8")):
                        parts = span.split()
                        if not parts or not re.fullmatch(r"[a-z]+|--[a-z-]+", parts[0]):
                            continue  # `gdd {`, the start of the layer's JSON line, names no command
                        key = ()
                        if not parts[0].startswith("--"):
                            if parts[0] not in top[0]:
                                problem(path, f"names `gdd {parts[0]}`, which the layer doesn't have")
                                continue
                            key = (parts[0],)
                            if key not in helps:
                                helps[key] = layer_help(binary, *key)
                            if len(parts) > 1 and helps[key] and helps[key][0] and re.fullmatch(r"[a-z]+", parts[1]):
                                if parts[1] not in helps[key][0]:
                                    problem(path, f"names `gdd {parts[0]} {parts[1]}`, which the layer doesn't have")
                                    continue
                                key = (parts[0], parts[1])
                                if key not in helps:
                                    helps[key] = layer_help(binary, *key)
                        known = helps.get(key)
                        for flag in re.findall(r"(?<![\w-])--[a-z][a-z-]*", span):
                            if known is None or (flag not in known[1] and flag not in top[1]):
                                problem(path, f"gives `gdd {' '.join(key)}` the flag {flag}, which its help doesn't list")

    # The Claude Code adapters give each role the tools of its work, and a permission the
    # environment enforces holds where a line of a skill only asks.
    manifest = ROOT / ".claude-plugin" / "plugin.json"
    try:
        named = {(ROOT / agent).resolve() for agent in json.loads(manifest.read_text(encoding="utf-8")).get("agents", [])}
    except (OSError, ValueError):
        named = set()
        problem(manifest, "its agents can't be read")
    for path in sorted(named):
        if not path.is_file():
            problem(manifest, f"names the agent {path.name}, which doesn't exist")
    for path in sorted(ADAPTERS.glob("*.md")):
        fields, _ = front_matter(path)
        head = path.read_text(encoding="utf-8").split("\n---\n")[0]
        name = path.stem
        if path.resolve() not in named:
            problem(path, "isn't among the agents of .claude-plugin/plugin.json")
        if fields.get("name") != name:
            problem(path, f"its name is {fields.get('name')}, and its file is {name}")
        if fields.get("model") != "inherit":
            problem(path, "its model must be inherit: the blueprint gives each level its model")
        tools = set(listed(head, "tools"))
        wanted = READS if name in ONLY_READ else WORKS
        if tools != wanted:
            problem(path, f"its tools are {', '.join(sorted(tools))}, and its work takes {', '.join(sorted(wanted))}")
        if bool(re.search(r"^omitClaudeMd:\s*true\s*$", head, re.M)) != (name in JUDGES):
            problem(path, "omitClaudeMd: true is for who judges, and only for them")
        preloaded = listed(head, "skills")
        if bool(preloaded) == (name in NO_SKILL):
            problem(path, "a role's adapter preloads its skill, and the orchestrator's search has none")
        for skill in preloaded:
            if not (SKILLS / skill / "SKILL.md").is_file():
                problem(path, f"preloads the skill {skill}, which doesn't exist")

    # One version for the skills, the plugins that install them and the layer they run with: the
    # layer writes its own version in the log when a role gives none.
    versions = {}
    for name in ALL:
        skill = SKILLS / name / "SKILL.md"
        if skill.is_file():
            versions[skill] = front_matter(skill)[0].get("version")
    for manifest in sorted(ROOT.glob(".*-plugin/plugin.json")):
        try:
            versions[manifest] = json.loads(manifest.read_text(encoding="utf-8")).get("version")
        except ValueError:
            problem(manifest, "isn't JSON")
    cargo = ROOT / "engine" / "Cargo.toml"
    if cargo.is_file():
        found_version = re.search(r'^version\s*=\s*"([^"]+)"', cargo.read_text(encoding="utf-8"), re.M)
        versions[cargo] = found_version.group(1) if found_version else None
    lock = ROOT / "engine" / "Cargo.lock"
    if lock.is_file():
        locked = re.search(r'name = "gdd"\nversion = "([^"]+)"', lock.read_text(encoding="utf-8"))
        versions[lock] = locked.group(1) if locked else None
    if len(set(versions.values())) > 1:
        wanted = versions.get(SKILLS / "gdd" / "SKILL.md")
        for path, version in versions.items():
            if version != wanted:
                problem(path, f"its version is {version}, and the skills are {wanted}")

    # Cargo hard-links what it builds, and a plugin's files can't have two names: a target/ folder
    # in the layer's source makes the eval harness refuse every case.
    if (ROOT / "engine" / "target").exists():
        problem(ROOT / "engine" / "target", "delete it and build the layer with sh engine/build.sh, which builds outside the repository")

    for first, second in SHARED:
        a, b = SKILLS / first, SKILLS / second
        if a.is_file() and b.is_file() and a.read_bytes() != b.read_bytes():
            problem(b, f"differs from skills/{first}")

    questions = re.compile(r"^1\. \*\*The product's rules\.\*\*.*?^7\. [^\n]*$", re.S | re.M)
    asked, reading = SKILLS / "gdd-brief/SKILL.md", SKILLS / "gdd-review/references/brief.md"
    if asked.is_file() and reading.is_file():
        mine = questions.search(asked.read_text(encoding="utf-8"))
        theirs = questions.search(reading.read_text(encoding="utf-8"))
        if not mine or not theirs:
            problem(reading if mine else asked, "has no list of seven questions")
        elif mine.group(0) != theirs.group(0):
            problem(reading, "its seven questions differ from the ones of skills/gdd-brief/SKILL.md")

    for path in sorted(SKILLS.rglob("*")):
        if not path.is_file():
            continue
        parts = path.relative_to(SKILLS).parts
        agent_text = path == SKILLS / "README.md" or path.name == "SKILL.md" or (len(parts) > 2 and parts[1] in {"assets", "references"})
        check_dash = path.suffix in {".md", ".feature", ".yaml", ".jsonl", ".json"}
        if agent_text or check_dash:
            # An asset may be binary. Keep strict decoding for the text formats we validate.
            lines = path.read_text(encoding="utf-8", errors="strict" if check_dash else "replace").splitlines()
            for number, line in enumerate(lines, 1):
                if check_dash and ("—" in line or "–" in line):
                    problem(path, "has a long or medium dash", number)
                if agent_text and (match := DOMAIN_EXAMPLE.search(line)):
                    problem(path, f"{match[0]!r}: keep run evidence and shop examples out of skills", number)

    for line in problems:
        print(line)
    if problems:
        print(f"{len(problems)} problem(s)", file=sys.stderr)
        return 1
    print("skills: everything in line with skills/CONTRACT.md and skills/DESIGN.md")
    return 0


if __name__ == "__main__":
    sys.exit(main())
