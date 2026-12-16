---
status: aceita
date: 2026-12-13
---

# Não permitir que o MCP apague, edite textos ou leia notas

## Contexto e problema

Pelo MCP, um modelo de linguagem decide quais ferramentas chamar. Ele pode interpretar mal um pedido ou seguir uma instrução maliciosa escrita no texto de uma tarefa. O app não tem histórico para desfazer mudanças. Quais operações devem ficar disponíveis?

## Fatores de decisão

- Evitar perda de conteúdo sem recuperação.
- Limitar os dados enviados ao provedor do cliente MCP.
- Permitir o uso principal: dividir uma tarefa em passos e acompanhar a execução.

## Opções consideradas

- Ferramentas sem exclusão, edição de textos ou leitura de notas
- Todas as operações da interface
- Somente leitura

## Decisão

Opção escolhida: **ferramentas sem exclusão, edição de textos ou leitura de notas**, porque cobrem o uso principal e nenhuma delas destrói texto escrito pelo usuário.

O servidor oferece oito ferramentas: `list_tasks`, `get_daily_review`, `add_task`, `add_subtasks`, `set_task_status`, `set_subtask_status`, `move_task` e `carry_over`. De uma nota, o cliente só recebe `has_note`, que informa se ela existe.

### Consequências

- Positiva: um erro do modelo pode criar, mover ou mudar o status de tarefas, mas não apaga nem reescreve textos.
- Positiva: o conteúdo das notas não chega ao cliente MCP.
- Positiva: quem quiser mais restrição pode ligar o modo **Somente leitura**.
- Negativa: corrigir ou apagar uma tarefa criada pelo cliente MCP exige abrir o app.
- Negativa: o cliente não pode usar o contexto escrito nas notas.
- Negativa: mudanças de status e de dia também podem ser indesejadas, e precisam ser revertidas pelo usuário.

### Confirmação

O limite é aplicado em três pontos:

1. [`mcp.rs`](../../src-tauri/src/mcp.rs) só declara as oito ferramentas.
2. [`ipc_server.rs`](../../src-tauri/src/ipc_server.rs) recusa comandos fora de `ALLOWED_COMMANDS` e monta a resposta em `task_view`, sem o conteúdo da nota.
3. `AgentCommand`, em [`types.ts`](../../src/types.ts), não tem comandos de exclusão ou edição, e `applyCommands` recusa tipos desconhecidos.

## Prós e contras das opções

### Ferramentas sem exclusão, edição de textos ou leitura de notas

- Positivo, porque o limite vale mesmo se o modelo ignorar as instruções.
- Negativo, porque parte da organização continua manual.

### Todas as operações da interface

- Positivo, porque o cliente poderia corrigir os próprios erros.
- Negativo, porque uma chamada errada apagaria conteúdo sem possibilidade de desfazer.
- Negativo, porque as notas seriam enviadas ao provedor do cliente.

### Somente leitura

- Positivo, porque nenhuma tarefa poderia ser alterada.
- Negativo, porque impede criar passos e acompanhar a execução, o uso principal.

## Mais informações

- [ADR 0003: MCP por stdio e socket local](0003-mcp-via-socket-local.md)
