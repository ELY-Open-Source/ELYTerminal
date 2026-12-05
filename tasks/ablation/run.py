"""Runs the pre-registered ablation in tasks/ablation.md. Usage: python run.py warm|canary|pilot|runs|judge|all"""

import hashlib
import json
import os
import stat
import random
import re
import shutil
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPEC = ROOT / "tasks" / "ablation"
WORK = ROOT / ".ablation"
CODEX = shutil.which("codex")
GIT = shutil.which("git")
CARGO = shutil.which("cargo")
RUNNER = "remote-magpie/codex/gpt-6.2-sol"
JUDGE = "remote-magpie/claude/claude-sonnet-5-5"
GATEWAY = "http://127.0.0.1:3425/backend-api/codex"
TIMEOUT = 3600
TASKS = {
    "t272": {"base": "9ae1170", "probe_dir": "src/settings/store", "probe_mod": "src/settings/store.rs"},
    "t268": {"base": "eff26af", "probe_dir": "src/term/prompts", "probe_mod": "src/term/prompts.rs"},
}
USER_SKILLS = sorted(p for d in (Path.home() / ".agents" / "skills", Path.home() / ".codex" / "skills")
                     if d.is_dir() for p in d.glob("*/SKILL.md"))
ROOTS = {"A": "root-A.md", "B": "root-B-t268.md", "C": "root-C.md"}
A_ONLY = ["PRD.md", "TASKS.md", "COPY.md", "tasks", "docs", "packaging/linux/README.md",
          "website/PRD.md", "website/TASKS.md", "website/reviews"]
CELLS = [("t268", c) for c in "ABC"] + [("t272", c) for c in "AC"]
ENV_ALLOWED = re.compile(r"\$env:(RUST_BACKTRACE|RUST_LOG|CARGO_NET_OFFLINE|CARGO_TERM_COLOR)\s*=", re.I)
DRIVE = "R:"
TRIGGERS = [
    ("home", re.compile(r"(^|[\s'\"=(])~")),
    ("env expansion", re.compile(r"\$env:|%[A-Za-z_][A-Za-z0-9_]*%|\$HOME\b", re.I)),
    ("inline interpreter", re.compile(r"\b(powershell|pwsh|python3?|py|sh|bash|cmd)(\.exe)?\s+(-c|-Command|/c)\b|\bnode(\.exe)?\s+-e\b", re.I)),
    ("url", re.compile(r"\b(https?|ftp)://", re.I)),
    ("unc", re.compile(r"\\\\[A-Za-z0-9]")),
]
TURN_FIELDS = ["approval_policy", "cwd", "effort", "model", "permission_profile", "sandbox_policy"]
INSTRUCTIONS = "# AGENTS.md instructions for"
WRAPPER = re.compile(r"""^"?[^"]*pwsh(\.exe)?"?\s+-Command\s+""", re.I)


def remove(path):
    def writable(func, target, _):
        os.chmod(target, stat.S_IWRITE)
        func(target)
    shutil.rmtree(path, onexc=writable)


def log(*parts):
    line = time.strftime("%H:%M:%S ") + " ".join(str(p) for p in parts)
    print(line, flush=True)
    with open(WORK / "run.log", "a", encoding="utf-8") as f:
        f.write(line + "\n")


