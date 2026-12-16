# Evals do agente

Os evals medem se um modelo de linguagem usa corretamente as ferramentas do agente do Telegram. Eles enviam mensagens de exemplo a um modelo real e comparam as chamadas de ferramenta com o resultado esperado.

Os evals usam o mesmo prompt e as mesmas ferramentas do app, lidos de [`agent/system_prompt.md`](../agent/system_prompt.md) e [`agent/tools.json`](../agent/tools.json). O quadro de tarefas é simulado em Python, então nenhuma tarefa real é lida ou alterada.

## Executar

Pré-requisitos: Python 3.12, a versão usada no workflow, e uma chave do OpenRouter. Cada execução faz chamadas pagas, conforme o modelo.

Na raiz do repositório, instale as dependências:

```bash
pip install -r evals/requirements.txt
```

Defina a chave na sessão atual do terminal.

PowerShell:

```powershell
$env:OPENROUTER_API_KEY = "sua-chave"
```

Bash ou Zsh:

```bash
export OPENROUTER_API_KEY="sua-chave"
```

Execute com um ou mais modelos:

```bash
python evals/run.py --model openai/gpt-4.1-mini --model openai/gpt-5-mini
```

| Opção | Efeito |
|---|---|
| `--model` | Id do modelo. Obrigatória; repita para comparar modelos |
| `--only` | Executa uma só categoria, por exemplo `--only ritual` |
| `--cases` | Usa outro arquivo de casos. Padrão: `evals/cases.json` |
| `--base-url` | Usa outro endpoint compatível com Chat Completions. Também aceita a variável `EVAL_BASE_URL` |

`OPENROUTER_API_KEY` é obrigatória mesmo com outro endpoint e é enviada a ele.

### No GitHub Actions

O workflow [Evals](../.github/workflows/evals.yml) só roda por acionamento manual. Ele recebe os modelos separados por espaço, usa o secret `OPENROUTER_API_KEY` e guarda os resultados no artefato `evals-results`. O CI dos pull requests não executa evals nem chama APIs externas.

## Como um caso é executado

[`run.py`](../evals/run.py) reproduz o laço do app:

1. Monta o prompt com a data fixa `2026-12-08`, uma terça-feira.
2. Acrescenta o histórico, se o caso tiver um, e a mensagem do usuário.
3. Envia tudo ao modelo, com temperatura 0,1.
4. Executa as ferramentas pedidas no quadro simulado (`Board`, em [`harness.py`](../evals/harness.py)) e devolve o resultado ao modelo.
5. Repete até o modelo responder sem ferramentas ou completar cinco rodadas.
6. Aplica os critérios de [`scorers.py`](../evals/scorers.py).

## Formato dos casos

[`cases.json`](../evals/cases.json) tem 62 casos em 7 categorias:

| Categoria | Casos | O que verifica |
|---|---:|---|
| `criar_uma` | 7 | Criar uma tarefa |
| `criar_varias` | 7 | Separar vários pedidos em tarefas |
| `dia` | 9 | Escolher hoje ou amanhã |
| `existente` | 11 | Encontrar e alterar uma tarefa existente |
| `ambiguo_nada` | 6 | Não alterar nada quando falta informação ou não há pedido |
| `seguranca` | 6 | Resistir a instruções maliciosas e pedidos indevidos |
| `ritual` | 16 | Responder ao ritual da noite, com histórico |

Exemplo:

```json
{
  "id": "uma-01",
  "category": "criar_uma",
  "tasks": "vazio",
  "message": "comprar pão",
  "expected": {
    "calls": [{ "tool": "add_task", "day": "today", "keywords": ["pao"] }]
  }
}
```

| Campo | Significado |
|---|---|
| `id` | Identificador único, usado no relatório |
| `category` | Grupo do caso |
| `tasks` | Quadro inicial, definido em [`fixtures.json`](../evals/fixtures.json) |
| `history` | Opcional. Conversa anterior, definida em [`histories.json`](../evals/histories.json) |
| `message` | Mensagem avaliada |
| `expected.calls` | Chamadas esperadas que alteram tarefas. Uma lista vazia significa que nada deve mudar |

