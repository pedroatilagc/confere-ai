# Releases

A versão, o changelog, a tag e os instaladores são gerados por automação. Duas ações são manuais: fazer o merge do pull request de release e publicar o rascunho.

## Visão geral

```mermaid
sequenceDiagram
    actor M as Mantenedor
    participant G as GitHub
    participant P as release-please
    participant R as Workflow Release
    participant A as App instalado

    M->>G: Merge do PR de código na main
    G->>P: Push na main
    P->>G: Cria ou atualiza o PR de release
    M->>G: Merge do PR de release
    G->>P: Push na main
    P->>G: Cria a tag e a release em rascunho
    P->>R: Inicia com a tag
    loop Windows, macOS e Linux
        R->>R: Compila e assina
        R->>G: Anexa instaladores e atualiza latest.json
    end
    R->>G: Confere os arquivos da release
    M->>G: Publica o rascunho
    A->>G: Consulta latest.json ao abrir
    G-->>A: Nova versão
```

| Workflow                                                 | Quando roda                                | O que faz                                                         |
| -------------------------------------------------------- | ------------------------------------------ | ----------------------------------------------------------------- |
| [CI](../.github/workflows/ci.yml)                         | Pull requests e push na `main`           | Testes e verificações nos três sistemas                        |
| [Release Please](../.github/workflows/release-please.yml) | Push na `main`                           | Mantém o PR de release. Depois do merge, cria a tag e o rascunho |
| [Release](../.github/workflows/release.yml)               | Chamado pelo Release Please ou manualmente | Compila, assina e anexa os instaladores                           |

## Passo a passo

### 1. Escrever os commits

