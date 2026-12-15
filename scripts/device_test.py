#!/usr/bin/env python3
"""Checks OmniBoard on a running emulator or phone with real taps.

Usage: device_test.py APK OUTDIR

The debug build has a test screen (TestActivity) and writes key positions and
field contents to logcat with the tag OBTEST. This script taps the keys like a
person would and compares what ends up in the fields. Results go to
OUTDIR/results.txt; the exit code is 1 when any check failed.
"""

import json
import os
import re
import subprocess
import sys
import time

PKG = "io.github.andrasulthan.omniboard"
IME = PKG + "/.OmniImeService"

APK = sys.argv[1]
OUT = sys.argv[2]
os.makedirs(OUT, exist_ok=True)
results = []


def adb(*args, timeout=120):
    try:
        return subprocess.run(
            ["adb", *args], capture_output=True, text=True, encoding="utf-8",
            errors="replace", timeout=timeout
        )
    except subprocess.TimeoutExpired:
        return subprocess.CompletedProcess(args, 1, "", "timeout")


def sh(cmd, timeout=120):
    return adb("shell", cmd, timeout=timeout).stdout.strip()


def check(name, ok, detail=""):
    line = f"{'PASS' if ok else 'FAIL'} {name}" + (f" -- {detail}" if detail else "")
    print(line, flush=True)
    results.append(line)
    # Written after every check, so a crash of this script still leaves results.
    with open(os.path.join(OUT, "results.txt"), "w") as f:
        f.write("\n".join(results) + "\n")
    return ok


def note(text):
    """Extra facts for the summary (not a check)."""
    for line in text.splitlines():
        line = line.strip()
        if line:
            results.append("INFO " + line[:220])
            print("INFO " + line[:220], flush=True)
    with open(os.path.join(OUT, "results.txt"), "w") as f:
        f.write("\n".join(results) + "\n")


def diagnose(label):
    """What the system thinks about the keyboard right now."""
    note(f"--- {label}")
    ims = sh("dumpsys input_method")
    keep = re.compile(r"mCurMethodId|mInputShown|mCurFocusedWindowName|mCurId=|mVisibleBound|"
                      r"mShowRequested|mWindowVisible|mIsInputViewShown|mInputStarted|mDecorViewVisible|"
                      r"mServedView=|mCurClient")
    note("\n".join(l for l in ims.splitlines() if keep.search(l))[:1500])
    note("pid " + sh(f"pidof {PKG}"))
    note("focus " + "\n".join(l for l in sh("dumpsys window").splitlines()
                              if "mCurrentFocus" in l or "mInputMethodWindow" in l)[:400])
    log = adb("logcat", "-d", "-t", "4000").stdout.splitlines()
    rel = [l for l in log if re.search(r"OmniBoard|omniboard|AndroidRuntime|InputMethodService|ImeTracker", l)]
    note("\n".join(rel[-25:]))


def shot(name):
    with open(os.path.join(OUT, f"{name}.png"), "wb") as f:
        try:
            f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"],
                                   capture_output=True, timeout=60).stdout)
        except subprocess.TimeoutExpired:
            pass


LINE = re.compile(r"OBTEST[^:]*:\s?(.*)$")


def messages():
    out = adb("logcat", "-d", "-v", "brief", "-s", "OBTEST:I").stdout
    msgs = []
    for line in out.splitlines():
        m = LINE.search(line)
        if m:
            msgs.append(m.group(1).rstrip("\r"))
    return msgs


def blocks_done():
    return sum(1 for m in messages() if m == "keys done")


def last_block():
    """The latest complete set of key positions: (page, {name: (x, y)})."""
    msgs = messages()
    end = max((i for i, m in enumerate(msgs) if m == "keys done"), default=-1)
    if end < 0:
        return None, {}
    start = max(i for i in range(end) if msgs[i].startswith("page "))
    page = msgs[start].split()[1]
    keys = {}
    for m in msgs[start + 1:end]:
        parts = m.split()
        if len(parts) == 4 and parts[0] == "key":
            keys[parts[1]] = (int(parts[2]), int(parts[3]))
    return page, keys


