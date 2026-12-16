import { describe, expect, it } from "vitest";
import type { JSONContent } from "@tiptap/react";
import type { Task } from "../types";
import { dayMarkdown, dayTitle, daysToExport, noteToMarkdown } from "./exportMd";

const p = (...content: JSONContent[]): JSONContent => ({ type: "paragraph", content });
const t = (text: string, highlight = false): JSONContent => ({
  type: "text",
  text,
  ...(highlight ? { marks: [{ type: "highlight" }] } : {}),
});
const item = (...content: JSONContent[]): JSONContent => ({ type: "listItem", content });
const doc = (...content: JSONContent[]): JSONContent => ({ type: "doc", content });

const task = (id: string, date: string, extra: Partial<Task> = {}): Task => ({
  id,
  text: id,
  date,
  status: "todo",
  order: 1,
  createdAt: "2026-12-14T12:00:00.000Z",
  ...extra,
});

describe("noteToMarkdown", () => {
  it("separa parágrafos por linha em branco", () => {
    expect(noteToMarkdown(doc(p(t("Primeira.")), p(t("Segunda."))))).toBe("Primeira.\n\nSegunda.");
  });

  it("transforma o grifo em ==texto==", () => {
    expect(noteToMarkdown(doc(p(t("Conferir. "), t("Não esquecer", true), t("."))))).toBe(
      "Conferir. ==Não esquecer==.",
    );
  });

  it("converte listas com marcadores, numeradas e aninhadas", () => {
    const note = doc(
      { type: "bulletList", content: [item(p(t("a")), { type: "orderedList", content: [item(p(t("um"))), item(p(t("dois")))] }), item(p(t("b")))] },
      { type: "orderedList", attrs: { start: 3 }, content: [item(p(t("três")))] },
    );
    expect(noteToMarkdown(note)).toBe("- a\n    1. um\n    2. dois\n- b\n\n3. três");
  });

  it("mantém a quebra de linha dentro do parágrafo", () => {
    expect(noteToMarkdown(doc(p(t("linha 1"), { type: "hardBreak" }, t("linha 2"))))).toBe("linha 1  \nlinha 2");
  });

  it("nota vazia não gera texto", () => {
    expect(noteToMarkdown(undefined)).toBe("");
    expect(noteToMarkdown(doc(p()))).toBe("");
    expect(noteToMarkdown(doc())).toBe("");
  });
});

describe("dayMarkdown", () => {
  const tasks: Task[] = [
    task("Revisar o PR do release-please", "2026-12-14", {
      status: "done",
      order: 1,
      note: {
        doc: doc(p(t("Conferir se o Cargo.lock sobe junto. "), t("Não esquecer o release-as", true), t("."))),
        text: "",
        updatedAt: "",
      },
    }),
    task("Engenharia que dá para ver", "2026-12-14", {
      status: "doing",
      order: 2,
      subtasks: [
        { id: "s2", text: "Workflow de CI", done: false, doing: true, order: 2 },
        { id: "s1", text: "Testes com Vitest", done: true, order: 1 },
      ],
    }),
    task("Outro dia", "2026-12-13"),
  ];

  it("monta frontmatter, título, tarefas, passos e notas", () => {
    expect(dayMarkdown(tasks, "2026-12-14")).toBe(
      [
        "---",
        "date: 2026-12-14",
        "done: 1",
        "total: 2",
        "---",
        "# Segunda, 14 de dezembro de 2026",
        "",
        "## Tarefas",
        "- [x] Revisar o PR do release-please",
        "- [ ] Engenharia que dá para ver (fazendo)",
        "    - [x] Testes com Vitest",
        "    - [ ] Workflow de CI (fazendo)",
        "",
        "## Notas",
        "### Revisar o PR do release-please",
        "Conferir se o Cargo.lock sobe junto. ==Não esquecer o release-as==.",
        "",
      ].join("\n"),
    );
  });

  it("sem notas, não cria a seção de notas", () => {
    expect(dayMarkdown(tasks, "2026-12-13")).not.toContain("## Notas");
  });

  it("título sem -feira e com maiúscula", () => {
    expect(dayTitle("2026-12-19")).toBe("Sábado, 19 de dezembro de 2026");
    expect(dayTitle("2026-12-16")).toBe("Quarta, 16 de dezembro de 2026");
  });
});

describe("daysToExport", () => {
  const today = "2026-12-15";
  const all = ["2026-12-07", "2026-12-08", "2026-12-10", "2026-12-12", "2026-12-14", "2026-12-15"].map((d) => task(d, d));

  it("primeira vez: dias com tarefas da última semana, sem hoje", () => {
    expect(daysToExport(all, today, null)).toEqual(["2026-12-08", "2026-12-10", "2026-12-12", "2026-12-14"]);
  });

  it("depois de dois dias fechado, recupera só o que falta", () => {
    expect(daysToExport(all, today, "2026-12-12")).toEqual(["2026-12-14"]);
  });

  it("dias sem tarefas não entram", () => {
    expect(daysToExport([task("a", "2026-12-15")], today, null)).toEqual([]);
  });

  it("nada a exportar quando ontem já foi", () => {
    expect(daysToExport(all, today, "2026-12-14")).toEqual([]);
  });
});
