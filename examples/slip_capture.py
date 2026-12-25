"""Capture the 15 variants, four reference environments and the 0.32 and 0.33 controls."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

BATCHES = [
    ["sraidf", "sgapf"], ["scrossf", "sblinkf"], ["sgrazef", "scalf"],
    ["sref1", "sref2"], ["sref", "braidf"], ["sraidr", "sraido"],
    ["sgapr", "sgapo"], ["scrossr", "scrosso"], ["sblinkr", "sblinko"],
    ["sgrazer", "sgrazeo"], ["ehuntf", "sraidf"],
]
ROOT = Path(__file__).resolve().parents[1]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("bounds",type=Path,help="original 0.33 braidf-1.21.8.zip")
    p.add_argument("output",type=Path,help="directory for paths to the raw Observer studies")
    p.add_argument("--groups",nargs="+",type=int,choices=range(len(BATCHES)),default=range(len(BATCHES)))
    p.add_argument("--angles", action="store_true", help="also capture p0 from the side and above")
    p.add_argument("--evade",type=Path,help="original 0.32 ehuntf ZIP")
    a=p.parse_args()
    a.output.mkdir(exist_ok=True, parents=True)
    original = a.output/"braidf-1.21.8.zip"
    if original.resolve() != a.bounds.resolve():
        import shutil
        shutil.copy2(a.bounds, original)
    if a.evade and a.evade.resolve()!=(a.output/"ehuntf-1.21.8.zip").resolve():
        import shutil
        shutil.copy2(a.evade,a.output/"ehuntf-1.21.8.zip")
    jobs=[(n,f"p{n}","front") for n in a.groups]
    if a.angles:
        jobs.append((0,"angles","side,top"))
    for n, tag, views in jobs:
        pair = [a.output/f"{k}-1.21.8.zip" if k in ("ehuntf","braidf") else ROOT/f"dist/slip/{k}-1.21.8.zip" for k in BATCHES[n]]
        print(tag, *BATCHES[n],flush=True)
        raw = subprocess.check_output([sys.executable, ROOT.parent/"mc.py","server","lab","profile",*pair,
            "--views",views,"--aim","1","--ticks","0,5,9,11,12,13,14,15,16,17,18,19,20,22,25,29,30,34,39,44,50,60,96,150",
            "--tail","100","--runs","1"])
        summary=json.loads(raw)
        (a.output/f"{tag}.txt").write_text(str(Path(summary["archive"]).parent)+"\n")

if __name__=="__main__":
    main()
