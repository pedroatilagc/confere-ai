import { useState } from "react";

interface Props {
  placeholder: string;
  maxLength: number;
  onAdd(text: string): void;
}

export function AddLine({ placeholder, maxLength, onAdd }: Props) {
  const [text, setText] = useState("");

  return (
    <label className="new-task">
      <span className="new-plus" aria-hidden>+</span>
      <input
        id="new-task"
        placeholder={placeholder}
        maxLength={maxLength}
        value={text}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && text.trim()) {
            onAdd(text.trim());
            setText("");
          }
          if (e.key === "Escape") e.currentTarget.blur();
        }}
      />
      <kbd className={text.trim() ? "visible" : ""}>Enter</kbd>
    </label>
  );
}
