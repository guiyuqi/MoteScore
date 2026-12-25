"""Capture the 15 variants, four reference environments and the 0.31 control."""
import argparse
import json
from pathlib import Path
import subprocess
import sys

BATCHES = [["ehuntf","ewallf"],["edashf","eturnf"],["efeintf","ecalf"],["eref1","eref2"],["eref","craidf"],["ehuntr","ehunto"],["ewallr","ewallo"],["edashr","edasho"],["eturnr","eturno"],["efeintr","efeinto"]]
ROOT = Path(__file__).resolve().parents[1]


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("clash",type=Path,help="original 0.31 craidf-1.21.8.zip")
    p.add_argument("output",type=Path,help="directory for paths to the raw Observer studies")
    p.add_argument("--groups",nargs="+",type=int,choices=range(10),default=range(10))
    p.add_argument("--angles", action="store_true", help="also capture p0 from the side and above")
    a = p.parse_args()
    a.output.mkdir(exist_ok=True, parents=True)
    original = a.output/"craidf-1.21.8.zip"
    if original.resolve() != a.clash.resolve():
        import shutil
        shutil.copy2(a.clash, original)
    jobs=[(n,f"p{n}","front") for n in a.groups]
    if a.angles:
        jobs.append((0,"angles","side,top"))
    for n, tag, views in jobs:
        pair = [a.clash if k=="craidf" else ROOT/f"dist/evade/{k}-1.21.8.zip" for k in BATCHES[n]]
        print(tag, *BATCHES[n],flush=True)
        raw = subprocess.check_output([sys.executable, ROOT.parent/"mc.py","server","lab","profile",*pair,
            "--views",views,"--aim","1","--ticks","0,5,9,11,12,13,14,15,16,17,18,20,22,25,29,30,34,39,44,50,60,96,125,150",
            "--tail","100","--runs","1"])
        summary=json.loads(raw)
        (a.output/f"{tag}.txt").write_text(str(Path(summary["archive"]).parent)+"\n")

if __name__=="__main__":
    main()
