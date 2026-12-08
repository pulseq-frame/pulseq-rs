"""Generate the pypulseq example sequences for one or more pypulseq versions.

Usage (from anywhere):

    python tests/seqs/pypulseq/generate/generate_examples.py 1.5.0.post2 1.4.2.post2

For each version this
  1. creates a virtual environment in `generate/venv-<version>` (via `uv` if
     available, else `venv` + `pip`) and installs `pypulseq==<version>`,
  2. downloads the example scripts from the matching git tag of
     https://github.com/imr-framework/pypulseq (since 1.4.2 they are no longer
     part of the PyPI package),
  3. runs `main(plot=False, write_seq=True, seq_filename=...)` of every
     `examples/scripts/write_*.py` and writes the result to
     `tests/seqs/pypulseq/<version>/`.

Scripts that fail are reported and skipped, the others are still written.
Older versions (<= 1.5.0.post1) were generated with `generate.py`.
"""

import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

GENERATE_DIR = Path(__file__).resolve().parent
OUTPUT_ROOT = GENERATE_DIR.parent
REPO_URL = "https://github.com/imr-framework/pypulseq"

# Keep the file names of the older versions for the same examples.
RENAME = {
    "radial_gre": "gre_radial",
    "2Dt1_mprage": "2d_t1_mprage",
    "3Dt1_mprage": "3d_t1_mprage",
}

RUNNER = """
import importlib.util, sys
spec = importlib.util.spec_from_file_location("example", sys.argv[1])
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
module.main(plot=False, write_seq=True, seq_filename=sys.argv[2])
"""


def run(*args, **kwargs):
    subprocess.run([str(a) for a in args], check=True, **kwargs)


def make_venv(version: str) -> Path:
    venv_dir = GENERATE_DIR / f"venv-{version}"
    bin_dir = "Scripts" if os.name == "nt" else "bin"
    python = venv_dir / bin_dir / ("python.exe" if os.name == "nt" else "python")
    if not python.exists():
        if shutil.which("uv"):
            run("uv", "venv", "--quiet", venv_dir)
            run("uv", "pip", "install", "--quiet", "--python", python, f"pypulseq=={version}")
        else:
            run(sys.executable, "-m", "venv", venv_dir)
            run(python, "-m", "pip", "install", "--quiet", f"pypulseq=={version}")
    return python


def fetch_examples(version: str, workdir: Path) -> Path:
    checkout = workdir / "pypulseq"
    run("git", "-c", "advice.detachedHead=false", "clone", "--quiet", "--depth", "1", "--branch", f"v{version}", REPO_URL, checkout)
    return checkout / "examples" / "scripts"


def generate(version: str) -> list[str]:
    python = make_venv(version)
    out_dir = OUTPUT_ROOT / version
    out_dir.mkdir(exist_ok=True)
    failed = []

    with tempfile.TemporaryDirectory() as tmp:
        scripts = sorted(fetch_examples(version, Path(tmp)).glob("write_*.py"))
        for script in scripts:
            name = script.stem.removeprefix("write_")
            target = out_dir / f"{RENAME.get(name, name)}.seq"
            print(f"[{version}] {script.name} -> {target.relative_to(OUTPUT_ROOT)}")
            result = subprocess.run(
                [str(python), "-c", RUNNER, str(script), str(target)],
                cwd=tmp,  # some scripts write extra files into the cwd
                env={**os.environ, "MPLBACKEND": "Agg"},
                capture_output=True,
                text=True,
            )
            if result.returncode != 0:
                target.unlink(missing_ok=True)
                last_line = (result.stderr.strip().splitlines() or ["?"])[-1]
                print(f"  FAILED: {last_line}")
                failed.append(f"{version}/{script.name}: {last_line}")
    return failed


def main():
    versions = sys.argv[1:]
    if not versions:
        sys.exit(__doc__)
    failed = [f for version in versions for f in generate(version)]
    if failed:
        print("\nFailed scripts:\n  " + "\n  ".join(failed))


if __name__ == "__main__":
    main()
