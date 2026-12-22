"use client";

import Link from "next/link";
import { useParams, useRouter } from "next/navigation";
import { getTasksByBoardAndTask } from "@/lib/tasks";
import { ModalShell } from "@/components/ui/modal-shell";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatDate, priorityLabel, statusLabel } from "@/lib/format";

export default function TaskModalPage() {
  const router = useRouter();
  const params = useParams<{ workspaceId: string; boardId: string; taskId: string }>();
  const task = getTasksByBoardAndTask(params.boardId, params.taskId);
  const close = () => router.back();

  if (!task) {
    return (
      <ModalShell title="Задача не найдена" onClose={close}>
        <p className="muted">Возможно, задача была удалена.</p>
      </ModalShell>
    );
  }

  return (
    <ModalShell
      title={task.title}
      subtitle={`${statusLabel(task.status)} · ${priorityLabel(task.priority)}`}
      onClose={close}
      footer={
        <>
          <Link
            className="btn btn-secondary btn-sm"
            href={`/workspaces/${params.workspaceId}/boards/${params.boardId}/tasks/${task.id}`}
          >
            Открыть полностью
          </Link>
          <Button size="sm" onClick={close}>
            Закрыть
          </Button>
        </>
      }
    >
      <p>{task.description || "Описание не заполнено."}</p>
      <div className="task-meta">
        <Badge tone="blue">{task.assignee ?? "Не назначено"}</Badge>
        <Badge tone="neutral">{formatDate(task.dueDate)}</Badge>
      </div>
      {task.subtasks.length > 0 ? (
        <ul className="subtask-list">
          {task.subtasks.map((subtask) => (
            <li key={subtask.id}>
              {subtask.done ? "✓" : "○"} {subtask.title}
            </li>
          ))}
        </ul>
      ) : (
        <p className="muted small">Подзадач нет.</p>
      )}
    </ModalShell>
  );
}
