<p align="center">
  <img src="docs/readme/hero.svg" alt="ConfereAí: a to-do diária que organiza o seu hoje e prepara o seu amanhã" width="100%">
</p>

<p align="center">
  <a href="https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-setup.exe"><img src="docs/readme/download.svg" alt="Baixar para Windows (.exe)" height="52"></a>
  <a href="https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-macos.dmg"><img src="docs/readme/download-macos.svg" alt="Baixar para macOS (.dmg)" height="52"></a>
  <a href="https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.AppImage"><img src="docs/readme/download-linux.svg" alt="Baixar para Linux (.AppImage)" height="52"></a>
</p>

<p align="center">
  <a href="https://github.com/pedroatilagc/confere-ai/actions/workflows/ci.yml"><img src="https://github.com/pedroatilagc/confere-ai/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="https://github.com/pedroatilagc/confere-ai/releases/latest"><img src="https://img.shields.io/github/v/release/pedroatilagc/confere-ai?label=vers%C3%A3o&color=2ea44f" alt="Versão mais recente"></a>
  <a href="#assistentes-de-ia-mcp"><img src="https://img.shields.io/badge/MCP-compat%C3%ADvel-7c3aed" alt="Compatível com MCP"></a>
  <a href="https://tauri.app"><img src="https://img.shields.io/badge/feito%20com-Tauri%202-24C8DB" alt="Feito com Tauri 2"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/licen%C3%A7a-MIT-0969da" alt="Licença MIT"></a>
</p>

<p align="center">
  <sub>Windows 10 e 11 · macOS Intel e Apple Silicon · Linux x86_64 (<a href="https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.deb">.deb para Ubuntu e Debian</a>) · gratuito e open source (MIT)</sub>
</p>

<br>

<p align="center">
  <img src="docs/readme/today.png" alt="Tela Hoje do ConfereAí, com tarefas concluídas, uma em andamento com passos e outras vindas do Telegram" width="820">
</p>

O **ConfereAí** é uma lista de tarefas diária, feita para quem quer terminar o dia com a sensação de dever cumprido. Ele vive no seu computador, abre junto com o sistema e mostra só o que importa: **o que fazer hoje** e **o que já está planejado para amanhã**.

Longe do computador, mande um texto ou um áudio para o **seu bot no Telegram**, e a tarefa aparece no app. E, se você usa o Claude ou outro assistente de IA, ele pode dividir uma tarefa em passos e atualizar cada um enquanto trabalha.

