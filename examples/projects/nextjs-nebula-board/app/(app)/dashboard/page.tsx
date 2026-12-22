"use client";

import Link from "next/link";
import { boards, tasks, workspaces, activity } from "@/lib/mock-data";
import { boardProgress, overdueTasks } from "@/lib/boards";
import { formatRelative } from "@/lib/format";
import { Badge } from "@/components/ui/badge";

export default function DashboardPage() {
  const activeWorkspace = workspaces[0];
  const totalTasks = tasks.length;
  const doneTasks = tasks.filter((task) => task.status === "done").length;
  const blockedTasks = tasks.filter((task) => task.status === "blocked").length;
  const overdue = boards.flatMap((board) => overdueTasks(board.id));

  return (
    <main className="page-shell">
      <div className="page-head">
        <div>
          <div className="eyebrow">Демо-пространство</div>
          <h1>Обзор Nebula Board</h1>
          <p className="muted">
            Сводка по пространству «{activeWorkspace.name}». Данные демонстрационные.
          </p>
        </div>
        <Link className="btn btn-primary btn-md" href="/workspaces">
          Все пространства
        </Link>
      </div>

      <section className="stat-grid">
        <div className="stat-card">
          <b>{totalTasks}</b>
          <span>Всего задач</span>
        </div>
        <div className="stat-card">
          <b>{doneTasks}</b>
          <span>Готово</span>
        </div>
        <div className="stat-card">
          <b>{overdue.length}</b>
          <span>Просрочено</span>
        </div>
        <div className="stat-card">
          <b>{blockedTasks}</b>
          <span>Заблокировано</span>
        </div>
      </section>

      <h2>Доски пространства</h2>
      <div className="feature-grid">
        {boards
          .filter((board) => board.workspaceId === activeWorkspace.id)
          .map((board) => (
            <article className="card" key={board.id}>
              <div className="task-card-top">
                <Badge tone="blue">доска</Badge>
                <Badge tone={boardProgress(board.id) > 50 ? "green" : "amber"}>
                  {boardProgress(board.id)}%
                </Badge>
              </div>
              <h3>{board.title}</h3>
              <p className="muted small">{board.description}</p>
              <Link
                className="link-btn"
                href={`/workspaces/${activeWorkspace.id}/boards/${board.id}`}
              >
                Открыть доску →
              </Link>
            </article>
          ))}
      </div>

      <h2>Последняя активность</h2>
      <div className="card">
        <table className="table">
          <thead>
            <tr>
              <th>Участник</th>
              <th>Действие</th>
              <th>Объект</th>
              <th>Когда</th>
            </tr>
          </thead>
          <tbody>
            {activity.map((entry) => (
              <tr key={entry.id}>
                <td>{entry.actor}</td>
                <td>{entry.action}</td>
                <td>{entry.target}</td>
                <td className="muted">{formatRelative(entry.createdAt)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      <h2>Быстрые ссылки</h2>
      <div className="toolbar-group">
        <Link className="btn btn-secondary btn-sm" href="/workspaces/demo/boards/board-1">
          Доска релиза
        </Link>
        <Link className="btn btn-secondary btn-sm" href="/templates">
          Шаблоны досок
        </Link>
        <Link className="btn btn-secondary btn-sm" href="/legacy/board/1">
          Старая версия доски
        </Link>
        <Link className="btn btn-secondary btn-sm" href="/workspaces/demo/members">
          Участники
        </Link>
      </div>
    </main>
  );
}