def fields():
    pos = {}
    for m in messages():
        parts = m.split()
        if len(parts) == 4 and parts[0] == "field":
            pos[parts[1]] = (int(parts[2]), int(parts[3]))
    return pos


def text(tag):
    value = ""
    prefix = f"text {tag} "
    for m in messages():
        if m.startswith(prefix):
            try:
                value = json.loads(m[len(prefix):])
            except ValueError:
                pass
    return value


def wait(cond, timeout=15.0):
    end = time.time() + timeout
    while time.time() < end:
        v = cond()
        if v:
            return v
        time.sleep(0.4)
    return cond()


def settle(limit=10.0):
    """Waits until the keyboard stops moving (no new key positions for a while)."""
    end = time.time() + limit
    n = blocks_done()
    while time.time() < end:
        time.sleep(1.5)
        m = blocks_done()
        if m == n:
            break
        n = m
    return last_block()


def wait_block(before, timeout=15.0):
    """Waits for a new set of key positions after `before` sets were logged."""
    wait(lambda: blocks_done() > before, timeout)
    return settle()


def tap(x, y):
    sh(f"input tap {x} {y}")


def tap_keys(names, keys=None):
    # Always the newest positions: the keyboard can move a little after it
    # appears (for example when the navigation bar space arrives late).
    latest = last_block()[1]
    keys = latest or keys or {}
    cmds = []
    for n in names:
        if n not in keys:
            print(f"  no key {n}", flush=True)
            return False
        x, y = keys[n]
        cmds.append(f"input tap {x} {y}")
    # One shell call for several taps is much faster.
    sh("; ".join(cmds), timeout=300)
    return True


def letters(s):
    out = []
    for c in s:
        out.append("space" if c == " " else f"text:{c.lower()}")
    return out


def clear_dialogs():
    """Slow emulators sometimes show "isn't responding" for system apps; close them."""
    for _ in range(5):
        cur = "\n".join(l for l in sh("dumpsys window").splitlines() if "mCurrentFocus" in l)
        m = re.search(r"(?:Not Responding|Application Error|isn't responding)[^:]*: ([\w.]+)", cur)
        if not m:
            return
        other = m.group(1)
        note(f"closed a dialog: {cur.strip()[:160]}")
        if other != PKG:
            sh(f"am force-stop {other}")
        sh("input keyevent KEYCODE_BACK")
        time.sleep(2)
        sh(f"am start -W -n {PKG}/.TestActivity")
        time.sleep(2)


def focus(tag, tries=3):
    """Taps a test field and returns the keyboard that appears for it."""
    for _ in range(tries):
        clear_dialogs()
        before = blocks_done()
        pos = wait(lambda: fields().get(tag))
        if not pos:
            return None, {}
        tap(*pos)
        # The very first start of the keyboard can take a while.
        if wait(lambda: blocks_done() > before, 12.0):
            return settle()
    return last_block()


def metrics_line():
    lines = [m for m in messages() if m.startswith("metrics ")]
    return lines[-1] if lines else ""


# ---------------------------------------------------------------- setup

api = sh("getprop ro.build.version.sdk")
print(f"Android API {api}", flush=True)
# Slow emulators answer adb before Android has fully started: wait for that first.
for _ in range(90):
    if sh("getprop sys.boot_completed") == "1" and sh("pm path android").startswith("package:"):
        break
    time.sleep(2)
time.sleep(5)
out = ""
for _ in range(4):
    r = adb("install", "-r", APK, timeout=300)
    out = (r.stdout + r.stderr).strip()[-200:]
    if sh(f"pm path {PKG}").startswith("package:"):
        break
    time.sleep(10)
check("install", sh(f"pm path {PKG}").startswith("package:"), out)
# Newer Android versions register a freshly installed keyboard a moment later.
current = ""
for _ in range(30):
    sh(f"ime enable {IME}")
    sh(f"ime set {IME}")
    current = sh("settings get secure default_input_method")
    if current == IME:
        break
    time.sleep(2)
