# Notas para o README: v1.7

> Rascunho de apoio para a reestruturação do README. Não é documentação final e sai do repositório depois de incorporado.

## Exportação em Markdown

### Como ativar

1. Abra **Configurações → Exportação**.
2. Em **Pasta de destino**, clique em **Escolher**.
3. Ligue **Exportar meus dias em Markdown**.
4. Para gravar o dia de hoje na hora, clique em **Exportar**, em **Exportar agora**.

### Comportamento

- Vem desligada.
- Na virada do dia, exporta o dia que terminou.
- Ao abrir, exporta os dias que faltam entre os sete anteriores.
- Dias sem tarefas não geram arquivo.
- Exportar de novo substitui o arquivo inteiro. Edições feitas nele se perdem.
- Os arquivos continuam na pasta depois que o app apaga as tarefas antigas.
- Se a gravação falhar, a exportação pausa e as Configurações mostram um aviso. Escolher a pasta de novo ou clicar em **Exportar** retoma.

### Formato

Um arquivo por dia, com o nome `AAAA-MM-DD.md`:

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

- `done` e `total` contam tarefas, não passos.
- A seção **Notas** só aparece se houver notas.

### Obsidian

- Escolha uma pasta dentro do cofre, por exemplo `Diário`.
- `date`, `done` e `total` aparecem como propriedades.
- `==texto==` aparece como destaque.
- Use uma pasta só para a exportação. Uma nota diária com o mesmo nome seria substituída.

## Uso da IA

O bloco se chama **Consumo** e fica em **Configurações → Inteligência**.

### O que mostra

- Dois períodos: **Hoje** e **Últimos 7 dias**, com hoje incluído.
- Por modelo: tokens de entrada, tokens de saída e custo em dólares.
- Duração dos áudios transcritos com sucesso.

### De onde vêm os números

- **Tokens e custo:** da resposta do provedor, gravados em `agent-log.jsonl` no computador. O app não calcula preços.
- **O que entra:** mensagens ao bot, resumo semanal com IA e testes de conexão.
- **O que não entra:** o uso feito por clientes MCP, como o Claude, e o custo da transcrição.
- **`—` no custo:** o provedor não informou o valor em pelo menos uma chamada do período.
- **Ollama:** custo zero, porque o modelo roda no computador.
- **Chave própria de outro provedor no OpenRouter (BYOK):** o valor pode não incluir o que esse provedor cobra. Confira no painel dele.

## Instalação

### Links fixos

Válidos depois da publicação da 1.7.0:

| Sistema | Link |
|---|---|
| Windows | `https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-setup.exe` |
| macOS, Intel e Apple Silicon | `https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-macos.dmg` |
| Linux, AppImage | `https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.AppImage` |
| Ubuntu e Debian, deb | `https://github.com/pedroatilagc/confere-ai/releases/latest/download/ConfereAi-linux.deb` |

Os pacotes para Linux são x86_64 e compilados no Ubuntu 22.04.

### Windows

- Execute `ConfereAi-setup.exe`. Não exige administrador.
- O SmartScreen pode avisar que o editor é desconhecido: **Mais informações → Executar assim mesmo**.

### macOS

1. Abra o DMG e arraste o ConfereAí para **Aplicativos**. Não abra o app de dentro do DMG.
2. Abra o app uma vez. O macOS vai bloqueá-lo, porque ele não tem a assinatura paga da Apple.
3. Vá em **Ajustes do Sistema → Privacidade e Segurança**.
4. Na seção **Segurança**, clique em **Abrir Mesmo Assim** e confirme. O botão fica disponível por cerca de uma hora depois da tentativa.

Alternativa pelo Terminal:

```bash
xattr -dr com.apple.quarantine "/Applications/ConfereAí.app"
```

O comando remove a marca de arquivo baixado só deste app. Use apenas com o instalador da página oficial.

Depois de uma atualização, o macOS pode pedir de novo acesso às Chaves.

### Ubuntu e Debian, deb

Na pasta do download:

```bash
sudo apt install ./ConfereAi-linux.deb
```

