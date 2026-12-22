"use client";

import Link from "next/link";
import clsx from "clsx";
import type { Task } from "@/lib/types";
import { formatDate, isOverdue, priorityLabel, truncate } from "@/lib/format";
import { taskCompletion } from "@/lib/tasks";
import { Badge } from "@/components/ui/badge";

const priorityTone = {
  low: "neutral",
  medium: "blue",
  high: "amber",
  urgent: "red",
} as const;

export function TaskCard({
  task,
  href,
  compact = false,
  onOpen,
}: {
  task: Task;
  href: string;
  compact?: boolean;
  onOpen?: (task: Task) => void;
}) {
  const completion = taskCompletion(task);
  const overdue = isOverdue(task.dueDate);

  return (
    <article className={clsx("task-card", compact && "task-card-compact")}>
      <div className="task-card-top">
        <Badge tone={priorityTone[task.priority]}>{priorityLabel(task.priority)}</Badge>
        {task.labels.slice(0, 2).map((label) => (
          <span className="label-chip" key={label}>
            {label}
          </span>
        ))}
      </div>
      {onOpen ? (
        <button type="button" className="task-title task-title-btn" onClick={() => onOpen(task)}>
          {task.title}
        </button>
      ) : (
        <Link href={href} className="task-title">
          {task.title}
        </Link>
      )}
      {!compact ? <p className="task-desc">{truncate(task.description, 120)}</p> : null}
      <div className="task-meta">
        <span>{formatDate(task.dueDate)}</span>
        {overdue ? <span className="overdue">просрочено</span> : null}
        <span>{task.estimateHours ? `${task.estimateHours} ч` : "—"}</span>
        {task.assignee ? <span className="assignee">{task.assignee}</span> : <span className="muted">Не назначено</span>}
      </div>
      {task.subtasks.length > 0 ? (
        <div className="task-progress">
          <div className="progress-track">
            <span className="progress-fill" style={{ width: `${completion}%` }} />
          </div>
          <span className="muted">{completion}%</span>
        </div>
      ) : null}
    </article>
  );
}