check("keyboard selected", current == IME, current)
# Emulators can report a physical keyboard; Android then hides on-screen keyboards.
sh("settings put secure show_ime_with_hard_keyboard 1")
note("hardware keyboard: " + " ".join(l.strip() for l in sh("dumpsys input_method").splitlines()
                                       if "HardKeyboard" in l or "hardKeyboard" in l)[:200])
sh("settings put system accelerometer_rotation 0")
sh("settings put system user_rotation 0")
adb("logcat", "-G", "16M")
adb("logcat", "-c")
adb("logcat", "-b", "crash", "-c")
clear_dialogs()
sh(f"am start -W -n {PKG}/.TestActivity")
check("test screen opens", bool(wait(lambda: fields().get("search"))))

# ---------------------------------------------------------------- typing

page, keys = focus("main")
if not check("keyboard shows letters", page == "letters" and "text:q" in keys,
             f"page={page} keys={len(keys)}"):
    diagnose("keyboard did not show")
note(" / ".join(m for m in messages() if m.startswith("insets "))[-200:] + " / " + metrics_line())
portrait_span = (max(y for _, y in keys.values()) - min(y for _, y in keys.values())) if keys else 0
shot("01-letters")

tap_keys(letters("hello. world"), keys)
got = wait(lambda: text("main") == "Hello. World" and text("main")) or text("main")
check("typing with automatic capitals", got == "Hello. World", repr(got))

# Long-press q for its hint (1).
x, y = keys.get("text:q", (0, 0))
sh(f"input swipe {x} {y} {x} {y} 800")
got = wait(lambda: text("main").endswith("1") and text("main")) or text("main")
check("long-press types the hint", got == "Hello. World1", repr(got))

tap_keys(["delete"], keys)
got = wait(lambda: text("main") == "Hello. World" and text("main")) or text("main")
check("delete removes one character", got == "Hello. World", repr(got))

# Symbols, second page, = and back to letters.
before = blocks_done()
tap_keys(["symbols"], keys)
page, sym = wait_block(before)
check("?123 opens symbols", page == "symbols", f"page={page}")
before = blocks_done()
tap_keys(["more"], sym)
page, more = wait_block(before)
check("=\\< opens the second symbols page", page == "more" and "text:=" in more, f"page={page}")
tap_keys(["text:="], more)
got = wait(lambda: text("main").endswith("=") and text("main")) or text("main")
check("= types", got == "Hello. World=", repr(got))
before = blocks_done()
tap_keys(["letters"], more)
page, keys = wait_block(before)
check("abc goes back to letters", page == "letters", f"page={page}")

tap_keys(["enter"], keys)
got = wait(lambda: text("main").endswith("\n") and text("main")) or text("main")
check("enter adds a new line", got == "Hello. World=\n", repr(got))

# ---------------------------------------------------------------- trackpad

tap_keys(letters("abcdef"), keys)
wait(lambda: text("main").endswith("bcdef"))
sx, sy = keys.get("space", (0, 0))
sh(f"input swipe {sx} {sy} {sx - 120} {sy} 1500")
time.sleep(0.5)
tap_keys(["text:x"], keys)
got = wait(lambda: "x" in text("main") and text("main")) or text("main")
last_line = got.split("\n")[-1]
check("space-bar trackpad moves the cursor",
      "x" in last_line and not last_line.endswith("x") and " " not in last_line,
      repr(got))
shot("02-after-trackpad")

# ---------------------------------------------------------------- emoji

def emoji_shown():
    return sum(1 for m in messages() if m == "emoji shown")


for _ in range(3):
    shown = emoji_shown()
    tap_keys(["emoji"], keys)
    if wait(lambda: emoji_shown() > shown, 8.0):
        break
time.sleep(1.0)
shot("03-emoji")
# Somewhere in the emoji grid (where the a-s-d row of the keyboard was).
ax, ay = keys.get("text:a", (0, 0))
gx = keys.get("text:g", (ax, ay))[0]
before_text = text("main")
tap(gx, ay)
time.sleep(0.6)
emoji_typed = text("main")
# "abc" sits where ?123 is on the keyboard.
tap_keys(["symbols"], keys)
time.sleep(0.8)
tap_keys(["text:a"], keys)
emoji_a = re.compile(r"[^\x00-\x7f]a")
got = wait(lambda: emoji_a.search(text("main")) and text("main")) or text("main")
check("emoji panel types an emoji",
      len(emoji_typed) > len(before_text) and any(ord(c) > 0x2000 for c in emoji_typed),
      repr(emoji_typed[-12:]))
