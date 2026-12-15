export type Platform = "windows" | "macos" | "linux";

export function detectPlatform(userAgent: string): Platform {
  if (userAgent.includes("Macintosh")) return "macos";
  if (/Linux|X11/.test(userAgent)) return "linux";
  return "windows";
}

export const PLATFORM = detectPlatform(navigator.userAgent);

interface KeyPress {
  key: string;
  ctrlKey: boolean;
  metaKey: boolean;
}

export const hasMod = (e: KeyPress, platform = PLATFORM) => e.ctrlKey || (platform === "macos" && e.metaKey);

export const actionKey = (e: KeyPress, platform = PLATFORM) =>
  platform === "macos" && e.key === "Backspace" && !e.metaKey ? "Delete" : e.key;

interface PlatformText {
  system: string;
  mod: string;
  vault: string;
  tray: string;
  trayHint: string;
}

const TRAY_WORKS = "e o bot e o ritual continuam funcionando.";

const TEXTS: Record<Platform, PlatformText> = {
  windows: {
    system: "Windows",
    mod: "Ctrl",
    vault: "no Gerenciador de Credenciais do Windows",
    tray: "na bandeja",
    trayHint: `Fechar a janela esconde o app ao lado do relógio, ${TRAY_WORKS} Para encerrar, clique com o botão direito no ícone e escolha Sair.`,
  },
  macos: {
    system: "macOS",
    mod: "⌘",
    vault: "nas Chaves do macOS",
    tray: "na barra de menus",
    trayHint: `Fechar a janela mantém o ícone do app no topo da tela, ${TRAY_WORKS} Para encerrar, clique com o botão direito no ícone e escolha Sair, ou use ⌘ Q.`,
  },
  linux: {
    system: "Linux",
    mod: "Ctrl",
    vault: "no cofre de senhas do sistema",
    tray: "na bandeja",
    trayHint: `Fechar a janela esconde o app, ${TRAY_WORKS} Alguns ambientes, como o GNOME do Fedora, só mostram o ícone com a extensão AppIndicator. Se ele não aparecer, deixe esta opção desligada. Para voltar à janela, abra o ConfereAí de novo.`,
  },
};

export const platformText = (platform: Platform) => TEXTS[platform];

export const OS = platformText(PLATFORM);
