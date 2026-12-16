---
status: aceita
date: 2026-12-15
---

# Manter o identifier no Windows e usar outro no macOS e no Linux

## Contexto e problema

O identifier do Tauri nomeia a pasta de dados do app. No macOS, ele também é o identificador do bundle. Por convenção, usa o formato reverse-DNS: um domínio controlado pelo autor, escrito de trás para frente.

As versões para Windows usam `com.confereai.app`, mas o domínio `confereai.com` não pertence ao projeto. Além disso, o final `.app` conflita com a extensão dos bundles no macOS, e a CLI do Tauri emite um aviso. O suporte a macOS e Linux é a oportunidade de corrigir o nome sem afetar instalações existentes nesses sistemas. O que fazer com o identifier?

## Fatores de decisão

- Preservar tarefas e configurações de quem já usa o app no Windows.
- Usar um nome que o projeto controla.
- Evitar o final `.app` no macOS.

## Opções consideradas

- Manter `com.confereai.app` no Windows e usar `io.github.pedroatilagc.confereai` no macOS e no Linux
- Usar `io.github.pedroatilagc.confereai` em todos os sistemas, com migração no Windows
- Manter `com.confereai.app` em todos os sistemas

## Decisão

Opção escolhida: **um identifier no Windows e outro no macOS e no Linux**, porque corrige o nome nos sistemas novos sem mover dados no Windows.

O nome `io.github.pedroatilagc` corresponde à conta do projeto no GitHub.

### Consequências

- Positiva: a atualização no Windows usa a mesma pasta de dados, sem migração.
- Positiva: macOS e Linux começam com um identificador controlado pelo projeto.
- Negativa: o Windows mantém um identifier de um domínio que o projeto não possui.
- Negativa: o nome aparece em mais de um lugar, e todos precisam mudar juntos.
- Negativa: mudar o identifier no futuro exigirá migrar a pasta de dados e os segredos dos sistemas afetados.

### Confirmação

O identifier é definido nestes arquivos:

| Arquivo | Uso |
|---|---|
| [`tauri.conf.json`](../../src-tauri/tauri.conf.json) | Valor base, usado no Windows |
| [`tauri.macos.conf.json`](../../src-tauri/tauri.macos.conf.json) | Valor do macOS |
| [`tauri.linux.conf.json`](../../src-tauri/tauri.linux.conf.json) | Valor do Linux |
| [`mcp.rs`](../../src-tauri/src/mcp.rs) | `APP_ID`, usado pelo adaptador MCP para encontrar o app |
| [`secrets.rs`](../../src-tauri/src/secrets.rs) | `SERVICE`, nome do serviço no keyring |

Não há teste que compare esses valores. Uma divergência em `APP_ID` impede a conexão do MCP.

## Prós e contras das opções

### Um identifier no Windows e outro no macOS e no Linux

- Positivo, porque não exige código de migração.
- Negativo, porque cria uma diferença permanente entre sistemas.

### Novo identifier em todos os sistemas

- Positivo, porque há um só nome.
- Negativo, porque uma falha na migração faria o app abrir sem as tarefas do usuário.

### `com.confereai.app` em todos os sistemas

- Positivo, porque não exige mudança.
- Negativo, porque leva aos sistemas novos um domínio de terceiros e o conflito com `.app`.

## Mais informações

- [Pasta de dados por sistema](../arquitetura.md#pasta-de-dados)
