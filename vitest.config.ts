import { defineConfig } from "vitest/config";

// Fuso fixo: as regras de data usam o fuso local, e o runner do CI roda em UTC.
process.env.TZ = "America/Sao_Paulo";

export default defineConfig({
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"],
    setupFiles: ["src/test/setup.ts"],
    env: { TZ: "America/Sao_Paulo" },
  },
});
