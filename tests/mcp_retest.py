"""Exercise the Observer bridge over stdio. Planning is read only by default."""
import argparse
import json
from pathlib import Path
import subprocess
import sys


def run(args):
    server = Path(__file__).resolve().parents[1] / "observer_optimize.py"
    command = [sys.executable, "-B", server, "--project", args.project]
    if args.compiler:
        command.extend(["--compiler", args.compiler])
    if args.approve_plan:
        command.append("--allow-capture")
    with subprocess.Popen(command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        serial = 0

        def request(method, params, notify=False):
            nonlocal serial
            serial += 1
            msg = dict(jsonrpc="2.0", method=method, params=params)
            if not notify:
                msg["id"] = serial
            process.stdin.write(json.dumps(msg) + "\n")
            process.stdin.flush()
            if notify:
                return
            response = json.loads(process.stdout.readline())
            if response["id"] != serial or "error" in response:
                raise ValueError(response)
            return response["result"]

        def call(name, **arguments):
            result = request("tools/call", dict(name=name, arguments=arguments))
            if result["isError"]:
                raise ValueError(result["content"][0]["text"])
            return result["structuredContent"]

        request("initialize", dict(protocolVersion="2025-03-26", capabilities={},
                                   clientInfo=dict(name="retest-smoke", version="1")))
        request("notifications/initialized", {}, notify=True)
        names = {t["name"] for t in request("tools/list", {})["tools"]}
        if "observer_retest" not in names or ("observer_enqueue" in names) != bool(args.approve_plan):
            raise ValueError("Observer bridge tool list does not match capture permissions")
        if args.job:
            status = call("observer_status", job=args.job)
            return call("observer_compare", job=args.job) if status["phase"] == "complete" else status
        values = dict(study=args.study)
        if args.view is not None:
            values.update(view=args.view, tick=args.tick)
        plan = call("observer_retest", **values)
        if (plan["passes"] != 18 or len(plan["views"]) != 1 or len(plan["items"]) != 3
                or "packets" in plan or "lines" in plan):
            raise ValueError("Unexpected replay plan")
        if not args.approve_plan:
            return plan
        if args.approve_plan != plan["plan_sha256"]:
            raise ValueError("Approved plan differs. Inspect the updated plan first.")
        return call("observer_enqueue", plan_sha256=args.approve_plan, approve=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--project", type=Path, required=True)
    parser.add_argument("--compiler", type=Path)
    source = parser.add_mutually_exclusive_group(required=True)
    source.add_argument("--study", choices=("kite75", "willow76"))
    source.add_argument("--job", help="Check status once and return the comparison when complete")
    parser.add_argument("--view", choices=("front", "side", "detail", "top"))
    parser.add_argument("--tick", type=int)
    parser.add_argument("--approve-plan", help="Explicitly approve this SHA-256 and deploy to the preview lab")
    args = parser.parse_args()
    if (args.view is None) != (args.tick is None) or (args.job and (args.approve_plan or args.view)):
        parser.error("Choose view and tick together with --study. --job is read-only.")
    print(json.dumps(run(args), indent=2, ensure_ascii=False, allow_nan=False))
