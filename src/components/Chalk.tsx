import { useLayoutEffect, useRef, useState } from "react";

const STRIKES = [
  "M1 11 C 18 8, 38 13, 58 10 S 88 8, 99 12",
  "M1 10 C 14 13, 34 8, 54 11 S 84 13, 99 9",
  "M1 12 C 24 9, 44 12, 64 9 S 87 12, 99 10",
];

interface Line {
  top: number;
  left: number;
  width: number;
}

function measureLines(host: HTMLElement): Line[] {
  const base = host.getBoundingClientRect();
  const range = document.createRange();
  const lines: { top: number; bottom: number; left: number; right: number }[] = [];
  for (const node of Array.from(host.childNodes)) {
    if (node.nodeType !== Node.TEXT_NODE) continue;
    range.selectNodeContents(node);
    for (const r of Array.from(range.getClientRects())) {
      if (!r.width) continue;
      const same = lines.find((l) => Math.abs((l.top + l.bottom) / 2 - (r.top + r.bottom) / 2) < r.height / 2);
      if (same) {
        same.left = Math.min(same.left, r.left);
        same.right = Math.max(same.right, r.right);
      } else lines.push({ top: r.top, bottom: r.bottom, left: r.left, right: r.right });
    }
  }
  return lines.map((l) => ({
    top: l.top - base.top + (l.bottom - l.top) * 0.52,
    left: l.left - base.left,
    width: l.right - l.left,
  }));
}

export function Strike({ seed }: { seed: string }) {
  const ref = useRef<HTMLSpanElement>(null);
  const [lines, setLines] = useState<Line[]>([]);

  useLayoutEffect(() => {
    const host = ref.current?.parentElement;
    if (!host) return;
    const update = () => setLines(measureLines(host));
    update();
    const ro = new ResizeObserver(update);
    ro.observe(host);
    return () => ro.disconnect();
  }, []);

  return (
    <span ref={ref} className="strike-lines" aria-hidden>
      {lines.map((l, i) => (
        <svg
          key={i}
          className="strike"
          viewBox="0 0 100 20"
          preserveAspectRatio="none"
          style={{ top: l.top, left: l.left - 3, width: l.width + 6 }}
        >
          <path
            d={STRIKES[(seed.charCodeAt(0) + i) % STRIKES.length]}
            pathLength={1}
            style={{ animationDelay: `${i * 140}ms` }}
          />
        </svg>
      ))}
    </span>
  );
}

export function ChalkCheckbox({ checked, onToggle }: { checked: boolean; onToggle: () => void }) {
  return (
    <button
      className="check"
      role="checkbox"
      aria-checked={checked}
      aria-label={checked ? "desmarcar" : "marcar como feita"}
      tabIndex={-1}
      onClick={onToggle}
    >
      <svg viewBox="0 0 24 24" aria-hidden>
        <path
          className="box"
          d="M4.3 5.1 C 9 4.6, 15 4.2, 19.7 4.9 C 19.4 10, 20.2 15, 19.5 19.6 C 14 20.1, 9 19.5, 4.6 20 C 4.7 15, 3.9 10, 4.3 5.1 Z"
        />
        {checked && (
          <path className="tick" pathLength={1} d="M7.2 12.6 C 8.5 13.8, 9.6 15, 10.6 16.3 C 12.5 12.6, 14.8 9.6, 18 6.4" />
        )}
      </svg>
    </button>
  );
}
