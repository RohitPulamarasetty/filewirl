#!/usr/bin/env python3
"""Reusable performance measurements for Filewirl. Offline; reads nothing but
the files and binaries you point it at.

  measure-performance.py cli  --binary target/release/filewirl [--images N --size PX --runs R]
  measure-performance.py app  --app /path/Filewirl\\ Studio.app [--settle SECONDS]
  measure-performance.py size --path FILE_OR_DIR [--path ...]
  measure-performance.py budgets           (print the budgets the numbers are judged by)

Every command prints JSON and exits 1 when a budget is exceeded, so CI or a
person can run it unchanged. Numbers are for the machine they ran on; compare
runs on the same machine, and record the machine alongside any claim.

How to read the numbers:
  * macOS: `time -l` peak RSS includes the allocator's cache. Peak is measured
    with MallocLargeCache=0, which reflects what processing needs.
  * macOS: WebKit helper processes are XPC services (parent pid 1), so a
    process tree cannot find them. `app` counts the helpers started during
    this run and reports them separately from the app's own footprint, and
    uses `footprint` (physical footprint), not RSS.
  * Windows and Linux app measurement is not implemented yet and says so.
"""
import argparse, hashlib, json, os, platform, plistlib, re, shutil, statistics, subprocess, sys, tempfile, time
from pathlib import Path

# Budgets for the target machine class (4 GB, dual core, integrated graphics).
BUDGETS = {
    "cli_start_ms": 150,            # `filewirl --version`, warm median
    "cold_start_s": 4.0,            # launch to settled window
    "idle_total_mb": 300,           # app + WebView helpers, idle
    "idle_cpu_percent": 1.0,        # whole app, idle, averaged
    "saver_peak_mb": 600,           # one 12-megapixel photo at a time
    "temp_disk_mb": 50,             # left behind after a batch
    "app_size_mb": 150,             # installed
}
MAC = platform.system() == "Darwin"
LINUX = platform.system() == "Linux"


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def machine():
    info = {"system": platform.platform(), "cpus": os.cpu_count()}
    try:
        if MAC:
            info["memory_gb"] = round(int(run(["sysctl", "-n", "hw.memsize"]).stdout) / 2**30, 1)
            info["chip"] = run(["sysctl", "-n", "machdep.cpu.brand_string"]).stdout.strip()
        elif LINUX:
            info["memory_gb"] = round(int(re.search(r"MemTotal:\s+(\d+)", open("/proc/meminfo").read()).group(1)) / 2**20, 1)
    except Exception:
        pass
    return info


