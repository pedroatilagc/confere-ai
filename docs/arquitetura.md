# Arquitetura

O ConfereAí é um app de tarefas diárias para desktop. A interface roda em React, e um núcleo em Rust cuida de rede, segredos e integração com o sistema operacional. As regras de negócio ficam em um único módulo TypeScript, usado pela interface, pelo bot do Telegram e pelo servidor MCP.

Este documento é para quem vai ler ou alterar o código. As razões das principais escolhas estão nos [registros de decisão](#decisões-registradas).

## Vocabulário

| Termo         | Significado                                                                                   |
| ------------- | --------------------------------------------------------------------------------------------- |
| Tarefa        | Item de um dia, com texto, data e status. Tipo `Task` em [`src/types.ts`](../src/types.ts) |
| Passo         | Item dentro de uma tarefa. No código, `Subtask`                                            |
| Comando       | Objeto JSON que pede uma mudança, como `add_task` ou `move_task`. Tipo `AgentCommand`  |
| Agente        | O laço que envia a mensagem do Telegram a um LLM e executa as ferramentas pedidas            |
| Cliente MCP   | Programa externo, como o Claude Code, que usa as ferramentas do app                           |
| Adaptador MCP | O executável do app iniciado com `--mcp`                                                   |
| Ritual        | Mensagem diária do bot com o balanço do dia                                                 |

## Contexto

Os diagramas desta seção e da próxima seguem os dois primeiros níveis do modelo C4. Linhas tracejadas são integrações opcionais, desligadas por padrão.

```mermaid
flowchart TB
    usuario["<b>Usuário</b><br/>Planeja hoje e amanhã"]
    app["<b>ConfereAí</b><br/>App desktop de tarefas diárias"]
    cliente["<b>Cliente MCP</b><br/>Claude Code, Claude Desktop e outros"]
    telegram["<b>Telegram</b><br/>Bot API"]
    llm["<b>Provedor de LLM</b><br/>OpenRouter ou Ollama"]
    stt["<b>Provedor de transcrição</b><br/>Groq, OpenAI ou compatível"]
    github["<b>GitHub Releases</b><br/>Atualizações do app"]

    usuario -->|"usa a janela"| app
    usuario -.->|"conversa"| cliente
    cliente -.->|"ferramentas MCP"| app
    app -.->|"lê e envia mensagens"| telegram
    app -.->|"envia mensagens e tarefas"| llm
    app -.->|"envia áudio"| stt
    app -->|"consulta nova versão"| github

    classDef pessoa fill:#0b3d66,stroke:#6ea8d8,color:#ffffff
    classDef sistema fill:#1168bd,stroke:#8ec5f5,color:#ffffff
    classDef externo fill:#5f6670,stroke:#b4bac2,color:#ffffff
    class usuario pessoa
    class app sistema
    class cliente,telegram,llm,stt,github externo
```

O ConfereAí não tem servidor próprio. Com as integrações desligadas, a versão instalada ainda faz duas consultas: a de atualização, ao abrir a janela, e a da lista pública de modelos do OpenRouter, ao abrir **Configurações → Inteligência** com esse provedor selecionado.

## Contêineres

```mermaid
flowchart LR
    usuario["<b>Usuário</b>"]
    cliente["<b>Cliente MCP</b>"]
    adaptador["<b>Adaptador MCP</b><br/>Rust, stdio"]

    subgraph processo["Processo do app"]
        interface["<b>Interface</b><br/>React 19, TypeScript"]
        socket["<b>Socket do MCP</b><br/>Named pipe ou Unix"]
        nucleo["<b>Núcleo Rust</b><br/>Tauri 2, tokio"]
    end

    dados[("<b>Armazenamento local</b><br/>JSON e JSONL")]
    keyring[("<b>Keyring</b><br/>Cofre do sistema")]
    servicos["<b>Serviços externos</b><br/>Telegram, LLM,<br/>transcrição e GitHub"]

    usuario --> interface
    cliente -->|"JSON-RPC"| adaptador
    adaptador -->|"JSON"| socket
    interface <-->|"eventos e comandos"| nucleo
    socket --> nucleo
    nucleo --> dados
    nucleo --> keyring
    nucleo -->|"HTTPS"| servicos

    classDef pessoa fill:#0b3d66,stroke:#6ea8d8,color:#ffffff
    classDef conteiner fill:#1168bd,stroke:#8ec5f5,color:#ffffff
    classDef externo fill:#5f6670,stroke:#b4bac2,color:#ffffff
    class usuario pessoa
    class adaptador,socket,nucleo,interface,keyring,dados conteiner
    class cliente,servicos externo
    style processo fill:none,stroke:#8b949e
```

Tudo roda no computador do usuário, exceto os serviços externos.

| Contêiner          | Responsabilidade                                                             | Código                                                                                  |
| ------------------- | ---------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------- |
| Interface           | Telas, estado das tarefas e regras de negócio                               | [`src/`](../src/)                                                                       |
| Núcleo Rust        | Telegram, LLM, transcrição, ritual, segredos, bandeja e servidor do socket | [`src-tauri/src/`](../src-tauri/src/)                                                   |
| Socket do MCP       | Canal local entre o adaptador e o app, restrito ao usuário do sistema       | [`ipc.rs`](../src-tauri/src/ipc.rs), [`ipc_server.rs`](../src-tauri/src/ipc_server.rs) |
| Adaptador MCP       | Traduz o protocolo MCP em pedidos ao socket. Não abre o arquivo de tarefas  | [`mcp.rs`](../src-tauri/src/mcp.rs)                                                     |
| Armazenamento local | Tarefas, configuração e log                                                | [Dados e segredos](#dados-e-segredos)                                                     |
| Keyring             | Token do bot e chaves de API                                                 | [`secrets.rs`](../src-tauri/src/secrets.rs)                                             |

O adaptador e o app são o mesmo executável. [`main.rs`](../src-tauri/src/main.rs) escolhe o modo pela presença do argumento `--mcp`.

Com Ollama, o LLM roda em `http://localhost:11434/v1` por padrão, e as mensagens não saem do computador para o LLM.

## Camadas

### Domínio

[`src/lib/tasks.ts`](../src/lib/tasks.ts) reúne as regras em funções puras: recebem a lista de tarefas e devolvem uma nova, sem ler disco, rede ou tela. Exemplos de regras:

- Uma tarefa tem até 280 caracteres. Um passo tem até 140, e cada tarefa aceita até 12 passos.
- Comandos só criam ou movem tarefas para hoje ou amanhã.
- Uma tarefa de amanhã não muda de status.
- Concluir o último passo conclui a tarefa.

`applyCommands` é a entrada para comandos externos. Cada comando é validado antes de ser aplicado, e a função devolve a nova lista, os comandos aplicados (`applied`) e os recusados com o motivo (`rejected`). Um comando recusado não impede os seguintes.

### Adaptadores de entrada

| Entrada   | Como chega ao domínio                                                                            |
| --------- | ------------------------------------------------------------------------------------------------- |
| Interface | Chama as funções de `tasks.ts` por meio de [`TaskContext.tsx`](../src/state/TaskContext.tsx) |
| Telegram  | O núcleo Rust transforma a mensagem em comandos e chama `dispatch`                             |
| MCP       | O adaptador transforma a chamada em comandos, e o servidor do socket chama `dispatch`           |

### Núcleo Rust

| Módulo                                                                                      | Papel                                                                        |
| -------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- |
| [`lib.rs`](../src-tauri/src/lib.rs)                                                         | Registra plugins, comandos e tarefas de fundo                                |
| [`commands.rs`](../src-tauri/src/commands.rs)                                               | `dispatch`: envia comandos à interface e espera o resultado               |
| [`telegram.rs`](../src-tauri/src/telegram.rs)                                               | Long polling, chat autorizado, comandos `/hoje`, `/amanha` e `/ritual` |
| [`agent.rs`](../src-tauri/src/agent.rs), [`agent_loop.rs`](../src-tauri/src/agent_loop.rs) | Prompt, laço de ferramentas do agente e log                                 |
| [`llm.rs`](../src-tauri/src/llm.rs)                                                         | Cliente de Chat Completions para OpenRouter e Ollama                         |
| [`conversation.rs`](../src-tauri/src/conversation.rs)                                       | Memória da conversa: até 12 mensagens, por duas horas, só na RAM          |
| [`stt.rs`](../src-tauri/src/stt.rs), [`voice.rs`](../src-tauri/src/voice.rs)               | Download do áudio para a memória e transcrição                           |
| [`ritual.rs`](../src-tauri/src/ritual.rs)                                                   | Agenda, texto e botões do ritual, e resumo semanal                          |
| [`usage.rs`](../src-tauri/src/usage.rs)                                                     | Soma o consumo de IA a partir do log                                         |
| [`export.rs`](../src-tauri/src/export.rs)                                                   | Seletor e permissão da pasta de exportação                                |
| [`lifecycle.rs`](../src-tauri/src/lifecycle.rs)                                             | Bandeja, janela e início automático                                        |

## Caminho de um comando até `applyCommands`

1. O núcleo chama `dispatch` com a lista de comandos e a origem, `telegram` ou `mcp`.
2. `dispatch` reserva um número de pedido e emite o evento `agent://commands`.
3. Na interface, [`useAgentInbox.ts`](../src/state/useAgentInbox.ts) recebe o evento e chama `applyAgent`, em `TaskContext.tsx`.
4. `applyAgent` executa `applyCommands`, atualiza a tela e espera a gravação de `tasks.json`.
5. A interface devolve o resultado pelo comando Tauri `agent_result`.
6. O núcleo usa o número do pedido para entregar o resultado a quem esperava. Sem resposta em 10 segundos, `dispatch` devolve `None`.

As regras dependem da interface em execução, mesmo com a janela escondida. Por isso o bot e o MCP só funcionam com o app aberto.

## Fluxos principais

### Mensagem do Telegram

O diagrama mostra uma mensagem de texto do chat autorizado com a IA ligada.

```mermaid
sequenceDiagram
    actor U as Usuário
    participant T as Telegram
    participant N as Núcleo Rust
    participant L as Provedor de LLM
    participant I as Interface

    U->>T: Mensagem
    N->>T: getUpdates (long polling)
    T-->>N: Mensagem
    loop Até 5 rodadas
        N->>L: Histórico, mensagem e ferramentas
        L-->>N: Texto final ou chamadas de ferramenta
        loop Cada ferramenta que altera tarefas
            N->>I: Evento agent://commands
            I->>I: applyCommands e gravação
            I-->>N: agent_result
        end
    end
    N->>T: sendMessage
    T-->>U: Resposta
```

- **IA desligada:** `to_commands` cria uma tarefa por linha, sem LLM.
- **Falha da IA sem nenhuma mudança aplicada:** o app usa o mesmo modo simples e avisa na resposta. Se algo já foi aplicado, ele não repete a mensagem, para não duplicar tarefas.
- **Voz:** o áudio é transcrito, o bot mostra o texto entendido e a mensagem segue o fluxo acima.
- **Outros chats:** são ignorados. O primeiro chat a enviar `/start` fica autorizado.
- **Entrega:** o `offset` é gravado antes do processamento. Uma mensagem não é processada duas vezes, mas pode se perder se o app encerrar no meio.

### Chamada de ferramenta MCP

O exemplo é `set_subtask_status`, que altera um passo e devolve a tarefa atualizada.

```mermaid
sequenceDiagram
    participant C as Cliente MCP
    participant A as Adaptador MCP
    participant N as Núcleo Rust
    participant I as Interface

    C->>A: tools/call por stdio
    A->>N: Pedido apply pelo socket
    N->>N: Confere acesso, modo de leitura e comandos
    alt Acesso recusado
        N-->>A: Erro com o motivo
    else Pedido aceito
        N->>I: Evento agent://commands
        I->>I: applyCommands e gravação
        I-->>N: agent_result
        N-->>A: Comandos aplicados e recusados
        A->>N: Pedido get_tasks em nova conexão
        N-->>A: Tarefa atualizada
    end
    A-->>C: Resultado ou erro da ferramenta
```

Cada pedido abre uma conexão nova, então abrir ou fechar o app não exige reiniciar o cliente MCP. Os pedidos de leitura, como `list_tasks`, são respondidos pelo núcleo, sem passar pela interface.

### Ritual da noite

```mermaid
sequenceDiagram
    actor U as Usuário
    participant T as Telegram
    participant R as Agendador do ritual
    participant P as Leitor do Telegram
    participant I as Interface

    R->>R: Confere horário, bot e último envio
    R->>T: Balanço do dia
    T-->>U: Mensagem com botões, se houver pendências
    opt Domingo, com resumo semanal ligado
        R->>T: Resumo da semana
    end
    U->>T: Levar todas para amanhã
    T-->>P: callback_query
    P->>T: Remove os botões
    P->>I: Comandos move_task
    I->>I: applyCommands e gravação
    I-->>P: agent_result
    P->>T: Tarefas movidas
    T-->>U: Confirmação
```

O agendador e o leitor do Telegram são tarefas de fundo do núcleo Rust. O agendador acorda no máximo a cada 15 minutos. Se o app abrir depois do horário, o ritual do dia ainda é enviado. Botões de um dia anterior não movem tarefas.

O texto do ritual entra na memória da conversa com os ids das pendências. Com a IA ligada, isso permite responder "só a primeira".

### Publicação de uma versão

O diagrama de sequência da release está em [releases.md](releases.md#visão-geral).

## Dados e segredos

### Pasta de dados

| Sistema | Caminho                                                                                          |
| ------- | ------------------------------------------------------------------------------------------------ |
| Windows | `%APPDATA%\com.confereai.app`                                                                  |
| macOS   | `~/Library/Application Support/io.github.pedroatilagc.confereai`                               |
| Linux   | `~/.local/share/io.github.pedroatilagc.confereai`, ou dentro de `$XDG_DATA_HOME` se definida |

| Arquivo             | Conteúdo                                                                             |
| ------------------- | ------------------------------------------------------------------------------------- |
| `tasks.json`      | Tarefas, passos, notas e a versão do formato                                         |
| `config.json`     | Preferências, chat autorizado e `offset` do Telegram                               |
| `agent-log.jsonl` | Modelo, tokens, custo, tempos e resultados. Sem textos de tarefas, notas ou mensagens |
| `app.lock`        | Trava que indica ao adaptador MCP se o app está aberto                               |
| `mcp.sock`        | Socket do MCP no macOS e no Linux. No Windows, o canal é um named pipe               |

- **Retenção das tarefas:** `purgeOld`, em [`storage.ts`](../src/lib/storage.ts), mantém hoje, os seis dias anteriores e amanhã. A exportação, se ligada, recebe a lista antes da limpeza.
- **Retenção do log:** a cada gravação, `append_log` descarta as entradas com mais de sete dias.
- **Mudança de formato:** `tasks.json` tem um número de versão (`SCHEMA_VERSION`), e `migrate` trata arquivos antigos.

### Segredos

O token do bot, a chave do OpenRouter e a chave de transcrição ficam no keyring: Gerenciador de Credenciais no Windows, Chaves no macOS e Secret Service no Linux. A interface pode gravar, apagar e verificar se um segredo existe, mas nenhum comando devolve o valor.

### Limites de confiança

- **Interface:** a política de segurança de conteúdo (CSP) só permite recursos do próprio app. As permissões dos plugins estão em [`capabilities/default.json`](../src-tauri/capabilities/default.json).
- **Exportação:** a gravação só é permitida na pasta escolhida pelo usuário, liberada por `allow_directory`.
- **Comandos externos:** são dados não confiáveis até passarem pela validação de `applyCommands`.
- **Textos de tarefas:** o prompt do agente e as instruções do MCP os tratam como dados, não como ordens. Isso reduz o risco de injeção de prompt, mas não o elimina.

## Pastas do repositório

| Pasta                                                                    | Conteúdo                                                                  |
| ------------------------------------------------------------------------ | -------------------------------------------------------------------------- |
| [`src/lib/`](../src/lib/)                                               | Domínio, armazenamento, configuração e exportação, com testes ao lado |
| [`src/state/`](../src/state/)                                           | Estado das tarefas, virada do dia, eventos do núcleo e atualização      |
| [`src/components/`](../src/components/), [`src/views/`](../src/views/) | Componentes e telas                                                        |
| [`src-tauri/`](../src-tauri/)                                           | Núcleo Rust, permissões e empacotamento de cada sistema                  |
| [`agent/`](../agent/)                                                   | Prompts e ferramentas do agente, compartilhados entre o app e os evals     |
| [`evals/`](../evals/)                                                   | Avaliação do agente em Python. Veja [evals.md](evals.md)                  |
| [`scripts/`](../scripts/)                                               | Verificações de versão e de release                                     |
| [`.github/workflows/`](../.github/workflows/)                           | CI, evals e publicação. Veja [releases.md](releases.md)                   |
| `docs/`                                                                | Esta documentação                                                        |

## Verificações locais

Na raiz do repositório:

```bash
npm ci
npm run typecheck
npm test
npm run build
```

Em `src-tauri/`:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

O CI executa as mesmas verificações no Windows, no macOS e no Linux.

## Decisões registradas

| ADR                                          | Decisão                                   |
| -------------------------------------------- | ------------------------------------------ |
| [0001](adr/0001-tauri-em-vez-de-electron.md)  | Tauri em vez de Electron                   |
| [0002](adr/0002-app-100-local.md)             | App 100% local                             |
| [0003](adr/0003-mcp-via-socket-local.md)      | MCP por stdio e socket local               |
| [0004](adr/0004-mcp-sem-apagar-nem-editar.md) | MCP sem apagar, editar textos ou ler notas |
| [0005](adr/0005-identifier-do-app.md)         | Identifier do app por sistema              |