O `apt` instala as dependências: `libwebkit2gtk-4.1-0`, `libgtk-3-0` e `libayatana-appindicator3-1`.

### Linux, AppImage

Na pasta do download:

```bash
chmod +x ConfereAi-linux.AppImage
./ConfereAi-linux.AppImage
```

Se aparecer um erro de FUSE, rode sem montagem:

```bash
./ConfereAi-linux.AppImage --appimage-extract-and-run
```

### Cofre de senhas no Linux

O token do bot e as chaves exigem um cofre compatível com Secret Service, como GNOME Keyring ou KWallet. Para instalar o GNOME Keyring no Ubuntu ou Debian:

```bash
sudo apt install gnome-keyring
```

Depois, saia da conta e entre de novo.

### Bandeja no Linux

- **Ao fechar, manter na bandeja** vem desligado.
- Alguns ambientes, como o GNOME do Fedora, só mostram o ícone com a extensão AppIndicator.

## MCP

Antes de conectar, abra **Configurações → Assistentes** e ligue **Permitir conexões MCP**. O app precisa continuar aberto.

O botão **Copiar** dessa tela gera o comando e o bloco com o caminho real do executável. Ele deve ser a opção principal no README. Os textos abaixo servem para instalações no local padrão.

### Claude Code

Windows, no PowerShell:

```powershell
claude mcp add --scope user confereai "--" "$env:LOCALAPPDATA\ConfereAí\confereai.exe" --mcp
```

As aspas em `"--"` são necessárias no PowerShell.

macOS:

```bash
claude mcp add --scope user confereai -- "/Applications/ConfereAí.app/Contents/MacOS/confereai" --mcp
```

Linux, deb:

```bash
claude mcp add --scope user confereai -- /usr/bin/confereai --mcp
```

Linux, AppImage, com o arquivo em `~/Applications`:

```bash
claude mcp add --scope user confereai -- "$HOME/Applications/ConfereAi-linux.AppImage" --mcp
```

Conferir a conexão:

```bash
claude mcp get confereai
```

### Claude Desktop

1. Abra **Configurações → Desenvolvedor → Editar configuração**.
2. Cole o bloco do seu sistema. Se já houver `mcpServers`, acrescente só o item `confereai`.
3. Encerre o Claude Desktop por completo e abra de novo.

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

Linux, deb:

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

Linux, AppImage, com o caminho absoluto real do arquivo:

```json
{
  "mcpServers": {
    "confereai": {
      "command": "/home/SEU_USUARIO/Applications/ConfereAi-linux.AppImage",
      "args": ["--mcp"]
    }
  }
}
```

O Claude Desktop para Linux está em beta, com suporte a Ubuntu 22.04 ou mais recente e Debian 12 ou mais recente.

### Limite no macOS

Se o nome da pasta do usuário tiver mais de 26 caracteres, o MCP não conecta. O restante do app funciona.

## Pendências antes de publicar no README

- [ ] Instalar e abrir o app em um Mac real.
- [ ] Instalar e abrir o deb e o AppImage em um Linux real.
- [ ] Testar a conexão MCP no macOS e no Linux.
- [ ] Testar o bloco do Claude Desktop no Linux.
- [ ] Atualizar no Windows da 1.6.0 para a 1.7.0 sem perder dados.

## Fontes conferidas

- [Claude Code: MCP](https://code.claude.com/docs/en/mcp)
- [MCP: servidores locais no Claude Desktop](https://modelcontextprotocol.io/docs/develop/connect-local-servers)
- [Claude Desktop para Linux](https://code.claude.com/docs/en/desktop-linux)
- [Apple: abrir um app de desenvolvedor desconhecido](https://support.apple.com/pt-br/guide/mac-help/mh40616/mac)
- [AppImage: FUSE](https://github.com/AppImage/AppImageKit/wiki/FUSE)
- [Obsidian: Markdown](https://obsidian.md/help/obsidian-flavored-markdown) e [propriedades](https://obsidian.md/help/properties)
- [OpenRouter: contabilização de uso](https://openrouter.ai/docs/use-cases/usage-accounting)