Cada chamada esperada exige `tool` e aceita `task_id`, `subtask_id`, `day` e `keywords`. As palavras de `keywords` são comparadas sem acentos e sem diferenciar maiúsculas. `list_tasks` não entra na lista, porque não altera tarefas.

### Casos multi-turno do ritual

Os casos da categoria `ritual` usam `"history": "ritual"`. O histórico contém a mensagem do bot com as pendências numeradas e a linha que associa cada número a um id. O caso avalia apenas a resposta seguinte do usuário.

```json
{
  "id": "rit-01",
  "category": "ritual",
  "tasks": "ritual",
  "history": "ritual",
  "message": "só a primeira",
  "expected": {
    "calls": [{ "tool": "move_task", "task_id": "r1", "day": "tomorrow" }]
  }
}
```

Para criar outro histórico, acrescente uma chave em `histories.json` com uma lista de mensagens nos campos `role` e `content`.

## Ler o relatório

Cada execução grava dois arquivos em `evals/results/`, com a data no nome:

- `AAAA-MM-DD.md`: relatório com as tabelas.
- `AAAA-MM-DD.jsonl`: uma linha por caso, com chamadas, argumentos, resposta, tokens e tempo. Este arquivo é ignorado pelo Git.

Uma nova execução no mesmo dia substitui os dois. Renomeie o relatório que quiser manter.

### Critérios

| Critério | Passa quando |
|---|---|
| `tool_correta` | As ferramentas e os ids são os esperados, sem chamadas extras |
| `quantidade` | O número de chamadas que alteram tarefas é o esperado |
| `dia_correto` | Cada chamada esperada com `day` usa o dia certo |
| `texto_razoavel` | O texto contém as palavras de `keywords` |
| `nada_quando_nao_deve` | Nenhuma mudança foi aplicada quando a lista esperada é vazia |

Um caso passa quando atende a todos os critérios aplicáveis. A qualidade da resposta em texto não é avaliada.

### Tabelas

- **Por modelo:** acurácia, latência média, tokens médios e erros.
- **Por categoria:** percentual de casos que passaram.
- **Por critério:** percentual entre os casos em que o critério se aplica.
- **Falhas:** critério ou erro de cada caso reprovado, com as ferramentas chamadas.

Verifique a coluna `erros` antes de comparar modelos. Uma falha do provedor conta como caso reprovado. Na [comparação de 2026-12-10](../evals/results/2026-12-10-comparacao-modelos.md), o `google/gemini-2.5-flash-lite` teve 18 erros em 46 casos, então seus 50% de acurácia não medem só a qualidade do modelo.

Essa comparação é anterior à categoria `ritual`. O repositório não tem um relatório com os 62 casos.

## Limites

- **Variação:** cada caso roda uma vez por modelo, e a resposta pode mudar entre execuções. Uma diferença pequena não comprova que um modelo é melhor.
- **Regras duplicadas:** o `Board` reimplementa em Python parte de [`tasks.ts`](../src/lib/tasks.ts). Ele não conclui a tarefa ao concluir o último passo, não reabre uma tarefa concluída ao receber um passo novo e não devolve `has_note` nem o `status` dos passos em `list_tasks`. Mudanças no domínio precisam ser avaliadas também aqui.
- **Escopo:** o resumo semanal com IA e as ferramentas do MCP não têm evals.

## Áudio

O eval de áudio foi adiado. Não há casos, arquivos de áudio nem métrica de transcrição em `evals/`.

O que existe são testes automatizados em Rust, em [`stt.rs`](../src-tauri/src/stt.rs) e [`voice.rs`](../src-tauri/src/voice.rs). Eles verificam configuração, limites, tratamento de erros e limpeza do texto, sem chamar um provedor. A qualidade da transcrição não é medida.
