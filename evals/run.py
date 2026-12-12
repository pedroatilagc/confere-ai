import argparse
import json
import os
import sys
import time
from datetime import date
from pathlib import Path

import httpx

from harness import Board
from report import write_report
from scorers import score

ROOT = Path(__file__).resolve().parent
AGENT = ROOT.parent / "agent"
MAX_ROUNDS = 5
TEMPERATURE = 0.1
TODAY = "2026-12-08"
WEEKDAYS = ["segunda-feira", "terça-feira", "quarta-feira", "quinta-feira", "sexta-feira", "sábado", "domingo"]


def system_prompt(today):
    template = (AGENT / "system_prompt.md").read_text(encoding="utf-8")
    weekday = WEEKDAYS[date.fromisoformat(today).weekday()]
    return template.replace("{{today}}", today).replace("{{weekday}}", weekday)


def load_cases(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


class Client:
    def __init__(self, base_url, api_key):
        self.http = httpx.Client(
            base_url=base_url.rstrip("/"),
            headers={"Authorization": f"Bearer {api_key}"},
            timeout=60,
        )

    def chat(self, model, messages, tools):
        body = {"model": model, "messages": messages, "tools": tools, "temperature": TEMPERATURE}
        for attempt in range(3):
            resp = self.http.post("/chat/completions", json=body)
            if resp.status_code == 429 or resp.status_code >= 500:
                time.sleep(min(int(resp.headers.get("retry-after", 2**attempt)), 10))
                continue
            if resp.status_code >= 400:
                raise RuntimeError(f"HTTP {resp.status_code}")
            data = resp.json()
            if not data.get("choices"):
                raise RuntimeError("resposta sem choices")
            return data["choices"][0]["message"], data.get("usage") or {}
        raise RuntimeError(f"HTTP {resp.status_code} após 3 tentativas")


def run_case(client, model, case, fixtures, histories, tools):
    board = Board(fixtures[case["tasks"]], TODAY)
    messages = [
        {"role": "system", "content": system_prompt(TODAY)},
        *histories.get(case.get("history"), []),
        {"role": "user", "content": case["message"]},
    ]
    out = {"model": model, "id": case["id"], "category": case["category"], "calls": [], "text": "",
           "rounds": 0, "tokens_in": 0, "tokens_out": 0, "error": None, "exhausted": False}
    started = time.perf_counter()
    try:
        while out["rounds"] < MAX_ROUNDS:
            out["rounds"] += 1
            message, usage = client.chat(model, messages, tools)
            out["tokens_in"] += usage.get("prompt_tokens", 0)
            out["tokens_out"] += usage.get("completion_tokens", 0)
            calls = message.get("tool_calls") or []
            if not calls:
                out["text"] = message.get("content") or ""
                break
            messages.append({"role": "assistant", "content": message.get("content"), "tool_calls": calls})
            for call in calls:
                name = call["function"]["name"]
                try:
                    args = json.loads(call["function"].get("arguments") or "{}")
                except json.JSONDecodeError:
                    args = call["function"].get("arguments")
                result = board.execute(name, args)
                out["calls"].append({"name": name, "args": args, "result": result})
                messages.append({"role": "tool", "tool_call_id": call["id"], "content": result})
        else:
            out["exhausted"] = True
    except (httpx.HTTPError, RuntimeError, KeyError, ValueError) as e:
        out["error"] = type(e).__name__ if isinstance(e, httpx.HTTPError) else str(e)
    out["latency_ms"] = round((time.perf_counter() - started) * 1000)
    out.update(score(case, out))
    return out


def main():
    parser = argparse.ArgumentParser(description="Evals do agente do ConfereAí")
    parser.add_argument("--model", action="append", required=True, help="id do modelo no OpenRouter; repita para comparar")
    parser.add_argument("--cases", default=str(ROOT / "cases.json"))
    parser.add_argument("--only", help="roda só os casos desta categoria")
    parser.add_argument("--base-url", default=os.environ.get("EVAL_BASE_URL", "https://openrouter.ai/api/v1"))
    args = parser.parse_args()

    api_key = os.environ.get("OPENROUTER_API_KEY")
    if not api_key:
        sys.exit("Defina a variável de ambiente OPENROUTER_API_KEY.")

    cases = [c for c in load_cases(args.cases) if not args.only or c["category"] == args.only]
    fixtures = json.loads((ROOT / "fixtures.json").read_text(encoding="utf-8"))
    histories = json.loads((ROOT / "histories.json").read_text(encoding="utf-8"))
    tools = json.loads((AGENT / "tools.json").read_text(encoding="utf-8"))
    client = Client(args.base_url, api_key)

    results_dir = ROOT / "results"
    results_dir.mkdir(exist_ok=True)
    stamp = date.today().isoformat()
    raw_path = results_dir / f"{stamp}.jsonl"

    rows = []
    with open(raw_path, "w", encoding="utf-8") as raw:
        for model in args.model:
            for i, case in enumerate(cases, 1):
                row = run_case(client, model, case, fixtures, histories, tools)
                rows.append(row)
                raw.write(json.dumps(row, ensure_ascii=False) + "\n")
                mark = "ok " if row["passou"] else "ERR"
                print(f"[{model}] {i:>2}/{len(cases)} {mark} {case['id']}", flush=True)

    report_path = results_dir / f"{stamp}.md"
    write_report(rows, report_path, stamp)
    print(f"\nRelatório: {report_path}")


if __name__ == "__main__":
    main()