check("abc closes the emoji panel and typing goes on", bool(emoji_a.search(got)), repr(got[-12:]))

# ---------------------------------------------------------------- emoji: slide sideways, search

def last_section():
    secs = [m for m in messages() if m.startswith("emoji section ")]
    return int(secs[-1].split()[-1]) if secs else -1


page, keys = settle()
qx, qy = keys.get("text:q", (0, 0))
ay = keys.get("text:a", (0, 0))[1]
sx, sy = keys.get("space", (0, 0))
dpx = max(1.0, (ay - qy) / 54.0)  # one dp in pixels (rows are 54 dp apart)
width = int(sh("wm size").split()[-1].split("x")[0]) if "x" in sh("wm size") else 1080
if width > 2 * sx + 200:  # landscape-proof: the screen is as wide as twice the space key centre
    width = 2 * sx

def geom(prefix):
    """Latest on-screen position the debug build logged for `prefix`."""
    lines = [m for m in messages() if m.startswith(prefix + " ")]
    return [int(v) for v in lines[-1].split()[1:]] if lines else None


def count(prefix):
    return sum(1 for m in messages() if m.startswith(prefix + " "))


strips = count("emojistrip")
for _ in range(3):
    shown = emoji_shown()
    tap_keys(["emoji"], keys)
    if wait(lambda: emoji_shown() > shown, 8.0):
        break
wait(lambda: count("emojistrip") > strips, 8.0)
time.sleep(0.5)
start = last_section()
g = geom("emojistrip") or [0, int(ay - 40 * dpx), width, int(130 * dpx)]
note(f"emoji strip at {g}")
sx0, sy0, sw, shh = g
swipe_y = sy0 + int(shh * 0.6)
# Smileys alone is several screens wide, so keep sliding until the next
# category comes into view (or give up after ten slides).
for _ in range(10):
    sh(f"input swipe {sx0 + int(sw * 0.85)} {swipe_y} {sx0 + int(sw * 0.1)} {swipe_y} 300")
    if wait(lambda: last_section() > max(start, 0), 1.5):
        break
time.sleep(0.5)
shot("04-emoji-slid")
if not check("emoji slide sideways to the next categories", last_section() > max(start, 0),
             f"section {start} -> {last_section()}"):
    note("\n".join([m for m in messages() if m.startswith("strip ")][-6:]))
lt = geom("emojilasttab")
if lt:
    tap(lt[0], lt[1])
check("category icon jumps to its emoji", bool(wait(lambda: last_section() >= 7, 6.0)),
      f"section {last_section()}")


def search_log():
    s = [m for m in messages() if m.startswith("search ")]
    return s[-1] if s else ""


