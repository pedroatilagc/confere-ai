import { describe, expect, it } from "vitest";
import { formatCost, formatDuration, formatTokens } from "./usage";

describe("uso da IA", () => {
  it("mostra tokens com separador e traço quando não há número", () => {
    expect(formatTokens(12345)).toBe("12.345");
    expect(formatTokens(0)).toBe("—");
  });

  it("diferencia custo ausente de custo zero", () => {
    expect(formatCost(null)).toBe("—");
    expect(formatCost(0)).toBe("US$ 0,00");
  });

  it("mantém legíveis os custos pequenos", () => {
    expect(formatCost(0.00123)).toBe("US$ 0,0012");
    expect(formatCost(0.00002)).toBe("< US$ 0,0001");
    expect(formatCost(1.239)).toBe("US$ 1,24");
  });

  it("mostra a duração do áudio", () => {
    expect(formatDuration(0)).toBe("0 s");
    expect(formatDuration(59)).toBe("59 s");
    expect(formatDuration(60)).toBe("1 min");
    expect(formatDuration(75)).toBe("1 min 15 s");
  });
});
