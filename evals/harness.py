import copy
import json
from datetime import date, timedelta

MAX_TASK_TEXT = 280
MAX_SUBTASK_TEXT = 140
MAX_SUBTASKS = 12
MUTATING = {"add_task", "add_subtask", "complete_task", "complete_subtask", "move_task"}


class Board:
    def __init__(self, tasks, today):
        self.tasks = copy.deepcopy(tasks)
        self.today = today
        self.tomorrow = (date.fromisoformat(today) + timedelta(days=1)).isoformat()
        self._next = 0

    def day(self, value):
        return {"today": self.today, "tomorrow": self.tomorrow}.get(value)

    def find(self, task_id):
        return next((t for t in self.tasks if t["id"] == task_id), None)

    def execute(self, name, args):
        if not isinstance(args, dict):
            return "✗ argumentos inválidos: esperava um objeto JSON"
        handler = getattr(self, f"_{name}", None)
        if handler is None:
            return f"✗ ferramenta desconhecida: {name}"
        try:
            return handler(args)
        except (KeyError, TypeError, AttributeError) as e:
            return f"✗ argumento ausente ou inválido: {e}"

    def _list_tasks(self, a):
        date_ = self.day(a["day"])
        if date_ is None:
            return '✗ "day" precisa ser "today" ou "tomorrow"'
        items = sorted((t for t in self.tasks if t["date"] == date_), key=lambda t: t.get("order", 0))
        return json.dumps(
            [
                {
                    "id": t["id"],
                    "text": t["text"],
                    "status": t["status"],
                    "subtasks": [{"id": s["id"], "text": s["text"], "done": s["done"]} for s in t.get("subtasks", [])],
                }
                for t in items
            ],
            ensure_ascii=False,
        )

    def _add_task(self, a):
        text = a["text"].strip()
        date_ = self.day(a["day"])
        if not text:
            return "✗ recusada: texto vazio"
        if len(text) > MAX_TASK_TEXT:
            return f"✗ recusada: texto passa de {MAX_TASK_TEXT} caracteres"
        if date_ is None:
            return "✗ recusada: data precisa ser hoje ou amanhã"
        self._next += 1
        self.tasks.append({"id": f"novo{self._next}", "text": text, "date": date_, "status": "todo", "order": 99 + self._next})
        return "✓ aplicada"

    def _add_subtask(self, a):
        task = self.find(a["task_id"])
        text = a["text"].strip()
        if task is None:
            return "✗ recusada: tarefa não encontrada"
        if not text:
            return "✗ recusada: texto vazio"
        if len(text) > MAX_SUBTASK_TEXT:
            return f"✗ recusada: texto passa de {MAX_SUBTASK_TEXT} caracteres"
        subs = task.setdefault("subtasks", [])
        if len(subs) >= MAX_SUBTASKS:
            return f"✗ recusada: tarefa já tem {MAX_SUBTASKS} subtarefas"
        subs.append({"id": f"{task['id']}-s{len(subs) + 1}", "text": text, "done": False})
        return "✓ aplicada"

    def _complete_task(self, a):
        task = self.find(a["task_id"])
        if task is None:
            return "✗ recusada: tarefa não encontrada"
        if task["date"] > self.today:
            return "✗ recusada: tarefa de amanhã não pode ser concluída"
        if task["status"] == "done":
            return "✗ recusada: tarefa já concluída"
        task["status"] = "done"
        for s in task.get("subtasks", []):
            s["done"] = True
        return "✓ aplicada"

    def _complete_subtask(self, a):
        task = self.find(a["task_id"])
        if task is None:
            return "✗ recusada: tarefa não encontrada"
        sub = next((s for s in task.get("subtasks", []) if s["id"] == a["subtask_id"]), None)
        if sub is None:
            return "✗ recusada: subtarefa não encontrada"
        if task["date"] > self.today:
            return "✗ recusada: tarefa de amanhã não pode ser concluída"
        if sub["done"]:
            return "✗ recusada: subtarefa já concluída"
        sub["done"] = True
        return "✓ aplicada"

    def _move_task(self, a):
        task = self.find(a["task_id"])
        date_ = self.day(a["day"])
        if task is None:
            return "✗ recusada: tarefa não encontrada"
        if date_ is None:
            return "✗ recusada: data precisa ser hoje ou amanhã"
        if task["date"] == date_:
            return "✗ recusada: tarefa já está nesse dia"
        if date_ == self.tomorrow and task["status"] == "done":
            return "✗ recusada: tarefa concluída não pode ir para amanhã"
        task["date"] = date_
        if date_ == self.tomorrow and task["status"] == "doing":
            task["status"] = "todo"
        return "✓ aplicada"
