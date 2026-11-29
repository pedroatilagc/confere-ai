import { afterEach, describe, expect, it, vi } from "vitest";
import { addDays, fromKey, msUntilMidnight, toKey } from "./dates";

describe("addDays", () => {
  it("vira o mês", () => {
    expect(addDays("2026-01-31", 1)).toBe("2026-02-01");
    expect(addDays("2026-03-01", -1)).toBe("2026-02-28");
  });

  it("respeita ano bissexto", () => {
    expect(addDays("2028-02-28", 1)).toBe("2028-02-29");
  });

  it("vira o ano nos dois sentidos", () => {
    expect(addDays("2026-12-31", 1)).toBe("2027-01-01");
    expect(addDays("2027-01-01", -1)).toBe("2026-12-31");
  });

  it("anda vários dias", () => {
    expect(addDays("2026-11-28", -6)).toBe("2026-11-22");
  });
});

describe("toKey / fromKey", () => {
  it("ida e volta preservam a data", () => {
    for (const key of ["2026-01-01", "2026-02-28", "2026-12-31", "2028-02-29"]) {
      expect(toKey(fromKey(key))).toBe(key);
    }
  });

  it("usa o dia local, não o UTC", () => {
    expect(toKey(new Date(2026, 10, 28, 23, 30))).toBe("2026-11-28");
  });
});

describe("msUntilMidnight", () => {
  afterEach(() => {
    vi.useRealTimers();
  });

  it("conta até a próxima meia-noite local, com 500 ms de folga", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 10, 28, 23, 0, 0));
    expect(msUntilMidnight()).toBe(60 * 60 * 1000 + 500);
  });

  it("logo depois da meia-noite falta quase um dia inteiro", () => {
    vi.useFakeTimers();
    vi.setSystemTime(new Date(2026, 11, 31, 0, 0, 1));
    expect(msUntilMidnight()).toBe(24 * 60 * 60 * 1000 - 1000 + 500);
  });
});
