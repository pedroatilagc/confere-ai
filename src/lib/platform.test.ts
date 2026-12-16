import { describe, expect, it } from "vitest";
import { actionKey, detectPlatform, hasMod, platformText, type Platform } from "./platform";

const press = (key: string, mods: { ctrlKey?: boolean; metaKey?: boolean } = {}) => ({
  key,
  ctrlKey: false,
  metaKey: false,
  ...mods,
});

describe("plataforma", () => {
  it.each<[string, Platform]>([
    ["Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/143.0 Edg/143.0", "windows"],
    ["Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)", "macos"],
    ["Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0", "linux"],
  ])("reconhece %s", (userAgent, platform) => {
    expect(detectPlatform(userAgent)).toBe(platform);
  });

  it("aceita ⌘ só no Mac e Ctrl em todos", () => {
    expect(hasMod(press("k", { metaKey: true }), "macos")).toBe(true);
    expect(hasMod(press("k", { metaKey: true }), "windows")).toBe(false);
    expect(hasMod(press("k", { metaKey: true }), "linux")).toBe(false);
    expect(hasMod(press("k", { ctrlKey: true }), "macos")).toBe(true);
    expect(hasMod(press("k", { ctrlKey: true }), "windows")).toBe(true);
    expect(hasMod(press("k"), "macos")).toBe(false);
  });

  it("trata a tecla de apagar do Mac como Delete", () => {
    expect(actionKey(press("Backspace"), "macos")).toBe("Delete");
    expect(actionKey(press("Backspace"), "windows")).toBe("Backspace");
    expect(actionKey(press("Delete"), "windows")).toBe("Delete");
  });

  it("só cita o Windows no Windows", () => {
    expect(JSON.stringify(platformText("windows"))).toContain("Gerenciador de Credenciais do Windows");
    expect(JSON.stringify(platformText("macos"))).not.toContain("Windows");
    expect(JSON.stringify(platformText("linux"))).not.toContain("Windows");
  });
});
