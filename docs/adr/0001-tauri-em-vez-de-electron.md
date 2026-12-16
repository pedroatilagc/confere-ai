---
status: aceita
date: 2026-11-23
---

# Usar Tauri em vez de Electron

## Contexto e problema

O ConfereAí é um app de tarefas diárias que fica aberto em segundo plano durante o dia. A interface é feita com tecnologias web, e o app precisa de acesso ao sistema: cofre de senhas, bandeja, início automático e rede. Qual framework desktop usar?

## Fatores de decisão

- Tamanho do instalador, baixado também a cada atualização.
- Memória usada por um app que fica aberto o dia todo.
- Controle sobre o que a interface pode acessar no sistema.
- Uso de React e TypeScript na interface.

## Opções consideradas

- Tauri 2
- Electron

## Decisão

Opção escolhida: **Tauri 2**, porque usa o webview do sistema operacional em vez de distribuir um navegador e exige que o acesso da interface aos plugins seja declarado.

### Consequências

- Positiva: o instalador da versão 1.6.0 para Windows tem 3,9 MB. A documentação do Electron informa de 80 a 100 MB para um app compactado.
- Positiva: as permissões da interface ficam em um arquivo revisável, [`capabilities/default.json`](../../src-tauri/capabilities/default.json).
- Positiva: rede e segredos ficam no processo Rust, fora do JavaScript.
- Negativa: o projeto exige duas linguagens, TypeScript e Rust.
- Negativa: o motor de renderização varia: WebView2 no Windows, WKWebView no macOS e WebKitGTK no Linux. Diferenças visuais precisam ser verificadas em cada sistema.
- Negativa: o AppImage embute suas dependências e chega a 85 MB, o que anula o ganho de tamanho nesse formato.

### Confirmação

O tamanho dos instaladores aparece em cada release no GitHub. O uso de memória não foi medido neste projeto: a vantagem esperada vem de não distribuir um Chromium próprio, e não de um benchmark.

## Prós e contras das opções

### Tauri 2

- Positivo, porque usa o webview já presente no Windows e no macOS.
- Positivo, porque nega por padrão o acesso da interface aos plugins.
- Negativo, porque o comportamento depende da versão do webview instalada.

### Electron

- Positivo, porque distribui a mesma versão do Chromium em todos os sistemas.
- Positivo, porque a interface e o processo principal usam JavaScript.
- Negativo, porque cada app inclui Chromium e Node.js.
- Negativo, porque o isolamento entre interface e sistema depende de configuração e de uma ponte escrita pelo projeto.

## Mais informações

- [Tauri: visão geral](https://v2.tauri.app/start/)
- [Tauri: versões de webview](https://v2.tauri.app/reference/webview-versions/)
- [Electron: por que Electron](https://www.electronjs.org/docs/latest/why-electron)
