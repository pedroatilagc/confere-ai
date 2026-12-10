import pandas as pd

from scorers import SCORERS

CRITERIA = [f.__name__ for f in SCORERS]


def percent(series):
    valid = series.dropna()
    return f"{100 * valid.astype(bool).mean():.0f}%" if len(valid) else "—"


def build_report(rows, stamp):
    df = pd.DataFrame(rows)
    df["tokens"] = df["tokens_in"] + df["tokens_out"]
    lines = [f"# Evals do agente: {stamp}", "", f"{df['id'].nunique()} casos, {df['model'].nunique()} modelo(s).", ""]

    by_model = df.groupby("model").agg(
        acuracia=("passou", percent),
        latencia_media_s=("latency_ms", lambda s: round(s.mean() / 1000, 2)),
        tokens_medios=("tokens", lambda s: round(s.mean())),
        erros=("error", lambda s: int(s.notna().sum())),
    )
    lines += ["## Por modelo", "", by_model.to_markdown(), ""]

    by_category = df.pivot_table(index="category", columns="model", values="passou", aggfunc=percent)
    lines += ["## Por categoria", "", by_category.to_markdown(), ""]

    by_criterion = pd.DataFrame({c: df.groupby("model")[c].agg(percent) for c in CRITERIA}).T
    lines += ["## Por critério", "", "`—` quando o critério não se aplica a nenhum caso.", "", by_criterion.to_markdown(), ""]

    failed = df[~df["passou"]]
    lines += ["## Falhas", ""]
    if failed.empty:
        lines += ["Nenhuma.", ""]
    else:
        table = pd.DataFrame({
            "modelo": failed["model"],
            "caso": failed["id"],
            "criterios": failed.apply(lambda r: ", ".join(c for c in CRITERIA if pd.notna(r[c]) and not r[c]) or (r["error"] or "—"), axis=1),
            "tools": failed["calls"].apply(lambda calls: ", ".join(c["name"] for c in calls) or "nenhuma"),
        })
        lines += [table.to_markdown(index=False), ""]
    return "\n".join(lines)


def write_report(rows, path, stamp):
    path.write_text(build_report(rows, stamp), encoding="utf-8")