def make_images(directory, count, size):
    """Deterministic noisy photos so encode work is realistic and repeatable."""
    from PIL import Image
    import random
    rng = random.Random(7)
    for i in range(count):
        data = bytes(rng.getrandbits(8) for _ in range(256 * 256 * 3))
        tile = Image.frombytes("RGB", (256, 256), data)
        img = tile.resize((size, size * 3 // 4), Image.BICUBIC)
        img.save(directory / f"photo-{i:03}.png")


def timed(cmd, env_extra=None):
    """Run once; return (seconds, peak_rss_mb, stdout) using the OS's own accounting."""
    env = {**os.environ, **(env_extra or {})}
    if MAC:
        env["MallocLargeCache"] = "0"
        wrapped = ["/usr/bin/time", "-l"] + cmd
    elif LINUX and shutil.which("/usr/bin/time"):
        wrapped = ["/usr/bin/time", "-v"] + cmd
    else:
        wrapped = cmd
    start = time.perf_counter()
    p = run(wrapped, env=env)
    elapsed = time.perf_counter() - start
    peak = None
    m = re.search(r"(\d+)\s+maximum resident set size", p.stderr)
    if m:
        peak = int(m.group(1)) / 2**20
    m = re.search(r"Maximum resident set size \(kbytes\): (\d+)", p.stderr)
    if m:
        peak = int(m.group(1)) / 1024
    if p.returncode != 0:
        raise SystemExit(f"command failed ({p.returncode}): {' '.join(cmd)}\n{p.stderr[-400:]}")
    return elapsed, peak, p.stdout


def tree_hash(directory):
    h = hashlib.sha256()
    for f in sorted(directory.glob("*")):
        h.update(f.name.encode())
        h.update(f.read_bytes())
    return h.hexdigest()[:16]


def cli(args):
    binary = str(Path(args.binary).resolve())
    out = {"machine": machine(), "images": args.images, "image_edge_px": args.size, "modes": {}}
    starts = []
    for _ in range(args.runs + 2):
        starts.append(timed([binary, "--version"])[0] * 1000)
    out["cli_start_ms"] = round(statistics.median(starts[2:]), 1)
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        src = tmp / "in"
        src.mkdir()
        make_images(src, args.images, args.size)
        files = sorted(str(p) for p in src.glob("*.png"))
        out["input_mb"] = round(sum(Path(f).stat().st_size for f in files) / 2**20, 1)
        hashes = set()
        for mode in ("resource-saver", "automatic", "maximum"):
            dest = tmp / f"out-{mode}"
            dest.mkdir()
            before = shutil.disk_usage(tmp).free
            seconds, peak, _ = timed([binary, "convert", "--performance", mode, "--to", "webp", "--output-dir", str(dest), *files])
            left = [p for p in tmp.rglob("*") if p.is_file() and not str(p).startswith((str(src), str(tmp / "out-")))]
            hashes.add(tree_hash(dest))
            out["modes"][mode] = {
                "seconds": round(seconds, 2),
                "files_per_second": round(args.images / seconds, 2),
                "peak_rss_mb": None if peak is None else round(peak),
                "outputs_mb": round(sum(p.stat().st_size for p in dest.iterdir()) / 2**20, 1),
                "stray_files": len(left),
            }
        out["identical_outputs_across_modes"] = len(hashes) == 1
    # Worker overhead: one tiny file, so process start and sandbox dominate.
    with tempfile.TemporaryDirectory() as tmp:
        tiny = Path(tmp) / "t.png"
        make_images(Path(tmp), 1, 64)
        tiny = next(Path(tmp).glob("*.png"))
        d = Path(tmp) / "o"
        d.mkdir()
        samples = []
        for i in range(5):
            dd = d / str(i)
            dd.mkdir()
            samples.append(timed([binary, "convert", "--to", "webp", "--output-dir", str(dd), str(tiny)])[0] * 1000)
        out["single_tiny_file_ms"] = round(statistics.median(samples))
    failures = []
    if out["cli_start_ms"] > BUDGETS["cli_start_ms"]:
        failures.append("cli_start_ms")
    saver = out["modes"]["resource-saver"]["peak_rss_mb"]
    if saver is not None and saver > BUDGETS["saver_peak_mb"]:
        failures.append("saver_peak_mb")
    if not out["identical_outputs_across_modes"]:
        failures.append("outputs differ between modes")
    if any(m["stray_files"] for m in out["modes"].values()):
        failures.append("temporary files left behind")
    return out, failures


def footprint_mb(pid):
    p = run(["footprint", "-p", str(pid)])
    m = re.search(r"Footprint:\s+([\d.]+)\s*(KB|MB|GB|B)", p.stdout)
    if not m:
        return None
    return float(m.group(1)) * {"B": 1 / 2**20, "KB": 1 / 1024, "MB": 1, "GB": 1024}[m.group(2)]


def webkit_helpers_since(epoch):
    """Helper pids whose start time is at or after `epoch` (macOS)."""
    found = []
    for line in run(["ps", "-axo", "pid=,lstart=,comm="]).stdout.splitlines():
        m = re.match(r"\s*(\d+)\s+(\w{3} \w{3}\s+\d+ [\d:]+ \d{4})\s+(.*)", line)
        if m and "com.apple.WebKit." in m.group(3):
            started = time.mktime(time.strptime(m.group(2), "%a %b %d %H:%M:%S %Y"))
            if started >= epoch - 1:
                found.append(int(m.group(1)))
    return found


def cpu_seconds(pid):
    p = run(["ps", "-o", "time=", "-p", str(pid)]).stdout.strip()
    if not p:
        return None
    parts = [float(x) for x in re.split(r"[:]", p)]
    secs = 0.0
    for x in parts:
        secs = secs * 60 + x
    return secs


def app(args):
    if not MAC:
        raise SystemExit("App measurement is implemented for macOS only so far (Windows and Linux are not measured yet).")
    bundle = Path(args.app)
    info = plistlib.loads((bundle / "Contents/Info.plist").read_bytes())
    binary = bundle / "Contents/MacOS" / info["CFBundleExecutable"]
    if run(["pgrep", "-f", str(binary)]).stdout.strip():
        raise SystemExit("That app is already running; quit it first so the start is cold for this run.")
    start_epoch = time.time()
    t0 = time.perf_counter()
    proc = subprocess.Popen([str(binary)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        # Settled = the WebView content process exists and the app's CPU is quiet for a second.
        settled = None
        last = None
        while time.perf_counter() - t0 < 30:
            time.sleep(0.25)
            cpu = cpu_seconds(proc.pid)
            helpers = webkit_helpers_since(start_epoch)
            if cpu is not None and last is not None and helpers and cpu - last < 0.02:
                settled = time.perf_counter() - t0
                break
            last = cpu
        if settled is None:
            raise SystemExit("The app did not settle within 30 seconds.")
        time.sleep(args.settle)
        pids = [proc.pid] + webkit_helpers_since(start_epoch)
        own = footprint_mb(proc.pid)
        helpers = {pid: footprint_mb(pid) for pid in pids[1:]}
        a, ta = cpu_seconds(proc.pid), time.perf_counter()
        hs = {pid: cpu_seconds(pid) for pid in pids[1:]}
        time.sleep(10)
        b, tb = cpu_seconds(proc.pid), time.perf_counter()
        hs2 = {pid: cpu_seconds(pid) for pid in pids[1:]}
        cpu_total = (b - a) + sum((hs2[p] or 0) - (hs[p] or 0) for p in hs)
        out = {
            "machine": machine(),
            "cold_start_s": round(settled, 2),
            "own_footprint_mb": None if own is None else round(own, 1),
            "webview_helpers_mb": {str(p): None if v is None else round(v, 1) for p, v in helpers.items()},
            "idle_total_mb": round((own or 0) + sum(v or 0 for v in helpers.values()), 1),
            "idle_cpu_percent": round(100 * cpu_total / (tb - ta), 2),
            "bundle_mb": round(dir_size(bundle) / 2**20, 1),
        }
        # Warm start: quit and start again with files already cached.
        proc.terminate()
        proc.wait(10)
        time.sleep(2)
        start_epoch = time.time()
        t1 = time.perf_counter()
        proc = subprocess.Popen([str(binary)], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        last = None
        warm = None
        while time.perf_counter() - t1 < 30:
            time.sleep(0.25)
            cpu = cpu_seconds(proc.pid)
            if cpu is not None and last is not None and webkit_helpers_since(start_epoch) and cpu - last < 0.02:
                warm = time.perf_counter() - t1
                break
            last = cpu
        out["warm_start_s"] = None if warm is None else round(warm, 2)
    finally:
        proc.terminate()
        try:
            proc.wait(10)
        except Exception:
            proc.kill()
    failures = []
    if out["cold_start_s"] > BUDGETS["cold_start_s"]:
        failures.append("cold_start_s")
    if out["idle_total_mb"] > BUDGETS["idle_total_mb"]:
        failures.append("idle_total_mb")
    if out["idle_cpu_percent"] > BUDGETS["idle_cpu_percent"]:
        failures.append("idle_cpu_percent")
    if out["bundle_mb"] > BUDGETS["app_size_mb"]:
        failures.append("app_size_mb")
    return out, failures


def dir_size(path):
    path = Path(path)
    if path.is_file():
        return path.stat().st_size
    return sum(f.stat().st_size for f in path.rglob("*") if f.is_file() and not f.is_symlink())


def size(args):
    out = {str(p): round(dir_size(p) / 2**20, 1) for p in args.path}
    return {"size_mb": out}, []


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = parser.add_subparsers(dest="cmd", required=True)
    c = sub.add_parser("cli")
    c.add_argument("--binary", required=True)
    c.add_argument("--images", type=int, default=16)
    c.add_argument("--size", type=int, default=3000)
    c.add_argument("--runs", type=int, default=10)
    a = sub.add_parser("app")
    a.add_argument("--app", required=True)
    a.add_argument("--settle", type=float, default=15)
    s = sub.add_parser("size")
    s.add_argument("--path", action="append", required=True, type=Path)
    sub.add_parser("budgets")
    args = parser.parse_args()
    if args.cmd == "budgets":
        print(json.dumps(BUDGETS, indent=2))
        return
    result, failures = {"cli": cli, "app": app, "size": size}[args.cmd](args)
    result["budget_failures"] = failures
    print(json.dumps(result, indent=2))
    sys.exit(1 if failures else 0)


main()
