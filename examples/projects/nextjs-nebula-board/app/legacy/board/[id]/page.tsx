"use client";

import Link from "next/link";
import { useState } from "react";
import { useParams } from "next/navigation";
import { getBoardByLegacyId, tasksForBoard } from "@/lib/boards";
import { legacyBoardUrl, boardToLegacyPayload, migratedTaskCount } from "@/lib/legacy-sync";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";
import type { Task } from "@/lib/types";
import { formatDate } from "@/lib/format";

export default function LegacyBoardPage() {
  const params = useParams<{ id: string }>();
  const board = getBoardByLegacyId(params.id);
  const [tasks, setTasks] = useState<Task[]>(board ? tasksForBoard(board.id) : []);
  const [syncing, setSyncing] = useState(false);
  const [syncMessage, setSyncMessage] = useState("");

  if (!board) {
    return (
      <main className="page-shell">
        <EmptyState
          title="Старая доска не найдена"
          description="Проверьте идентификатор или откройте современную версию."
          action={
            <Link className="btn btn-secondary btn-md" href="/dashboard">
              На главную
            </Link>
          }
        />
      </main>
    );
  }

  const payload = boardToLegacyPayload(board, tasks);

  const sync = async () => {
    setSyncing(true);
    setSyncMessage("");
    try {
      const response = await fetch("/api/legacy/sync", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ boardId: board.id }),
      });
      const data = (await response.json()) as { synced?: number; error?: string };
      if (!response.ok) {
        setSyncMessage(data.error ?? "Не удалось синхронизировать доску.");
      } else {
        setSyncMessage(`Синхронизировано задач: ${data.synced ?? migratedTaskCount(payload)}.`);
      }
    } catch {
      setSyncMessage("Сервер синхронизации недоступен.");
    } finally {
      setSyncing(false);
    }
  };

  const moveLegacy = (taskId: string) => {
    setTasks((current) =>
      current.map((task) =>
        task.id === taskId
          ? { ...task, status: task.status === "done" ? "todo" : "done" }
          : task,
      ),
    );
  };

  return (
    <>
      <header className="site-header">
        <Link className="brand" href="/">
          <span className="brand-mark">N</span>
          <span>Nebula Board · legacy</span>
        </Link>
        <span className="muted small">Устаревший интерфейс, {legacyBoardUrl(board.id)}</span>
      </header>
      <main className="page-shell">
        <div className="page-head">
          <div>
            <div className="eyebrow">Старая версия доски</div>
            <h1>{board.title}</h1>
            <p className="muted">{board.description}</p>
          </div>
          <div className="toolbar-group">
            <Link
              className="btn btn-secondary btn-sm"
              href={`/workspaces/${board.workspaceId}/boards/${board.id}`}
            >
              Новая версия
            </Link>
            <Button size="sm" loading={syncing} onClick={sync}>
              Синхронизировать
            </Button>
          </div>
        </div>

        {syncMessage ? <div className="banner">{syncMessage}</div> : null}

        <div className="board-columns">
          {payload.board.columns.map((column) => {
            const columnTasks = tasks.filter((task) => {
              const legacyStatus = task.status === "in_progress" ? "doing" : task.status;
              return legacyStatus === column.key;
            });
            return (
              <section className="board-column" key={column.key}>
                <header className="column-header">
                  <h3>{column.label}</h3>
                  <Badge tone="neutral">{columnTasks.length}</Badge>
                </header>
                <div className="column-body">
                  {columnTasks.length === 0 ? (
                    <div className="column-empty">Пусто</div>
                  ) : (
                    columnTasks.map((task) => (
                      <article className="task-card" key={task.id}>
                        <Link
                          className="task-title"
                          href={`/legacy/board/${board.id}/task/${task.id}`}
                        >
                          {task.title}
                        </Link>
                        <div className="task-meta">
                          <span>{formatDate(task.dueDate)}</span>
                          <span>{task.assignee ?? "не назначен"}</span>
                        </div>
                        <button
                          type="button"
                          className="add-task-btn"
                          onClick={() => moveLegacy(task.id)}
                        >
                          {task.status === "done" ? "Вернуть в работу" : "Отметить готовой"}
                        </button>
                      </article>
                    ))
                  )}
                </div>
              </section>
            );
          })}
        </div>
      </main>
    </>
  );
}
