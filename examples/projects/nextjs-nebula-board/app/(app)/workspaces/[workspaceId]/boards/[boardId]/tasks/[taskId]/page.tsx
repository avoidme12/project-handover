"use client";

import Link from "next/link";
import { useState } from "react";
import { useParams } from "next/navigation";
import { getTasksByBoardAndTask, taskCompletion } from "@/lib/tasks";
import { formatDate, formatHours, priorityLabel, statusLabel } from "@/lib/format";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";
import type { Task } from "@/lib/types";

export default function TaskDetailPage() {
  const params = useParams<{ workspaceId: string; boardId: string; taskId: string }>();
  const found = getTasksByBoardAndTask(params.boardId, params.taskId);
  const [task, setTask] = useState<Task | undefined>(found);
  const [draft, setDraft] = useState("");

  if (!task) {
    return (
      <EmptyState
        title="Задача не найдена"
        description="Проверьте ссылку или вернитесь к доске."
        action={
          <Link
            className="btn btn-secondary btn-md"
            href={`/workspaces/${params.workspaceId}/boards/${params.boardId}`}
          >
            К доске
          </Link>
        }
      />
    );
  }

  const completion = taskCompletion(task);

  const toggle = (subtaskId: string) => {
    setTask({
      ...task,
      subtasks: task.subtasks.map((subtask) =>
        subtask.id === subtaskId ? { ...subtask, done: !subtask.done } : subtask,
      ),
    });
  };

  const appendSubtask = () => {
    const title = draft.trim();
    if (!title) {
      return;
    }
    setTask({
      ...task,
      subtasks: [
        ...task.subtasks,
        { id: `st-${task.subtasks.length + 1}`, title, done: false },
      ],
    });
    setDraft("");
  };

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">
            <Link href={`/workspaces/${params.workspaceId}/boards/${params.boardId}`}>
              ← к доске
            </Link>
          </div>
          <h1>{task.title}</h1>
          <p className="muted">{task.description || "Описание не заполнено."}</p>
        </div>
        <div className="toolbar-group">
          <Badge tone="blue">{statusLabel(task.status)}</Badge>
          <Badge tone={task.priority === "urgent" ? "red" : "amber"}>
            {priorityLabel(task.priority)}
          </Badge>
        </div>
      </div>

      <div className="feature-grid">
        <article className="card">
          <h3>Параметры</h3>
          <p>Исполнитель: {task.assignee ?? "не назначен"}</p>
          <p>Срок: {formatDate(task.dueDate)}</p>
          <p>Оценка: {formatHours(task.estimateHours)}</p>
          <p>Метки: {task.labels.length > 0 ? task.labels.join(", ") : "нет"}</p>
        </article>
        <article className="card">
          <h3>Подзадачи</h3>
          <div className="progress-track">
            <span className="progress-fill" style={{ width: `${completion}%` }} />
          </div>
          <p className="muted small">Готовность: {completion}%</p>
          <ul className="subtask-list">
            {task.subtasks.map((subtask) => (
              <li key={subtask.id}>
                <button className="link-btn" type="button" onClick={() => toggle(subtask.id)}>
                  {subtask.done ? "✓" : "○"} {subtask.title}
                </button>
              </li>
            ))}
          </ul>
          <div className="toolbar-group" style={{ marginTop: 12 }}>
            <input
              className="input"
              placeholder="Новая подзадача"
              value={draft}
              onChange={(event) => setDraft(event.target.value)}
            />
            <Button size="sm" onClick={appendSubtask}>
              Добавить
            </Button>
          </div>
        </article>
      </div>

      <div className="cta-row">
        <Link
          className="btn btn-secondary btn-md"
          href={`/legacy/board/${task.boardId}/task/${task.id}`}
        >
          Открыть в старой версии
        </Link>
        <Link
          className="btn btn-ghost btn-md"
          href={`/workspaces/${params.workspaceId}/boards/${params.boardId}`}
        >
          Все задачи доски
        </Link>
      </div>
    </>
  );
}