shown_search = sum(1 for m in messages() if m == "search shown")
box = geom("emojibox") or [width // 2, int(qy - 8 * dpx)]
results_logged = count("searchresults")
tap(box[0], box[1])
check("search box opens the emoji search",
      bool(wait(lambda: sum(1 for m in messages() if m == "search shown") > shown_search, 8.0)))
page, keys = settle()
before_text = text("main")
tap_keys(letters("kucing"), keys)
found = wait(lambda: search_log().startswith('search "kucing"') and search_log(), 10.0) or search_log()
check("typing searches emoji (kucing)", found.startswith('search "kucing"') and int(found.split()[-1]) > 0,
      found)
check("search text does not reach the app", text("main") == before_text, repr(text("main")[-8:]))
shot("05-emoji-search")
wait(lambda: count("searchresults") > results_logged, 6.0)
r = geom("searchresults") or [0, int(qy - 80 * dpx), width, int(48 * dpx)]
note(f"search results at {r}")
rx, ry, rw, rh = r
emoji_before = sum(1 for c in before_text if ord(c) > 0x2000)
tap(rx + int(6 * dpx + rh / 2), ry + rh // 2)
got = wait(lambda: sum(1 for c in text("main") if ord(c) > 0x2000) > emoji_before and text("main")) or text("main")
check("tapping a search result types it",
      sum(1 for c in got if ord(c) > 0x2000) > emoji_before, repr(got[-6:]))
shown = emoji_shown()
tap_keys(["enter"], keys)
check("enter closes the search", bool(wait(lambda: emoji_shown() > shown, 8.0)))
time.sleep(0.8)
bs = text("main").count("b")
tap_keys(["symbols"], keys)
time.sleep(0.8)
tap_keys(["text:b"], keys)
got = wait(lambda: text("main").count("b") > bs and text("main")) or text("main")
check("back to letters after the search", got.count("b") > bs, repr(got[-6:]))

# ---------------------------------------------------------------- other fields

page, keys = focus("pass")
tap_keys(letters("ab"), keys)
got = wait(lambda: text("pass") == "ab" and text("pass")) or text("pass")
check("password field: no capitals, typing works", got == "ab", repr(got))

page, keys = focus("num")
check("number field opens on symbols", page == "symbols", f"page={page}")
tap_keys(["text:1", "text:2"], keys)
got = wait(lambda: text("num") == "12" and text("num")) or text("num")
check("number field types digits", got == "12", repr(got))

page, keys = focus("search")
tap_keys(["text:a", "enter"], keys)
acted = wait(lambda: any(m.startswith("action search 3") for m in messages()))
check("enter in a search field searches", bool(acted))

# ---------------------------------------------------------------- landscape

def rotation():
    out = sh("dumpsys window displays")
    m = re.search(r"mCurrentRotation=(?:ROTATION_)?(\d+)", out) or re.search(r"mRotation=(\d+)", out)
    return m.group(1) if m else "?"


# Turn the screen sideways and make sure it really happened.
for _ in range(5):
    sh("settings put system accelerometer_rotation 0")
    sh("settings put system user_rotation 1")
    if wait(lambda: rotation() in ("1", "90"), 8.0):
        break
note(f"screen rotation {rotation()}")
time.sleep(3.0)
page, keys = focus("main")
# The keyboard can get the new screen size a while after the app does.
for _ in range(3):
    if wait(lambda: ", true," in metrics_line(), 12.0):
        break
    page, keys = focus("main", tries=1)
page, keys = settle()
shot("04-landscape")
span = (max(y for _, y in keys.values()) - min(y for _, y in keys.values())) if keys else 0
check("landscape: keyboard shows", page == "letters" and "text:z" in keys, f"keys={len(keys)}")
check("landscape: lower rows than portrait", 0 < span < portrait_span,
      f"landscape {span}px, portrait {portrait_span}px, {metrics_line()}")
zs = text("main").lower().count("z")
tap_keys(["text:z"], keys)
got = wait(lambda: text("main").lower().count("z") > zs and text("main")) or text("main")
check("landscape: typing works", got.lower().count("z") > zs, repr(got[-12:]))
dump = sh(f"dumpsys activity service {IME}")
m = re.search(r"mIsFullscreen=(\w+)", dump)
if m:
    check("landscape: app stays visible (no full-screen text box)", m.group(1) == "false",
          f"mIsFullscreen={m.group(1)}")
else:
    print("  (fullscreen state not in dumpsys on this Android version)", flush=True)
sh("settings put system user_rotation 0")
time.sleep(2.0)

# ---------------------------------------------------------------- crashes

crash = adb("logcat", "-d", "-b", "crash").stdout
main_log = adb("logcat", "-d").stdout
with open(os.path.join(OUT, "logcat.txt"), "w") as f:
    f.write(main_log)
with open(os.path.join(OUT, "crash.txt"), "w") as f:
    f.write(crash)
check("no crash", PKG not in crash, "see crash.txt")
check("Rust core loaded", "Could not load the Rust core" not in main_log)

with open(os.path.join(OUT, "results.txt"), "w") as f:
    f.write(f"Android API {api}\n" + "\n".join(results) + "\n")

failed = [r for r in results if r.startswith("FAIL")]
print(f"\n{len(results) - len(failed)} passed, {len(failed)} failed", flush=True)
sys.exit(1 if failed else 0)
