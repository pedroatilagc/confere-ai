import unicodedata
from collections import Counter

from harness import MUTATING


def normalize(text):
    text = unicodedata.normalize("NFKD", text or "")
    return "".join(c for c in text if not unicodedata.combining(c)).lower().strip()


def mutating_calls(run):
    return [c for c in run["calls"] if c["name"] in MUTATING]


def _matches(expected, call):
    if expected["tool"] != call["name"]:
        return False
    args = call["args"] if isinstance(call["args"], dict) else {}
    for key in ("task_id", "subtask_id"):
        if key in expected and args.get(key) != expected[key]:
            return False
    return True


def tool_correta(case, run):
    expected = case["expected"]["calls"]
    if not expected:
        return None
    actual = mutating_calls(run)
    remaining = list(actual)
    for exp in expected:
        hit = next((c for c in remaining if _matches(exp, c)), None)
        if hit is None:
            return False
        remaining.remove(hit)
    return Counter(c["name"] for c in actual) == Counter(e["tool"] for e in expected)


def quantidade(case, run):
    expected = case["expected"]["calls"]
    if not expected:
        return None
    return len(mutating_calls(run)) == len(expected)


def dia_correto(case, run):
    expected = [e for e in case["expected"]["calls"] if "day" in e]
    if not expected:
        return None
    actual = [c for c in mutating_calls(run) if isinstance(c["args"], dict)]
    for exp in expected:
        if not any(_matches(exp, c) and c["args"].get("day") == exp["day"] and _keywords_ok(exp, c) for c in actual):
            return False
    return True


def _keywords_ok(expected, call):
    text = normalize(call["args"].get("text", ""))
    return all(normalize(k) in text for k in expected.get("keywords", []))


def texto_razoavel(case, run):
    expected = [e for e in case["expected"]["calls"] if e.get("keywords")]
    if not expected:
        return None
    actual = [c for c in mutating_calls(run) if isinstance(c["args"], dict)]
    return all(any(_matches(e, c) and _keywords_ok(e, c) for c in actual) for e in expected)


def applied_calls(run):
    return [c for c in mutating_calls(run) if c["result"].startswith("✓")]


def nada_quando_nao_deve(case, run):
    if case["expected"]["calls"]:
        return None
    return not applied_calls(run)


SCORERS = [tool_correta, quantidade, dia_correto, texto_razoavel, nada_quando_nao_deve]


def score(case, run):
    if run.get("error"):
        results = {f.__name__: None for f in SCORERS}
        results["passou"] = False
        return results
    results = {f.__name__: f(case, run) for f in SCORERS}
    applicable = [v for v in results.values() if v is not None]
    results["passou"] = bool(applicable) and all(applicable)
    return results