**Ir para:** [O que ele faz](#o-que-ele-faz) · [Instalação](#instalação) · [Como usar](#como-usar) · [Bot do Telegram](#bot-do-telegram) · [Assistentes de IA](#assistentes-de-ia-mcp) · [Exportação](#exportação-em-markdown) · [Privacidade](#privacidade-e-segurança) · [Para desenvolvedores](#para-desenvolvedores)

## Por que planejar o dia seguinte

Quem fecha o dia anotando as tarefas de amanhã começa a manhã **decidindo menos e fazendo mais**. Você não precisa lembrar de tudo, só abrir o app.

- **Menos carga mental:** o que ficou para amanhã sai da cabeça e vai para a lista. Dá para desligar de verdade no fim do dia.
- **Manhãs com direção:** em vez de "por onde eu começo?", a lista de hoje já está pronta esperando você.
- **Foco no que é de hoje:** tarefas de amanhã ficam separadas e não podem ser concluídas antes da hora. O que é de hoje é de hoje.
- **Nada se perde:** o que não deu tempo vai para **Pendentes**, e com um clique volta para hoje.

<p align="center">
  <img src="docs/readme/tomorrow.png" alt="Aba Amanhã com três tarefas planejadas" width="820">
  <br><sub>A aba <b>Amanhã</b>: o dia seguinte planejado antes de você desligar o computador.</sub>
</p>

## O que ele faz

|                             |                                                                                                                            |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| **Hoje**              | Sua lista do dia, com arrastar e soltar para reordenar. Alterne entre **lista**, **kanban** e **notas**. |
| **Amanhã**           | O planejamento do dia seguinte. Na virada da meia-noite, essas tarefas viram as de hoje.                                   |
| **Pendentes**         | O que ficou para trás nos últimos 7 dias, pronto para ser trazido de volta.                                              |
| **Histórico**        | Os últimos 7 dias, com o que foi feito e o que ficou.                                                                     |
| **Passos**            | Divida uma tarefa em até 12 passos e acompanhe o progresso em um quadro só dela.                                         |
| **Notas**             | Cada tarefa pode ter uma folha de anotações, com marca-texto.                                                            |
| **Bot do Telegram**   | Adicione, conclua e mova tarefas pelo celular, por texto ou áudio.                                                        |
| **Ritual da noite**   | O bot envia o balanço do dia e pergunta o que vai para amanhã.                                                           |
| **Assistentes de IA** | O Claude e outros clientes MCP leem e organizam suas tarefas.                                                              |
| **Exportação**      | Um arquivo Markdown por dia, em uma pasta sua. Funciona com o Obsidian.                                                    |

O bot, a IA, a voz, o ritual, os assistentes e a exportação são opcionais e vêm desligados.

### Kanban

Arraste as tarefas entre *A fazer*, *Fazendo* e *Feito*.

<p align="center">
  <img src="docs/readme/kanban.png" alt="Visão kanban com as colunas A fazer, Fazendo e Feito" width="820">
</p>

### Passos

Cada tarefa dividida em passos tem o próprio quadro. Quando o último passo fica pronto, a tarefa é concluída sozinha.

<p align="center">
  <img src="docs/readme/steps.png" alt="Quadro de uma tarefa, com os passos separados em A fazer, Fazendo e Feito" width="820">
</p>

### Notas

Uma folha pautada por tarefa, para pautas e lembretes, com marca-texto para o que não pode passar.

<p align="center">
  <img src="docs/readme/notes.png" alt="Folha de notas de uma tarefa, com trechos grifados" width="820">
</p>

## Instalação

Depois de aberto pela primeira vez, o ConfereAí passa a abrir sozinho quando você liga o computador. A cada abertura, ele verifica se há uma versão nova e avisa quando dá para atualizar. Todos os arquivos também estão em [Releases](https://github.com/pedroatilagc/confere-ai/releases/latest).

> As versões para macOS e Linux são novas: passam pelos testes automáticos, mas ainda não foram testadas no uso diário. Se algo falhar, [abra uma issue](https://github.com/pedroatilagc/confere-ai/issues).

### Windows

1. Baixe e execute o [`ConfereAi-setup.exe`](https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-setup.exe). Ele não pede permissão de administrador.
2. Se o SmartScreen avisar que o app é desconhecido, clique em **Mais informações → Executar assim mesmo**. O aviso aparece porque o instalador não tem assinatura digital paga.

### macOS

1. Baixe o [`ConfereAi-macos.dmg`](https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-macos.dmg), abra e arraste o ConfereAí para **Aplicativos**.
2. Abra o app uma vez. O macOS vai bloqueá-lo, porque ele não tem a assinatura paga da Apple.
3. Vá em **Ajustes do Sistema → Privacidade e Segurança**, clique em **Abrir Mesmo Assim** e confirme.

Se preferir o Terminal, este comando libera só o ConfereAí:

```bash
xattr -dr com.apple.quarantine "/Applications/ConfereAí.app"
```

### Linux

**Ubuntu e Debian:** baixe o [`ConfereAi-linux.deb`](https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.deb) e, na pasta do download, rode:

```bash
sudo apt install ./ConfereAi-linux.deb
```

**Outras distribuições:** baixe o [`ConfereAi-linux.AppImage`](https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.AppImage) e, na pasta do download, rode:

```bash
chmod +x ConfereAi-linux.AppImage
./ConfereAi-linux.AppImage
```

Se aparecer um erro de FUSE:

```bash
./ConfereAi-linux.AppImage --appimage-extract-and-run
```

Para guardar o token do bot e as chaves, o Linux precisa de um cofre de senhas, como o GNOME Keyring ou o KWallet. Se o seu sistema não tiver um, instale e entre de novo na sua conta:

```bash
sudo apt install gnome-keyring
```

## Como usar

- **Criar uma tarefa:** aperte `N`, digite e dê `Enter`.
- **Concluir:** clique na caixinha ou aperte `Espaço` com a tarefa selecionada.
- **Planejar amanhã:** abra a aba **Amanhã** e crie as tarefas lá.
- **Dividir em passos:** aperte `Tab` com a tarefa selecionada, ou use o menu `⋯` → **Adicionar subtarefa**.
- **Abrir o quadro de passos:** no menu `⋯`, escolha **Ver como quadro**.
- **Anotar:** no menu `⋯`, escolha **Adicionar nota**. Selecione um trecho e use `Ctrl+Shift+H` para grifar.
- **Fechar a janela sem encerrar o app:** no Windows e no macOS, ele continua na bandeja ou na barra de menus, e o bot segue funcionando. No Linux, ligue essa opção em **Configurações → Aplicativo**. Para encerrar de vez, clique com o botão direito no ícone e escolha **Sair**.

### Atalhos

No macOS, use `⌘` no lugar de `Ctrl`.

| Atalho                   | Ação                                     |
| ------------------------ | ------------------------------------------ |
| `Ctrl+1` … `Ctrl+4` | Hoje · Amanhã · Pendentes · Histórico |
| `Ctrl+K`               | Alternar lista, kanban e notas             |
| `Ctrl+,`               | Configurações                            |
| `N`                    | Nova tarefa                                |
| `↑` `↓`            | Andar entre as tarefas                     |
| `Espaço`              | Concluir ou reabrir                        |
| `Enter` · `F2`      | Editar                                     |
| `Tab`                  | Adicionar passo                            |
| `←` `→`            | Mover passo no quadro da tarefa            |
| `Delete`               | Apagar                                     |
| `Ctrl+Shift+H`         | Grifar texto na nota                       |
| `?`                    | Mostrar os atalhos                         |
| `Esc`                  | Cancelar ou fechar                         |

## Bot do Telegram

O bot **não depende de servidor**: o próprio app, aberto no seu computador, busca as mensagens.

### Configurar

1. No Telegram, abra o **[@BotFather](https://t.me/BotFather)** e envie `/newbot`.
2. Escolha um nome e um usuário terminado em `bot`. O BotFather responde com um **token**.
3. No ConfereAí, abra **Configurações → Bot** (`Ctrl+,`), cole o token e clique em **Salvar**.
4. Ligue a chave no topo da seção **Bot**.
5. Envie `/start` para o seu bot. Esse chat passa a ser o único autorizado.

<p align="center">
  <img src="docs/readme/settings.png" alt="Seção Bot das Configurações, com o token salvo e o chat autorizado" width="820">
</p>

> **Cada pessoa usa o próprio bot.** O token dá acesso total a ele, e o Telegram só deixa um programa ler as mensagens por vez. Por isso o ConfereAí não tem um bot compartilhado.

### Usar

| Você envia                 | O que acontece                         |
| --------------------------- | -------------------------------------- |
| `comprar pão`            | Tarefa adicionada em **hoje**    |
| `amanhã: ligar no banco` | Tarefa adicionada em **amanhã** |
| várias linhas              | Uma tarefa por linha                   |
| `/hoje`                   | Lista as tarefas de hoje               |
| `/amanha`                 | Lista as tarefas de amanhã            |
| `/ritual`                 | Envia o balanço do dia na hora        |

As tarefas que chegam pelo bot aparecem no app com um aviãozinho de papel.

<details>
<summary>Mostrar os comandos no menu <code>/</code> do Telegram</summary>

<br>

Envie `/setcommands` ao BotFather, escolha o seu bot e mande:

```
hoje - Tarefas de hoje
amanha - Tarefas de amanhã
ritual - Balanço do dia
```

</details>

**O app precisa estar aberto**, mesmo que minimizado ou na bandeja. O Telegram guarda por até 24 horas as mensagens enviadas com ele fechado, e elas chegam quando você o abrir.

### Conversar em linguagem natural

Com a IA ligada, escreva como falaria com alguém: *"já comprei o presente da Ana"*, *"joga a reunião pra amanhã"*, *"divide a apresentação em três passos"*.

Em **Configurações → Inteligência**, escolha o provedor e o modelo:

- **OpenRouter:** vários modelos com uma chave. O uso é cobrado por ele, conforme o modelo.
- **Ollama:** o modelo roda no seu computador, sem custo e sem enviar nada para fora.

Se a IA falhar, o bot volta ao modo simples da tabela acima.

### Mandar áudio

Em **Configurações → Voz**, escolha Groq, OpenAI ou um servidor compatível e cole a chave. O bot responde com o que entendeu e cria as tarefas. O limite padrão é de 60 segundos por áudio.

<p align="center">
  <img src="docs/readme/telegram.svg" alt="Exemplo de conversa: um áudio vira duas tarefas e uma mensagem conclui outra" width="480">
</p>

### Ritual da noite

Todo dia, às 21h ou no horário que você escolher, o bot envia o balanço do dia. Toque em um botão ou, com a IA ligada, responda com suas palavras. Aos domingos, ele pode incluir um resumo da semana. Ative em **Configurações → Ritual da noite**.

<p align="center">
  <img src="docs/readme/ritual.svg" alt="Exemplo do ritual: o balanço do dia, dois botões e a resposta só a 1 e a 3" width="480">
</p>

### Acompanhar o consumo

No fim de **Configurações → Inteligência**, o bloco **Consumo** mostra tokens, custo e minutos de áudio de hoje e dos últimos 7 dias. O custo é o informado pelo provedor e não inclui a transcrição. `—` indica que ele não informou o valor.

<p align="center">
  <img src="docs/readme/usage.png" alt="Bloco Consumo, com tokens e custo por modelo e o total de áudio transcrito" width="820">
</p>

## Assistentes de IA (MCP)

O ConfereAí tem um servidor [MCP](https://modelcontextprotocol.io) local. Com ele, o Claude Code, o Claude Desktop e outros assistentes do seu computador leem e organizam suas tarefas.

Experimente pedir: *"quebra essa tarefa em passos e vai executando"*. Cada passo muda de coluna no quadro enquanto o assistente trabalha.

### Conectar

1. Em **Configurações → Assistentes**, ligue a chave no topo.
2. Clique em **Copiar** ao lado do seu assistente. O texto já vem com o caminho certo do app.
3. **Claude Code:** cole no terminal e abra uma sessão nova.
   **Claude Desktop:** abra **Configurações → Desenvolvedor → Editar configuração**, cole no arquivo, encerre o Claude por completo e abra de novo.

<p align="center">
  <img src="docs/readme/mcp.png" alt="Seção Assistentes das Configurações, com os botões para copiar a configuração do Claude Code e do Claude Desktop" width="820">
</p>

<details>
<summary>Configurar manualmente</summary>

<br>

Estes textos valem para o app instalado no local padrão.

**Claude Code no Windows (PowerShell).** As aspas em `"--"` são necessárias.

```powershell
claude mcp add --scope user confereai "--" "$env:LOCALAPPDATA\ConfereAí\confereai.exe" --mcp
```

**Claude Code no macOS**

```bash
claude mcp add --scope user confereai -- "/Applications/ConfereAí.app/Contents/MacOS/confereai" --mcp
```

**Claude Code no Linux (.deb)**

```bash
claude mcp add --scope user confereai -- /usr/bin/confereai --mcp
```

**Claude Desktop.** Se o arquivo já tiver `mcpServers`, acrescente só o item `confereai`.

Windows, trocando `SEU_USUARIO` pelo nome da sua pasta em `C:\Users`:

```json
{
  "mcpServers": {
    "confereai": {
      "command": "C:\\Users\\SEU_USUARIO\\AppData\\Local\\ConfereAí\\confereai.exe",
      "args": ["--mcp"]
    }
  }
}
```

macOS:

```json
{
  "mcpServers": {
    "confereai": {
      "command": "/Applications/ConfereAí.app/Contents/MacOS/confereai",
      "args": ["--mcp"]
    }
  }
}
```

Linux (.deb):

```json
{
  "mcpServers": {
    "confereai": {
      "command": "/usr/bin/confereai",
      "args": ["--mcp"]
    }
  }
}
```

**AppImage:** use o caminho completo do arquivo `.AppImage` como comando e `--mcp` como argumento.

**Outros assistentes:** qualquer cliente MCP que inicie servidores locais por stdio funciona, com o mesmo comando e o mesmo argumento.

</details>

### O que o assistente pode fazer

| Ferramenta             | O que faz                                             |
| ---------------------- | ----------------------------------------------------- |
| `list_tasks`         | Lista as tarefas de hoje ou de amanhã, com os passos |
| `get_daily_review`   | Resume o dia                                          |
| `add_task`           | Cria uma tarefa para hoje ou amanhã                  |
| `add_subtasks`       | Adiciona passos a uma tarefa                          |
| `set_task_status`    | Muda o status de uma tarefa                           |
| `set_subtask_status` | Muda o status de um passo                             |
| `move_task`          | Move uma tarefa para hoje ou amanhã                  |
| `carry_over`         | Leva várias tarefas para amanhã                     |

Ele **não** apaga tarefas, não edita textos e não lê notas. Com **Somente leitura** ligado, só consulta. As tarefas criadas por um assistente aparecem com o ícone dele.

<details>
<summary>Problemas comuns</summary>

<br>

| Mensagem ou sintoma                         | O que fazer                                                         |
| ------------------------------------------- | ------------------------------------------------------------------- |
| "O ConfereAí não está aberto"            | Abra o app. Ele pode ficar na bandeja                               |
| "O acesso MCP está desligado"              | Ligue em **Configurações → Assistentes**                   |
| "Está em modo somente leitura"             | Desligue **Somente leitura**                                  |
| "O ConfereAí não respondeu"               | A mudança pode ter sido aplicada. Confira a lista antes de repetir |
| `unknown option '--mcp'`                  | Faltaram as aspas em `"--"`. Copie o comando pelo app             |
| A conexão caiu depois de uma atualização | Reconecte em `/mcp` ou reinicie o assistente                      |
| Não conecta no macOS                       | Nomes de usuário com mais de 26 caracteres não são suportados    |

</details>

## Exportação em Markdown

O app guarda só os últimos 7 dias. Para manter o histórico, exporte cada dia para uma pasta sua:

1. Em **Configurações → Exportação**, clique em **Escolher** e selecione a pasta.
2. Ligue a chave no topo da seção.

Na virada do dia, o app grava um arquivo `AAAA-MM-DD.md`. Se ele estava fechado, grava os dias que faltaram ao abrir.

```markdown
---
date: 2026-12-14
done: 1
total: 2
---
# Segunda, 14 de dezembro de 2026

## Tarefas
- [x] Pagar conta de luz
- [ ] Preparar apresentação (fazendo)
    - [x] Separar os dados
    - [ ] Montar os slides (fazendo)

## Notas
### Preparar apresentação
Começar pelo ==resultado do trimestre==.
```

No **Obsidian**, escolha uma pasta dentro do cofre. Use uma pasta só para a exportação: exportar de novo substitui o arquivo do dia, inclusive uma nota diária com o mesmo nome.

## Privacidade e segurança

- **Suas tarefas ficam no seu computador.** Não existe conta, nuvem nem telemetria.
- **O token e as chaves ficam no cofre do sistema:** Gerenciador de Credenciais no Windows, Chaves no macOS e Secret Service no Linux. Nunca em arquivo.
- **Só o seu chat é ouvido.** O bot ignora mensagens de qualquer outro.
- **Nenhuma porta de rede é aberta.** Os assistentes falam com o app por um canal local, restrito ao seu usuário.

O que sai do seu computador, e quando:

| Destino                            | Quando                           | O que é enviado                                                                                                                  |
| ---------------------------------- | -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| GitHub                             | Ao abrir o app                   | Consulta de versão nova                                                                                                          |
| Telegram                           | Com o bot ligado                 | As mensagens trocadas com o bot, sem criptografia de ponta a ponta                                                                |
| OpenRouter                         | Com a IA ligada                  | Suas mensagens ao bot e as tarefas necessárias para responder. Com o resumo semanal com IA, também as tarefas e notas da semana |
| OpenRouter                         | Ao abrir **Inteligência** | Consulta da lista pública de modelos                                                                                             |
| Groq, OpenAI ou servidor escolhido | Com a voz ligada                 | Os áudios enviados ao bot, que não são gravados no seu computador                                                              |
| Provedor do seu assistente         | Com os assistentes ligados       | As tarefas e os passos que ele consultar. Quem envia é o assistente, não o ConfereAí                                           |

Com o Ollama, as mensagens para a IA não saem do computador.

### Onde ficam os dados

| Sistema | Pasta                                                              |
| ------- | ------------------------------------------------------------------ |
| Windows | `%APPDATA%\com.confereai.app`                                    |
| macOS   | `~/Library/Application Support/io.github.pedroatilagc.confereai` |
| Linux   | `~/.local/share/io.github.pedroatilagc.confereai`                |

- `tasks.json`: tarefas, passos e notas. O que tem mais de 7 dias é apagado automaticamente.
- `config.json`: preferências. Não guarda segredos.
- `agent-log.jsonl`: consumo e resultados da IA e dos assistentes, sem o texto de tarefas, notas ou mensagens.

Para fazer backup, copie a pasta.

## Para desenvolvedores

[Tauri 2](https://tauri.app) (Rust) · React 19 · TypeScript · Vite · evals em Python.

Pré-requisitos: [Node.js](https://nodejs.org) 22.12+, [Rust](https://rustup.rs) e os [pré-requisitos do Tauri](https://tauri.app/start/prerequisites/) para o seu sistema.

```bash
npm install
npm run tauri dev     # janela com recarga automática
npm run tauri build   # gera o instalador do seu sistema
```

O build local não assina os artefatos de atualização. Por isso, não precisa de chave.

Antes de abrir um pull request:

```bash
npm run typecheck
npm test
npm run build
cd src-tauri
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

O CI roda essas verificações no Windows, no macOS e no Linux.

| Documento                         | Conteúdo                                               |
| --------------------------------- | ------------------------------------------------------- |
| [Arquitetura](docs/arquitetura.md) | Componentes, fluxos, dados e segurança                 |
| [Decisões](docs/adr/)             | As escolhas de projeto e seus motivos                   |
| [Evals](docs/evals.md)             | Como o agente do Telegram é avaliado com modelos reais |
| [Releases](docs/releases.md)       | Versionamento, builds e publicação                    |
| [Changelog](CHANGELOG.md)          | O que mudou em cada versão                             |

Issues e pull requests são bem-vindos. Use [Conventional Commits](https://www.conventionalcommits.org/pt-br/) nas mensagens.

## Licença

[MIT](LICENSE) © pedroatilagc
