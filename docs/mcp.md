# Agentes de IA no ConfereAí (MCP)

O ConfereAí tem um servidor **MCP** (Model Context Protocol) local. Com ele, um assistente instalado no seu computador, como o Claude Code ou o Claude Desktop, pode ler e organizar suas tarefas.

O exemplo principal: peça *"quebra essa tarefa em passos e vai executando"* e acompanhe cada passo mudar de coluna no quadro.

O acesso vem **desligado**.

## Como conectar

1. Abra o ConfereAí, vá em **Configurações → Assistentes** e ligue a opção.
2. Clique em **Copiar** ao lado do seu assistente. Para conferir o texto antes, clique em **Ver**. O caminho do executável já vem preenchido.

### Claude Code

Cole o comando no terminal e abra uma sessão nova:

```
claude mcp add --scope user confereai "--" "<caminho>\confereai.exe" --mcp
```

As aspas em `"--"` são necessárias no PowerShell, que remove um `--` sem aspas. O comando também funciona no CMD e no Git Bash.

Use `/mcp` para conferir a conexão. Para remover: `claude mcp remove --scope user confereai`.

### Claude Desktop

1. Abra **Configurações → Desenvolvedor → Editar configuração**. Use esse caminho em vez de procurar o arquivo: na versão da Microsoft Store, a pasta é outra.
2. Cole o bloco no arquivo. Se já houver outros servidores, acrescente só o item `confereai` dentro de `mcpServers`.

   ```json
   {
     "mcpServers": {
       "confereai": {
         "command": "<caminho>\\confereai.exe",
         "args": ["--mcp"]
       }
     }
   }
   ```

3. Encerre o Claude por completo e abra de novo.

### Outros agentes

Qualquer cliente MCP que inicie servidores locais por **stdio** pode se conectar. Configure o executável como comando e `--mcp` como argumento.

## Ferramentas

| Ferramenta | O que faz | Altera dados |
|---|---|---|
| `list_tasks` | Lista as tarefas de hoje ou de amanhã, com os passos | Não |
| `get_daily_review` | Resume o dia: feitas, pendentes, amanhã e quantidade de pendências antigas | Não |
| `add_task` | Cria uma tarefa para hoje ou amanhã | Sim |
| `add_subtasks` | Adiciona passos a uma tarefa, até 12 no total | Sim |
| `set_task_status` | Muda o status de uma tarefa: `todo`, `doing` ou `done` | Sim |
| `set_subtask_status` | Muda o status de um passo | Sim |
| `move_task` | Move uma tarefa para hoje ou amanhã | Sim |
| `carry_over` | Leva várias tarefas para amanhã e informa as recusadas | Sim |

Não há ferramenta para apagar, editar textos ou ler notas.

## Privacidade e segurança

- **O que o assistente vê:** textos, datas, status e origem das tarefas e dos passos. De uma nota, ele só sabe se ela existe.
- **Para onde vai:** o que o assistente lê é enviado ao provedor dele, como a Anthropic no caso do Claude. O ConfereAí não envia nada por conta própria nesse recurso.
- **Somente leitura:** com essa opção ligada, o assistente consulta as tarefas, mas não altera nada.
- **Sem rede:** nenhuma porta é aberta. A comunicação usa um *named pipe* do Windows, restrito ao seu usuário e fechado a outros computadores.
- **Log:** cada chamada atendida pelo app registra o assistente, a ferramenta, o resultado e o tempo. Textos de tarefas não são registrados.

Qualquer programa que rode com o seu usuário do Windows pode usar esse canal enquanto o acesso estiver ligado. Um programa assim já consegue ler o arquivo de tarefas diretamente, por isso uma senha local não acrescentaria proteção.

## Como funciona

```mermaid
flowchart LR
    A["Assistente"] -- "JSON-RPC por stdio" --> B["confereai.exe --mcp"]
    B -- "named pipe" --> C["App aberto"]
    C -- "comandos" --> D["Regras das tarefas"]
    D --> E["Tela e tasks.json"]
```

1. O assistente inicia `confereai.exe --mcp`, um processo sem janela, e conversa com ele pela entrada e saída padrão.
2. Esse processo não abre o arquivo de tarefas. Ele repassa cada pedido ao app aberto.
3. O app valida o pedido, aplica as mesmas regras usadas na tela e no Telegram, salva e responde.

Como o app é o único que grava as tarefas, dois processos nunca disputam o mesmo arquivo. A conexão com o app é refeita a cada chamada: abrir ou fechar o ConfereAí não exige reconectar o assistente.

## Problemas comuns

| Mensagem ou sintoma | O que fazer |
|---|---|
| "O ConfereAí não está aberto" | Abra o app. Ele pode ficar na bandeja, mas precisa estar rodando |
| "O acesso MCP está desligado" | Ligue em **Configurações → Assistentes** |
| "Está em modo somente leitura" | Desligue **Somente leitura** para permitir mudanças |
| "O ConfereAí não respondeu" | A mudança pode ter sido aplicada. Confira a lista antes de repetir |
| O assistente perdeu a conexão depois de uma atualização | O instalador pode encerrar o processo `--mcp`. Reconecte em `/mcp` ou reinicie o assistente |
| `unknown option '--mcp'` ao conectar | Faltaram as aspas em `"--"`. Copie o comando pelo app |

## Limitações

- O assistente só lista tarefas de hoje e de amanhã. As pendências antigas aparecem apenas como quantidade.
- Tarefas de amanhã não mudam de status.
- O app precisa estar aberto, e o assistente não o abre sozinho.

## Para desenvolvedores

Teste as ferramentas com o MCP Inspector, com o app aberto e o acesso ligado:

```
npx @modelcontextprotocol/inspector <caminho>\confereai.exe --mcp
```

Durante o desenvolvimento, conecte o assistente a uma **cópia** de `src-tauri\target\debug\confereai.exe`. Enquanto o assistente usa o arquivo original, o Windows impede que ele seja recompilado.

| Arquivo | Responsabilidade |
|---|---|
| `src-tauri/src/mcp.rs` | Servidor MCP: ferramentas, validações e mensagens |
| `src-tauri/src/ipc.rs` | Canal entre os dois processos: nome, permissões e formato |
| `src-tauri/src/ipc_server.rs` | Lado do app: leitura, envio de comandos e log |
| `src/lib/tasks.ts` | Regras das tarefas |
| `src/lib/agents.ts` | Nome e ícone de cada assistente |

Os ícones do Claude e do Codex vêm do [Lobe Icons](https://github.com/lobehub/lobe-icons) (licença MIT). As marcas pertencem à Anthropic e à OpenAI, e o uso aqui só identifica a origem da tarefa.