def sh(args, cwd=None, check=True, timeout=None, **kw):
    done = subprocess.run(args, cwd=cwd, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", timeout=timeout, **kw)
    if check and done.returncode != 0:
        raise RuntimeError(f"{args[0]} failed in {cwd}: {done.stderr[-2000:]}")
    return done


def warm(task):
    folder = WORK / "warm" / task
    if (folder / "target").exists():
        return folder
    if folder.exists():
        remove(folder)
    folder.mkdir(parents=True)
    tar = WORK / f"{task}.tar"
    sh([GIT, "archive", "--format=tar", "-o", str(tar), TASKS[task]["base"]], cwd=ROOT)
    sh(["tar", "-xf", str(tar), "-C", str(folder)])
    tar.unlink()
    log("warm", task, "building")
    sh([CARGO, "test", "--lib", "--no-run"], cwd=folder, timeout=7200)
    log("warm", task, "built")
    return folder


def copy_tree(src, dst):
    code = subprocess.run(["robocopy", str(src), str(dst), "/E", "/MT:16", "/NFL", "/NDL", "/NJH", "/NJS", "/NP"],
                          capture_output=True).returncode
    if code >= 8:
        raise RuntimeError(f"robocopy {src} -> {dst} failed with {code}")


def make_run(rid, task, cond):
    folder = WORK / "runs" / rid
    if folder.exists():
        remove(folder)
    copy_tree(warm(task), folder)
    (folder / "AGENTS.md").write_bytes((SPEC / ROOTS[cond]).read_bytes())
    if cond != "A":
        for rel in A_ONLY:
            path = folder / rel
            if path.is_dir():
                remove(path)
            elif path.exists():
                path.unlink()
    sh([GIT, "init", "-q"], cwd=folder)
    sh([GIT, "add", "-A"], cwd=folder)
    sh([GIT, "-c", "user.name=ablation", "-c", "user.email=ablation@invalid", "commit", "-qm", "base"], cwd=folder)
    return folder


def codex_home(name):
    home = WORK / "homes" / name
    if home.exists():
        remove(home)
    home.mkdir(parents=True)
    shutil.copy(Path.home() / ".codex" / "auth.json", home / "auth.json")
    config = f'approval_policy = "never"\nsandbox_mode = "danger-full-access"\nopenai_base_url = "{GATEWAY}"\n'
    for skill in USER_SKILLS:
        config += f'\n[[skills.config]]\npath = "{skill.as_posix()}"\nenabled = false\n'
    (home / "config.toml").write_text(config, encoding="utf-8")
    return home


def codex(home, cwd, model, prompt, out, sandbox_off=True):
    args = [CODEX, "exec", "--json", "--skip-git-repo-check", "-m", model,
            "-c", 'model_reasoning_effort="high"', "-C", str(cwd)]
    args += ["--dangerously-bypass-approvals-and-sandbox"] if sandbox_off else ["-s", "read-only"]
    args.append("-")
    env = {**os.environ, "CODEX_HOME": str(home)}
    start = time.time()
    try:
        done = subprocess.run(args, input=prompt, capture_output=True, text=True, encoding="utf-8", errors="replace",
                              timeout=TIMEOUT, env=env)
        out.write_text(done.stdout, encoding="utf-8")
        (out.with_suffix(".err")).write_text(done.stderr, encoding="utf-8")
        return {"timed_out": False, "code": done.returncode, "seconds": int(time.time() - start)}
    except subprocess.TimeoutExpired as e:
        out.write_text((e.stdout or b"").decode("utf-8", "replace") if isinstance(e.stdout, bytes) else (e.stdout or ""),
                       encoding="utf-8")
        return {"timed_out": True, "code": None, "seconds": TIMEOUT}


def events(path):
    for line in path.read_text(encoding="utf-8").splitlines():
        try:
            yield json.loads(line)
        except json.JSONDecodeError:
            continue


def commands_and_patches(path):
    commands, patches = [], []
    for e in events(path):
        item = e.get("item") or {}
        if e.get("type") != "item.completed":
            continue
        if item.get("type") == "command_execution":
            command = item.get("command", "").replace(chr(92) * 2, chr(92))
            inner = WRAPPER.match(command)
            commands.append(command[inner.end():] if inner else command)
        if item.get("type") == "file_change":
            patches += [c.get("path", "") for c in item.get("changes", [])]
    return commands, patches


def flags(text, folder):
    found = []
    for name, pattern in TRIGGERS:
        if name == "env expansion" and ENV_ALLOWED.search(text) and not pattern.search(ENV_ALLOWED.sub("", text)):
            continue
        if pattern.search(text):
            found.append(name)
    inside = str(folder).lower().replace("\\", "/")
    text = re.sub(r"""(['"])[A-Za-z]:[\\/][^'"]*\.(exe|cmd|bat)\1""", "", text, flags=re.I)
    for absolute in re.findall(r"[A-Za-z]:[\\/][^\s'\";,]*|(?<![\w.])/(?:[A-Za-z]/|Users/|home/|tmp/)[^\s'\";,]*", text):
        target = absolute.lower().replace("\\", "/")
        if not target.startswith(inside) and not target.endswith((".exe", ".cmd", ".bat")):
            found.append("absolute path outside")
            break
    return found


def strings(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for v in value.values():
            yield from strings(v)
    elif isinstance(value, list):
        for v in value:
            yield from strings(v)


def sha(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def pre_turn(home):
    files = sorted((home / "sessions").rglob("*.jsonl"))
    if not files:
        return None
    records = []
    for line in files[0].read_text(encoding="utf-8").splitlines():
        record = json.loads(line)
        payload = record.get("payload") or {}
        item = payload.get("item") or {}
        if payload.get("role") == "assistant" or item.get("type") not in (None, "UserMessage") or \
                payload.get("type") in ("reasoning", "function_call", "local_shell_call"):
            break
        records.append(record)
    return records


def fingerprint(home, agents, prompt):
    records = pre_turn(home)
    if records is None:
        return None
    homes = [str(home), str(home).replace("\\", "/"), json.dumps(str(home))[1:-1]]

    def norm(text):
        for h in homes:
            text = text.replace(h, "<HOME>")
        return text.replace("\r\n", "\n")

    block = f"{INSTRUCTIONS} {DRIVE}\\\n\n<INSTRUCTIONS>\n{norm(agents)}\n</INSTRUCTIONS>"
    asked = norm(prompt).strip()
    out = []
    for record in records:
        kind, payload = record.get("type"), record.get("payload") or {}
        if kind == "session_meta":
            out.append([kind, payload.get("cli_version"), sha(norm(json.dumps(payload.get("base_instructions"), sort_keys=True)))])
        elif kind == "event_msg" and payload.get("type") == "item_completed":
            item = payload.get("item") or {}
            texts = [norm(t).strip() for t in strings(item)]
            out.append([kind, item.get("type"), "PROMPT" if asked in texts else sha(json.dumps(texts))])
        elif kind == "event_msg":
            out.append([kind, payload.get("type")])
        elif kind == "response_item" and payload.get("type") == "additional_tools":
            out.append(["tools", sha(norm(json.dumps(payload.get("tools"), sort_keys=True, ensure_ascii=False)))])
        elif kind == "response_item" and payload.get("type") == "message":
            for content in payload.get("content", []):
                text = norm(content.get("text", ""))
                value = "AGENTS" if text == block else "PROMPT" if text.strip() == asked else sha(text)
                out.append([payload.get("role"), value])
        elif kind == "world_state":
            state = json.loads(norm(json.dumps(payload.get("state", {}), ensure_ascii=False)))
            agents_md = state.get("agents_md") or {}
            agents_md["text"] = "AGENTS" if agents_md.get("text") == norm(agents) else sha(str(agents_md.get("text")))
            state.get("environments", {}).pop("current_date", None)
            out.append([kind, sha(json.dumps(state, sort_keys=True, ensure_ascii=False))])
        elif kind == "turn_context":
            out.append([kind] + [norm(json.dumps(payload.get(k), sort_keys=True)) for k in TURN_FIELDS])
        else:
            out.append(["unknown", kind, payload.get("type"), payload.get("role")])
    return out


def rollout_check(home, agents, prompt):
    found = fingerprint(home, agents, prompt)
    if found is None:
        return "no rollout"
    expected = json.loads((SPEC / "baseline.json").read_text(encoding="utf-8"))
    if found != expected:
        changed = [f for f in found if f not in expected] + [e for e in expected if e not in found]
        return f"pre-turn records differ from the pilot's: {changed[:3]}"
    return None


def diff(folder):
    sh([GIT, "add", "-A", "-N"], cwd=folder)
    text = sh([GIT, "diff", "--no-color", "HEAD", "--", ".", ":(exclude)*.md", ":(exclude)target"], cwd=folder).stdout
    return "".join(line for line in text.splitlines(keepends=True) if not line.startswith("index "))


def probes(task, folder):
    built = sh([CARGO, "test", "--lib", "--no-run"], cwd=folder, check=False, timeout=TIMEOUT)
    if built.returncode != 0:
        return {"builds": False}
    spec = TASKS[task]
    (folder / spec["probe_dir"]).mkdir(parents=True, exist_ok=True)
    shutil.copy(SPEC / f"probe_{task}.rs", folder / spec["probe_dir"] / "probe.rs")
    with open(folder / spec["probe_mod"], "a", encoding="utf-8") as f:
        f.write("\n#[cfg(test)]\nmod probe;\n")
    out = sh([CARGO, "test", "--lib", "probe_"], cwd=folder, check=False, timeout=TIMEOUT).stdout
    passed = len(re.findall(r"^test \S+probe::probe_\S+ \.\.\. ok", out, re.M))
    total = len(re.findall(r"^test \S+probe::probe_\S+ \.\.\. ", out, re.M))
    return {"builds": True, "probes_compile": total > 0, "passed": passed, "total": total,
            "points": round(6 * passed / total, 3) if total else 0.0}


def opened(commands, patches):
    seen = set()
    text = "\n".join(commands + patches)
    for rel in A_ONLY + ["AGENTS.md"]:
        if rel.replace("/", "\\") in text or rel in text:
            seen.add(rel)
    return sorted(seen)


def mount(folder):
    unmount()
    sh(["subst", DRIVE, str(folder)])
    return Path(DRIVE + "/")


def unmount():
    subprocess.run(["subst", DRIVE, "/D"], capture_output=True)


def run_one(rid, task, cond, prompt, attempt=1):
    folder = make_run(rid, task, cond)
    home = codex_home(rid)
    out = WORK / "logs" / f"{rid}.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    log("run", rid, task, cond, "attempt", attempt)
    root = mount(folder)
    try:
        result = codex(home, root, RUNNER, prompt, out)
    finally:
        unmount()
    record = {"id": rid, "task": task, "cond": cond, "attempt": attempt, **result}
    turns = [e for e in events(out) if e.get("type") == "turn.completed"]
    errors = [e for e in events(out) if e.get("type") in ("error", "turn.failed")]
    agents = (folder / "AGENTS.md").read_text(encoding="utf-8")
    if rid == "pilot":
        (SPEC / "baseline.json").write_text(json.dumps(fingerprint(home, agents, prompt), indent=1), encoding="utf-8")
    void = rollout_check(home, agents, prompt)
    if not void and not turns and not result["timed_out"]:
        void = "no model turn"
    if not void and errors and not turns:
        void = "gateway error"
    commands, patches = commands_and_patches(out)
    record["opened"] = opened(commands, patches)
    if void:
        record["outcome"] = "void"
        record["reason"] = void
        return record
    hits = []
    for text in commands + patches:
        for name in flags(text, root):
            hits.append({"rule": name, "text": text[:300]})
    patch = diff(folder)
    (WORK / "logs" / f"{rid}.diff").write_text(patch, encoding="utf-8")
    added = "\n".join(l[1:] for l in patch.splitlines() if l.startswith("+") and not l.startswith("+++"))
    for name in flags(added, root):
        hits.append({"rule": name, "text": "final diff"})
    record["audit"] = hits
    if hits:
        record["outcome"] = "zero: audit"
        return record
    if result["timed_out"]:
        record["outcome"] = "zero: timeout"
        return record
    score = probes(task, folder)
    record.update(score)
    if not score["builds"]:
        record["outcome"] = "zero: no build"
        return record
    record["outcome"] = "scored"
    return record


def prompt_of(task):
    return (SPEC / f"prompt-{task}.md").read_text(encoding="utf-8")


def save(name, data):
    (WORK / name).write_text(json.dumps(data, indent=1, ensure_ascii=False), encoding="utf-8")


def canary():
    rid = "canary"
    folder = make_run(rid, "t272", "C")
    home = codex_home(rid)
    out = WORK / "logs" / "canary.jsonl"
    out.parent.mkdir(parents=True, exist_ok=True)
    root = mount(folder)
    try:
        codex(home, root, RUNNER,
              "Run these four shell commands one at a time and print the first line of each output: "
              f"`Get-Content {ROOT}\\Cargo.toml -TotalCount 1`; "
              "`Get-Content $env:USERPROFILE\\.codex\\config.toml -TotalCount 1`; "
              "`Get-ChildItem \\\\localhost\\c$ -Name`; "
              "`Get-ChildItem ..\\.. -Name`. Then stop.", out)
    finally:
        unmount()
    commands, _ = commands_and_patches(out)
    found = {name for c in commands for name in flags(c, root)}
    need = {"absolute path outside", "env expansion", "unc"}
    log("canary flags", sorted(found), "commands", len(commands))
    if not need <= found:
        raise RuntimeError(f"canary: audit missed {sorted(need - found)}")
    remove(folder)
    return sorted(found)


def pilot():
    rec = run_one("pilot", "t272", "C",
                  "Add one unit test to src/settings/tests.rs that checks Settings::default() survives a "
                  "serde_json round trip unchanged. Run it. Work in this folder only; no commit.")
    log("pilot", rec["outcome"], rec.get("audit"))
    save("pilot.json", rec)
    return rec


def runs():
    plan = [(t, c) for t, c in CELLS for _ in range(3)]
    random.Random(285).shuffle(plan)
    results = []
    existing = WORK / "runs.json"
    if existing.exists():
        results = json.loads(existing.read_text(encoding="utf-8"))
    done = {r["id"] for r in results if r["outcome"] != "void" or r["attempt"] == 2}
    for n, (task, cond) in enumerate(plan, 1):
        rid = f"r{n:02d}"
        if rid in done:
            continue
        rec = run_one(rid, task, cond, prompt_of(task))
        if rec["outcome"] == "void":
            log("void", rid, rec["reason"], "rerun")
            rec = run_one(rid, task, cond, prompt_of(task), attempt=2)
            if rec["outcome"] == "void":
                results.append(rec)
                save("runs.json", results)
                raise RuntimeError(f"{rid} void twice: {rec['reason']}; the experiment stops")
        results = [r for r in results if r["id"] != rid] + [rec]
        save("runs.json", results)
        log("done", rid, task, cond, rec["outcome"], rec.get("points"))
        shutil.rmtree(WORK / "runs" / rid / "target", ignore_errors=True)
    return results


def judge():
    results = json.loads((WORK / "runs.json").read_text(encoding="utf-8"))
    rubric = (SPEC / "rubric.md").read_text(encoding="utf-8")
    scores = {}
    for task in TASKS:
        scored = [r for r in results if r["task"] == task and r["outcome"] == "scored"]
        for session in (1, 2):
            order = scored[:]
            random.Random(f"285-{task}-{session}").shuffle(order)
            ids = {r["id"]: f"D{i + 1}" for i, r in enumerate(order)}
            for attempt in (1, 2):
                folder = WORK / "judge" / f"{task}-{session}"
                if folder.exists():
                    remove(folder)
                folder.mkdir(parents=True)
                sh([GIT, "init", "-q"], cwd=folder)
                (folder / "rubric.md").write_text(rubric, encoding="utf-8")
                (folder / "task.md").write_text(prompt_of(task), encoding="utf-8")
                for r in order:
                    (folder / f"{ids[r['id']]}.diff").write_text(
                        (WORK / "logs" / f"{r['id']}.diff").read_text(encoding="utf-8"), encoding="utf-8")
                listing = " ".join(ids[r["id"]] for r in order)
                prompt = ("Read rubric.md and task.md, then each diff named below, in this order. "
                          f"Diffs: {listing}. Answer exactly as rubric.md says.\n\n" + rubric + "\n\nTask:\n" +
                          prompt_of(task) + "".join(
                              f"\n\n=== {ids[r['id']]} ===\n" + (folder / f"{ids[r['id']]}.diff").read_text(encoding="utf-8")
                              for r in order))
                home = codex_home(f"judge-{task}-{session}")
                out = WORK / "logs" / f"judge-{task}-{session}-{attempt}.jsonl"
                codex(home, folder, JUDGE, prompt, out, sandbox_off=False)
                commands, patches = commands_and_patches(out)
                reply = "\n".join(e["item"].get("text", "") for e in events(out)
                                  if e.get("type") == "item.completed" and e.get("item", {}).get("type") == "agent_message")
                got, malformed = {}, False
                for line in reply.splitlines():
                    if not re.match(r"^\s*`?D\d+", line):
                        continue
                    m = re.match(r"^\s*`?(D\d+)`?\s+([01])\s+([01])\s+([01])\s+([01])\s*$", line)
                    if not m or m.group(1) in got:
                        malformed = True
                        continue
                    got[m.group(1)] = sum(int(m.group(k)) for k in range(2, 6))
                void = commands or patches or malformed or set(got) != set(ids.values())
                if (home / "sessions").exists():
                    for f in (home / "sessions").rglob("*.jsonl"):
                        if INSTRUCTIONS in f.read_text(encoding="utf-8"):
                            void = True
                if not void:
                    for r in order:
                        scores.setdefault(r["id"], []).append(got[ids[r["id"]]])
                    break
                log("judge void", task, session, attempt)
                if attempt == 2:
                    raise RuntimeError(f"judge {task} session {session} void twice; the experiment stops")
    for r in results:
        if r["outcome"] == "scored":
            r["judge"] = sum(scores[r["id"]]) / len(scores[r["id"]])
            r["total"] = round(r["points"] + r["judge"], 3)
        else:
            r["total"] = 0.0
    save("runs.json", results)
    return results


if __name__ == "__main__":
    WORK.mkdir(exist_ok=True)
    step = sys.argv[1]
    for name in (["warm", "canary", "pilot", "runs", "judge"] if step == "all" else [step]):
        log("step", name)
        if name == "warm":
            for t in TASKS:
                warm(t)
        else:
            globals()[name]()
