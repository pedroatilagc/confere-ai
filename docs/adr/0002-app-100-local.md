---
status: aceita
date: 2026-12-15
---

# Manter o app 100% local

## Contexto e problema

O ConfereAí guarda tarefas e notas pessoais. O bot do Telegram e o servidor MCP dependem do app aberto, o que exclui o uso com o computador desligado e o acesso por agentes que rodam na nuvem, como Claude Duet e Meta Muse. O projeto deve oferecer um componente de nuvem para cobrir esses casos?

Neste documento, "100% local" significa que o projeto não opera servidor e que os dados são guardados no computador do usuário. As integrações opcionais enviam dados aos serviços que o usuário configurar.

## Fatores de decisão

- Privacidade das tarefas e notas.
- Superfície de ataque.
- Custo e manutenção de infraestrutura.
- Disponibilidade com o computador desligado.

## Opções consideradas

- App 100% local
- MCP remoto por túnel, para agentes na nuvem
- Modo servidor no Railway, com caixa de entrada e espelho somente leitura

## Decisão

Opção escolhida: **app 100% local**, porque é a única que dispensa servidor, contas e autenticação remota, e mantém uma só cópia das tarefas.

### Consequências

- Positiva: não há conta, servidor do projeto nem sincronização para proteger.
- Positiva: as tarefas funcionam sem internet.
- Positiva: o projeto não tem custo de hospedagem.
- Negativa: o bot e o MCP só funcionam com o app aberto. Ele pode estar com a janela escondida.
- Negativa: agentes que rodam na nuvem não acessam as tarefas.
- Negativa: mensagens enviadas ao bot com o computador desligado só são processadas quando o app abre. O Telegram as guarda por até 24 horas; depois disso, elas se perdem.
- Negativa: não há sincronização entre computadores.

Quem precisar de nuvem pode criar um fork. A [licença MIT](../../LICENSE) permite.

### Confirmação

A [arquitetura](../arquitetura.md#contexto) lista todas as conexões externas. Uma mudança que inclua um servidor do projeto exige um novo ADR.

## Prós e contras das opções

### App 100% local

- Positivo, porque o usuário controla os arquivos e os serviços conectados.
- Negativo, porque a disponibilidade depende do computador ligado.

### MCP remoto por túnel

O app local ficaria acessível pela internet por meio de um túnel.

- Positivo, porque agentes na nuvem usariam as mesmas ferramentas.
- Negativo, porque expõe à internet um app que lê e altera tarefas, e passa a exigir autenticação.
- Negativo, porque ainda depende do computador ligado.

### Modo servidor no Railway

Um serviço hospedado receberia novas tarefas em uma caixa de entrada e manteria um espelho somente leitura.

- Positivo, porque aceitaria mensagens com o computador desligado.
- Negativo, porque guarda uma cópia das tarefas fora do computador.
- Negativo, porque exige hospedagem, autenticação e sincronização.

## Mais informações

- [Telegram Bot API: recebimento de mensagens](https://core.telegram.org/bots/api#getting-updates)
- [ADR 0003: MCP por stdio e socket local](0003-mcp-via-socket-local.md)
