#!/usr/bin/env python3
"""Pre-commit: stamp chromasmith-22.html BUILD as 1.MMDDx (x = A,B,C... per commit that day).
Letter follows the later of HEAD's and origin/main's BUILD, so it is idempotent. Patches the working file AND the
index blob, so other agents' unstaged edits in the file are never staged by this."""
import datetime, re, subprocess

F = "chromasmith-22.html"
RE = re.compile(r"const BUILD='[^']*'")
def sh(*a, inp=None):
    return subprocess.run(a, input=inp, capture_output=True, check=True).stdout

today = datetime.date.today().strftime("%m%d")
def letter_at(ref):  # today's letter in that commit, or ""
    try:
        text = sh("git", "show", ref + ":" + F).decode("utf-8", "replace")
    except subprocess.CalledProcessError:
        return ""
    m = re.search(r"const BUILD='1\.(\d{4})([A-Z])'", text)
    return m.group(2) if m and m.group(1) == today else ""

# origin/main too: a branch cut earlier would otherwise merge back an older letter than the one already live.
last = max(letter_at("HEAD"), letter_at("origin/main"))
letter = chr(ord(last) + 1) if last and last < "Z" else "A"
new = "const BUILD='1.%s%s'" % (today, letter)

def patch(b):
    return RE.sub(new, b, count=1)

work = open(F, encoding="utf-8", newline="").read()
open(F, "w", encoding="utf-8", newline="").write(patch(work))
staged = sh("git", "show", ":" + F)
blob = sh("git", "hash-object", "-w", "--stdin", inp=patch(staged.decode("utf-8")).encode("utf-8")).decode().strip()
mode = sh("git", "ls-files", "-s", F).split()[0].decode()
sh("git", "update-index", "--cacheinfo", "%s,%s,%s" % (mode, blob, F))
print("BUILD ->", new)

# Keep src/app/ (docs/plans/refactor-plan.md) in step: patch the staged + working segment that holds the stamp.
import glob, os
for seg in sorted(glob.glob("src/app/**/*.js.html", recursive=True)):
    try:
        staged_seg = sh("git", "show", ":" + seg).decode("utf-8")
    except subprocess.CalledProcessError:
        continue
    if not RE.search(staged_seg):
        continue
    blob = sh("git", "hash-object", "-w", "--stdin", inp=patch(staged_seg).encode("utf-8")).decode().strip()
    mode = sh("git", "ls-files", "-s", seg).split()[0].decode()
    sh("git", "update-index", "--cacheinfo", "%s,%s,%s" % (mode, blob, seg))
    w = open(seg, encoding="utf-8", newline="").read()
    open(seg, "w", encoding="utf-8", newline="").write(patch(w))
    break
