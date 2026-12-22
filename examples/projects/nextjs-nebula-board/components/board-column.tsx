"use client";

import clsx from "clsx";
import type { Board, Task } from "@/lib/types";
import { TaskCard } from "@/components/task-card";
import { CountBadge } from "@/components/ui/badge";
import { taskPath } from "@/lib/slug";
import { sortTasksByPriority } from "@/lib/tasks";

export function BoardColumn({
  board,
  title,
  status,
  limit,
  tasks,
  onOpenTask,
  onAddTask,
}: {
  board: Board;
  title: string;
  status: Task["status"];
  limit: number | null;
  tasks: Task[];
  onOpenTask?: (task: Task) => void;
  onAddTask?: (status: Task["status"]) => void;
}) {
  const sorted = sortTasksByPriority(tasks);
  const exceeded = limit !== null && tasks.length > limit;

  return (
    <section className={clsx("board-column", exceeded && "board-column-warn")}>
      <header className="column-header">
        <h3>{title}</h3>
        <CountBadge value={tasks.length} limit={limit} />
      </header>
      <div className="column-body">
        {sorted.length === 0 ? (
          <div className="column-empty">Нет задач</div>
        ) : (
          sorted.map((task) => (
            <TaskCard
              key={task.id}
              task={task}
              href={taskPath(board, task)}
              onOpen={onOpenTask}
            />
          ))
        )}
        {onAddTask ? (
          <button type="button" className="add-task-btn" onClick={() => onAddTask(status)}>
            + Добавить задачу
          </button>
        ) : null}
      </div>
    </section>
  );
}
