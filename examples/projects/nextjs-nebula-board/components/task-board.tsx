"use client";

import { useMemo, useState } from "react";
import Link from "next/link";
import type { Board, Task, TaskStatus } from "@/lib/types";
import { BoardColumn } from "@/components/board-column";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";
import { ModalShell } from "@/components/ui/modal-shell";
import { filterTasks, collectLabels, workloadByAssignee } from "@/lib/tasks";
import { taskPath } from "@/lib/slug";
import { formatHours, priorityLabel } from "@/lib/format";
import { useDebouncedValue } from "@/lib/use-debounce";

export function TaskBoard({
  board,
  initialTasks,
}: {
  board: Board;
  initialTasks: Task[];
}) {
  const [tasks, setTasks] = useState(initialTasks);
  const [query, setQuery] = useState("");
  const [priority, setPriority] = useState<Task["priority"] | "all">("all");
  const [label, setLabel] = useState("all");
  const [selected, setSelected] = useState<Task | null>(null);
  const [newTitle, setNewTitle] = useState("");
  const [newStatus, setNewStatus] = useState<TaskStatus>("backlog");
  const [creating, setCreating] = useState(false);
  const debouncedQuery = useDebouncedValue(query, 200);

  const labels = useMemo(() => collectLabels(tasks), [tasks]);
  const visible = useMemo(
    () =>
      filterTasks(tasks, {
        query: debouncedQuery,
        priority: priority === "all" ? undefined : priority,
        label: label === "all" ? undefined : label,
      }),
    [tasks, debouncedQuery, priority, label],
  );
  const workload = useMemo(() => workloadByAssignee(tasks), [tasks]);

  const openTask = (task: Task) => {
    setSelected(task);
  };

  const createTask = () => {
    const title = newTitle.trim();
    if (!title) {
      return;
    }
    const created: Task = {
      id: `task-local-${tasks.length + 1}`,
      boardId: board.id,
      title,
      description: "",
      status: newStatus,
      priority: "medium",
      assignee: null,
      labels: [],
      createdAt: new Date().toISOString(),
      dueDate: null,
      estimateHours: 0,
      subtasks: [],
    };
    setTasks((current) => [created, ...current]);
    setNewTitle("");
    setCreating(false);
  };

  const moveTask = (taskId: string, status: TaskStatus) => {
    setTasks((current) =>
      current.map((task) => (task.id === taskId ? { ...task, status } : task)),
    );
    setSelected((current) => (current && current.id === taskId ? { ...current, status } : current));
  };

  return (
    <div className="task-board">
      <div className="board-toolbar">
        <div className="toolbar-group">
          <input
            className="input"
            placeholder="Поиск по задачам"
            value={query}
            onChange={(event) => setQuery(event.target.value)}
          />
          <select
            className="select"
            value={priority}
            onChange={(event) => setPriority(event.target.value as Task["priority"] | "all")}
          >
            <option value="all">Любой приоритет</option>
            <option value="urgent">Срочный</option>
            <option value="high">Высокий</option>
            <option value="medium">Средний</option>
            <option value="low">Низкий</option>
          </select>
          <select className="select" value={label} onChange={(event) => setLabel(event.target.value)}>
            <option value="all">Все метки</option>
            {labels.map((item) => (
              <option key={item} value={item}>
                {item}
              </option>
            ))}
          </select>
        </div>
        <div className="toolbar-group">
          <Link className="btn btn-secondary btn-sm" href={`/legacy/board/${board.id}`}>
            Старая версия
          </Link>
          <Button size="sm" onClick={() => setCreating(true)}>
            Новая задача
          </Button>
        </div>
      </div>

      <div className="workload-strip">
        {Object.entries(workload).map(([name, hours]) => (
          <span key={name} className="workload-item">
            {name}: {formatHours(hours)}
          </span>
        ))}
      </div>

      {visible.length === 0 ? (
        <EmptyState
          title="Задачи не найдены"
          description="Измените фильтры или создайте новую задачу."
          action={<Button onClick={() => setCreating(true)}>Добавить задачу</Button>}
        />
      ) : (
        <div className="board-columns">
          {board.columns.map((column) => (
            <BoardColumn
              key={column.id}
              board={board}
              title={column.title}
              status={column.status}
              limit={column.limit}
              tasks={visible.filter((task) => task.status === column.status)}
              onOpenTask={openTask}
              onAddTask={(status) => {
                setNewStatus(status);
                setCreating(true);
              }}
            />
          ))}
        </div>
      )}

      {creating ? (
        <ModalShell
          title="Новая задача"
          subtitle={`Доска «${board.title}»`}
          onClose={() => setCreating(false)}
          footer={
            <>
              <Button variant="ghost" onClick={() => setCreating(false)}>
                Отмена
              </Button>
              <Button onClick={createTask}>Создать</Button>
            </>
          }
        >
          <label className="field">
            <span>Название</span>
            <input
              className="input"
              value={newTitle}
              onChange={(event) => setNewTitle(event.target.value)}
              autoFocus
            />
          </label>
          <label className="field">
            <span>Колонка</span>
            <select
              className="select"
              value={newStatus}
              onChange={(event) => setNewStatus(event.target.value as TaskStatus)}
            >
              {board.columns.map((column) => (
                <option key={column.id} value={column.status}>
                  {column.title}
                </option>
              ))}
            </select>
          </label>
        </ModalShell>
      ) : null}

      {selected ? (
        <ModalShell
          title={selected.title}
          subtitle={`${priorityLabel(selected.priority)} · ${selected.status}`}
          onClose={() => setSelected(null)}
          footer={
            <>
              <Link className="btn btn-secondary btn-sm" href={taskPath(board, selected)}>
                Открыть страницу
              </Link>
              <Button
                size="sm"
                onClick={() => {
                  moveTask(selected.id, "done");
                  setSelected(null);
                }}
              >
                Завершить
              </Button>
            </>
          }
        >
          <p>{selected.description || "Описание не заполнено."}</p>
          <div className="task-meta">
            <span>Исполнитель: {selected.assignee ?? "не назначен"}</span>
            <span>Часы: {formatHours(selected.estimateHours)}</span>
          </div>
          {selected.subtasks.length > 0 ? (
            <ul className="subtask-list">
              {selected.subtasks.map((subtask) => (
                <li key={subtask.id}>
                  {subtask.done ? "✓" : "○"} {subtask.title}
                </li>
              ))}
            </ul>
          ) : null}
        </ModalShell>
      ) : null}
    </div>
  );
}