Os commits seguem o padrão [Conventional Commits](https://www.conventionalcommits.org/pt-br/), usado pelo release-please para calcular a versão:

| Commit                                                | Efeito na versão               |
| ----------------------------------------------------- | ------------------------------- |
| `fix:`                                              | Correção: 1.6.0 para 1.6.1    |
| `feat:`                                             | Versão menor: 1.6.0 para 1.7.0 |
| `feat!:` ou rodapé `BREAKING CHANGE:`            | Versão maior: 1.6.0 para 2.0.0 |
| `docs:`, `ci:`, `build:`, `test:`, `chore:` | Não gera versão sozinho       |

### 2. Fazer o merge do código

A `main` só recebe mudanças por pull request, e a verificação `CI` é obrigatória. Esse nome corresponde ao job do Windows. `CI (macOS)` e `CI (Linux)` também rodam, mas não bloqueiam o merge: confira os três resultados.

### 3. Revisar o PR de release

O release-please abre ou atualiza um PR chamado `chore(main): release X.Y.Z`. Confira a versão e o changelog. O PR altera:

- `CHANGELOG.md` e `.release-please-manifest.json`;
- `package.json` e `package-lock.json`;
- `src-tauri/Cargo.toml` e `src-tauri/Cargo.lock`.

`tauri.conf.json` lê a versão de `package.json`. [`check-version.mjs`](../scripts/check-version.mjs) interrompe o CI se os números divergirem.

Faça o merge quando a versão estiver pronta para ser compilada.

### 4. Aguardar os instaladores

O merge cria a tag `vX.Y.Z`, o rascunho e uma execução do workflow Release. Os sistemas são compilados um de cada vez, porque todos atualizam o mesmo `latest.json`.

| Sistema                      | Formatos | Cópia com nome fixo         |
| ---------------------------- | -------- | ---------------------------- |
| Windows                      | NSIS     | `ConfereAi-setup.exe`      |
| macOS, Intel e Apple Silicon | DMG      | `ConfereAi-macos.dmg`      |
| Linux x86_64                 | AppImage | `ConfereAi-linux.AppImage` |
| Linux x86_64                 | deb      | `ConfereAi-linux.deb`      |

O job **Conferir a release** executa [`check-release.mjs`](../scripts/check-release.mjs). Ele falha se faltar um instalador com nome fixo, ou a URL ou a assinatura de uma plataforma em `latest.json`.

### 5. Testar e publicar

1. Abra o rascunho em **Releases** no GitHub.
2. Confirme que o workflow terminou sem falhas.
3. Baixe e teste os instaladores.
4. Clique em **Publish release**.

Até a publicação, os usuários continuam recebendo a versão anterior. Depois dela, os links fixos em `releases/latest/download/` e a consulta de atualização passam a apontar para a nova versão.

O app consulta atualizações ao abrir. O usuário clica em **atualizar**, e o plugin verifica a assinatura antes de instalar. Essa busca não se repete enquanto a janela continuar carregada.

## Gerar instaladores sem publicar

1. Em **Actions → Release → Run workflow**, escolha a branch.
2. Deixe o campo `tag` vazio.
3. Baixe os instaladores em **Artifacts**, na página da execução.

Esse modo não cria tag nem release. Os três sistemas são compilados em paralelo, e o job **Conferir a release** é ignorado.

## Corrigir uma falha

| Situação                                   | O que fazer                                                                           |
| -------------------------------------------- | ------------------------------------------------------------------------------------- |
| Falha temporária em um sistema              | Em **Re-run jobs**, execute de novo os jobs que falharam                        |
| A execução não pode ser repetida          | Execute o workflow Release manualmente, com a tag existente                           |
| Job do macOS cancelado por falta de máquina | Execute de novo. O cancelamento ocorre antes da compilação                          |
| Erro no código da versão                   | Corrija por um novo PR e gere outra versão. A tag aponta para o código antigo       |
| Erro descoberto após a publicação         | Publique uma correção com número maior. O app não volta para uma versão anterior |

## Segredos e chaves

Os valores ficam em **Settings → Secrets and variables → Actions** no repositório. O GitHub não mostra um secret depois de salvo.

| Nome                                   | Tipo     | Uso                                              |
| -------------------------------------- | -------- | ------------------------------------------------ |
| `TAURI_SIGNING_PRIVATE_KEY`          | Secret   | Assina as atualizações                         |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Secret   | Senha da chave de assinatura                     |
| `RELEASE_APP_PRIVATE_KEY`            | Secret   | Autentica o GitHub App usado pelo release-please |
| `RELEASE_APP_CLIENT_ID`              | Variable | Identifica esse GitHub App                       |
| `OPENROUTER_API_KEY`                 | Secret   | Usado só pelos [evals](evals.md)                 |

O release-please usa um GitHub App porque eventos criados com o `GITHUB_TOKEN` padrão não iniciam outros workflows. Sem ele, o CI não rodaria no PR de release.

A chave pública do updater fica em `plugins.updater.pubkey`, em [`tauri.conf.json`](../src-tauri/tauri.conf.json). Ela não é secreta.

A assinatura do updater é diferente da assinatura de código do sistema operacional. O app usa assinatura ad-hoc no macOS e não tem assinatura de código no Windows.

## Trocar a chave de assinatura

Cada app instalado só aceita atualizações assinadas pela chave correspondente à chave pública que ele contém. Mantenha uma cópia da chave privada e da senha em um gerenciador de senhas, fora do repositório.

O Tauri não documenta um procedimento de rotação. O processo abaixo decorre de como o updater valida a assinatura e **ainda não foi executado neste projeto**. Teste em uma instalação separada antes de usá-lo.

### Com a chave atual disponível

A troca exige uma versão de transição, assinada com a chave antiga e com a chave pública nova dentro do app.

1. Gere o novo par fora do repositório e defina uma senha quando solicitado:

   ```bash
   npx tauri signer generate -w CAMINHO_FORA_DO_REPOSITORIO/confereai.key
   ```
2. Guarde a chave privada e a senha no gerenciador de senhas.
3. Substitua `pubkey` em `tauri.conf.json` pelo conteúdo do arquivo `.pub`. Não altere os secrets.
4. Publique a versão de transição. Ela é assinada com a chave antiga, e os apps instalados a aceitam.
5. Aguarde a adoção da versão de transição. O projeto não tem telemetria para medi-la.
6. Atualize `TAURI_SIGNING_PRIVATE_KEY` e `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` com os valores novos.
7. Publique a versão seguinte, assinada com a chave nova.

Quem não passar pela versão de transição terá de instalar a nova versão manualmente, porque o endpoint só oferece a versão mais recente.

### Com a chave perdida

Os apps instalados não podem mais ser atualizados automaticamente. Gere um novo par, atualize `pubkey` e os secrets, publique uma versão e oriente os usuários a baixar o instalador.

### Com a chave vazada

Quem tem a chave e a senha pode assinar uma atualização falsa, mas também precisa controlar o endereço de onde o app a baixa. Revise imediatamente os acessos ao repositório e às releases. Depois, troque a chave e recomende a reinstalação manual, já que as versões antigas continuam confiando na chave vazada.

### Chave do GitHub App

Gere uma nova chave privada nas configurações do GitHub App, atualize `RELEASE_APP_PRIVATE_KEY`, confirme uma execução do Release Please e apague a chave antiga. Essa troca não afeta os apps instalados.
