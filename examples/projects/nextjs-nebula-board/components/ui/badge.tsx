import clsx from "clsx";
import type { ReactNode } from "react";

export function Badge({
  children,
  tone = "neutral",
  dot = false,
}: {
  children: ReactNode;
  tone?: "neutral" | "green" | "amber" | "red" | "blue" | "purple";
  dot?: boolean;
}) {
  return (
    <span className={clsx("badge", `badge-${tone}`)}>
      {dot ? <span className="badge-dot" aria-hidden="true" /> : null}
      {children}
    </span>
  );
}

export function CountBadge({ value, limit }: { value: number; limit?: number | null }) {
  const exceeded = Boolean(limit && value > limit);
  return (
    <span className={clsx("count-badge", exceeded && "count-badge-warn")}>
      {value}
      {limit ? ` / ${limit}` : ""}
    </span>
  );
}

export function Avatar({ name, color }: { name: string; color?: string }) {
  const letters = name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
  return (
    <span className="avatar" style={{ backgroundColor: color ?? "#3b4a6b" }} title={name}>
      {letters}
    </span>
  );
}
