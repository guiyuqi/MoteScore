"""Capture the 15 variants, four reference environments and the 0.32 control."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

BATCHES = [["braidf","bwallf"],["bturnf","bseekf"],["bsealf","bcalf"],["bref1","bref2"],["bref","ehuntf"],["braidr","braido"],["bwallr","bwallo"],["bturnr","bturno"],["bseekr","bseeko"],["bsealr","bsealo"]]
ROOT = Path(__file__).resolve().parents[1]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("evade",type=Path,help="original 0.32 ehuntf-1.21.8.zip")
    p.add_argument("output",type=Path,help="directory for paths to the raw Observer studies")
    p.add_argument("--groups",nargs="+",type=int,choices=range(10),default=range(10))
    p.add_argument("--angles", action="store_true", help="also capture p0 from the side and above")
    a = p.parse_args()
    a.output.mkdir(exist_ok=True, parents=True)
    original = a.output/"ehuntf-1.21.8.zip"
    if original.resolve() != a.evade.resolve():
        import shutil
        shutil.copy2(a.evade, original)
    jobs=[(n,f"p{n}","front") for n in a.groups]
    if a.angles:
        jobs.append((0,"angles","side,top"))
    for n, tag, views in jobs:
        pair = [a.evade if k=="ehuntf" else ROOT/f"dist/bounds/{k}-1.21.8.zip" for k in BATCHES[n]]
        print(tag, *BATCHES[n],flush=True)
        raw = subprocess.check_output([sys.executable, ROOT.parent/"mc.py","server","lab","profile",*pair,
            "--views",views,"--aim","1","--ticks","0,5,9,11,12,13,14,15,16,17,18,20,22,25,29,30,34,39,44,50,60,96,125,150",
            "--tail","100","--runs","1"])
        summary=json.loads(raw)
        (a.output/f"{tag}.txt").write_text(str(Path(summary["archive"]).parent)+"\n")

if __name__=="__main__":
    main()
