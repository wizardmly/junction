#!/usr/bin/env python3
"""Runs the Windows test program under Wine in parallel shards.

usage: run_tests.py WIN_SH TEST_EXE [-j N] [--timeout SECONDS] [FILTER]

Prints every test that failed or didn't finish, with its output, and exits
with 1 when there is one. A shard that hangs is stopped at the timeout and
its unfinished tests are run again one by one, so one hang doesn't hide the
results of its neighbours.
"""
import argparse
import concurrent.futures
import re
import signal
import subprocess
import sys
import os

RESULT = re.compile(r"^test (\S+) (?:- should panic )?\.\.\. (ok|FAILED|ignored)", re.M)


def run(command, timeout):
    """The program's output, and whether it ended by itself."""
    child = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        out, _ = child.communicate(timeout=timeout)
        ended = True
    except subprocess.TimeoutExpired:
        os.killpg(child.pid, signal.SIGKILL)
        out, _ = child.communicate()
        ended = False
    return out.decode("utf-8", "replace").replace("\r", ""), ended


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("wine")
    parser.add_argument("exe")
    parser.add_argument("filter", nargs="?", default="")
    parser.add_argument("-j", type=int, default=os.cpu_count() or 4)
    parser.add_argument("--timeout", type=int, default=240)
    args = parser.parse_args()

    listing, _ = run([args.wine, "wine", args.exe, "--list"], 60)
    names = [line[: -len(": test")] for line in listing.splitlines() if line.endswith(": test")]
    names = [name for name in names if args.filter in name]
    if not names:
        sys.exit(f"no test matches {args.filter!r}\n{listing[-2000:]}")
    # Windows limits a command line to 32767 characters.
    shards = max(args.j * 3, len(names) // 250 + 1)
    shards = [names[i::shards] for i in range(shards) if names[i::shards]]

    results, details = {}, {}

    def shard(tests, timeout, threads):
        out, ended = run([args.wine, "wine", args.exe, "--exact", f"--test-threads={threads}", *tests], timeout)
        found = dict(RESULT.findall(out))
        for name in tests:
            block = re.search(rf"^---- {re.escape(name)} stdout ----\n(.*?)(?=^---- |^failures:)", out, re.M | re.S)
            if block:
                details[name] = block.group(1).strip()
        return tests, found, out, ended

    with concurrent.futures.ThreadPoolExecutor(args.j) as pool:
        again = []
        for tests, found, out, ended in pool.map(lambda t: shard(t, args.timeout, 2), shards):
            results.update(found)
            again += [name for name in tests if name not in found]
            print(f"  {len(results)} / {len(names)}", flush=True)
        for (name,), found, out, ended in pool.map(lambda n: shard([n], 60, 1), again):
            results[name] = found.get(name) or ("CRASHED" if ended else "TIMED OUT")
            if name not in found:
                details[name] = out[-1500:]

    bad = sorted(name for name, result in results.items() if result not in ("ok", "ignored"))
    for name in bad:
        print(f"\n{results[name]}: {name}\n{details.get(name, '')[:1500]}")
    count = lambda what: sum(result == what for result in results.values())
    print(f"\n{count('ok')} passed, {len(bad)} failed, {count('ignored')} ignored")
    sys.exit(1 if bad else 0)


main()
