"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { getBoardByLegacyId } from "@/lib/boards";
import { getTasksByBoardAndTask } from "@/lib/tasks";
import { formatDate, formatHours, priorityLabel } from "@/lib/format";
import { EmptyState } from "@/components/ui/spinner";

export default function LegacyTaskPage() {
  const params = useParams<{ id: string; taskId: string }>();
  const board = getBoardByLegacyId(params.id);
  const task = board ? getTasksByBoardAndTask(board.id, params.taskId) : undefined;

  if (!board || !task) {
    return (
      <main className="page-shell">
        <EmptyState
          title="Задача не найдена в старой доске"
          description="Вернитесь к списку досок или откройте современную версию."
          action={
            <Link className="btn btn-secondary btn-md" href="/dashboard">
              На главную
            </Link>
          }
        />
      </main>
    );
  }

  return (
    <main className="page-shell">
      <div className="eyebrow">
        <Link href={`/legacy/board/${board.id}`}>← {board.title}</Link>
      </div>
      <h1>{task.title}</h1>
      <p className="muted">{task.description || "Описание отсутствует."}</p>
      <div className="card">
        <h3>Карточка legacy</h3>
        <p>Статус: {task.status}</p>
        <p>Приоритет: {priorityLabel(task.priority)}</p>
        <p>Исполнитель: {task.assignee ?? "не назначен"}</p>
        <p>Срок: {formatDate(task.dueDate)}</p>
        <p>Оценка: {formatHours(task.estimateHours)}</p>
      </div>
      <div className="cta-row">
        <Link
          className="btn btn-primary btn-md"
          href={`/workspaces/${board.workspaceId}/boards/${board.id}/tasks/${task.id}`}
        >
          Открыть в новой версии
        </Link>
        <Link className="btn btn-secondary btn-md" href="/legacy/index">
          Все старые доски
        </Link>
      </div>
    </main>
  );
}
