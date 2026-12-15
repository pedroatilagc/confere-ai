const MIN_COST = 0.0001;

const integer = new Intl.NumberFormat("pt-BR");

const dollars = (value: number, digits: number) =>
  `US$ ${value.toLocaleString("pt-BR", { minimumFractionDigits: 2, maximumFractionDigits: digits })}`;

export const formatTokens = (tokens: number) => (tokens ? integer.format(tokens) : "—");

export function formatCost(cost: number | null): string {
  if (cost === null) return "—";
  if (cost > 0 && cost < MIN_COST) return `< ${dollars(MIN_COST, 4)}`;
  return dollars(cost, cost < 1 ? 4 : 2);
}

export function formatDuration(seconds: number): string {
  if (seconds < 60) return `${seconds} s`;
  const rest = seconds % 60;
  return `${integer.format(Math.floor(seconds / 60))} min${rest ? ` ${rest} s` : ""}`;
}
