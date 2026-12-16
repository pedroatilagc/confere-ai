---
status: aceita
date: 2026-12-15
---

# Expor o MCP por stdio e socket local

## Contexto e problema

Clientes MCP, como o Claude Code e o Claude Desktop, precisam ler e alterar tarefas enquanto o usuário acompanha a tela. O cliente inicia o servidor MCP como um processo separado, mas as regras e os dados estão no app aberto. Como ligar os dois sem abrir o acesso a outros usuários ou à rede?

## Fatores de decisão

- Acesso restrito ao usuário do sistema operacional.
- Um único processo gravando `tasks.json`.
- Configuração simples no cliente MCP.
- Mudanças visíveis na tela na mesma hora.

## Opções consideradas

- Adaptador stdio com socket local
- Servidor HTTP em localhost
- Adaptador stdio com acesso direto a `tasks.json`

## Decisão

Opção escolhida: **adaptador stdio com socket local**, porque o sistema operacional controla quem acessa o canal e o app continua sendo o único a gravar as tarefas.

- O cliente executa `confereai --mcp`, que fala MCP pela entrada e saída padrão ([`mcp.rs`](../../src-tauri/src/mcp.rs)).
- O adaptador repassa cada pedido ao app por um socket local ([`ipc.rs`](../../src-tauri/src/ipc.rs)).
- No Windows, o socket é um named pipe com permissão apenas para o SID do usuário atual.
- No macOS e no Linux, é um socket Unix com permissão `0600`, em uma pasta com permissão `0700`.
- O acesso vem desligado, e o socket só é aberto depois que o usuário o liga.

### Consequências

- Positiva: nenhuma porta de rede é aberta.
- Positiva: não há senha ou token local para criar, guardar e renovar.
- Positiva: as mudanças passam por `applyCommands` e aparecem na tela.
- Negativa: o app precisa estar aberto para responder.
- Negativa: qualquer programa executado pelo mesmo usuário pode usar o socket enquanto o acesso estiver ligado. Um programa assim já pode ler `tasks.json` diretamente.
- Negativa: cada família de sistema exige código próprio de endereço e permissão.
- Negativa: o caminho do socket Unix tem limite de 103 bytes. No macOS, nomes de usuário com mais de 26 caracteres ultrapassam o limite, e o MCP não conecta.

### Confirmação

Os testes em [`ipc.rs`](../../src-tauri/src/ipc.rs) verificam a permissão do named pipe, as permissões do socket Unix, a troca de um socket abandonado e o limite do caminho.

## Prós e contras das opções

### Adaptador stdio com socket local

- Positivo, porque stdio é o transporte usado por clientes MCP para servidores locais.
- Positivo, porque o controle de acesso é do sistema operacional.
- Negativo, porque acrescenta um processo entre o cliente e o app.

### Servidor HTTP em localhost

- Positivo, porque dispensa o adaptador nos clientes que aceitam HTTP.
- Negativo, porque uma porta local é alcançável por outros usuários do mesmo computador.
- Negativo, porque páginas abertas no navegador podem tentar acessá-la, o que exige validação de origem e autenticação.

### Adaptador stdio com acesso direto a `tasks.json`

- Positivo, porque funcionaria com o app fechado.
- Negativo, porque dois processos poderiam sobrescrever as mudanças um do outro.
- Negativo, porque as regras de [`tasks.ts`](../../src/lib/tasks.ts) teriam de ser duplicadas em Rust.

## Mais informações

- [Fluxo de uma chamada MCP](../arquitetura.md#chamada-de-ferramenta-mcp)
- [ADR 0004: limites das ferramentas MCP](0004-mcp-sem-apagar-nem-editar.md)
