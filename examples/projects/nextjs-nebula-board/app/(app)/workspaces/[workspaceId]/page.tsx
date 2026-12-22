"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { activity, tasks } from "@/lib/mock-data";
import { boardProgress, getWorkspace, listBoards } from "@/lib/boards";
import { formatRelative, pluralizeTasks } from "@/lib/format";
import { Badge } from "@/components/ui/badge";

export default function WorkspaceOverviewPage() {
  const params = useParams<{ workspaceId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  if (!workspace) {
    return null;
  }
  const boards = listBoards(workspace.id);
  const workspaceTasks = tasks.filter((task) =>
    boards.some((board) => board.id === task.boardId),
  );
  const inProgress = workspaceTasks.filter((task) => task.status === "in_progress").length;
  const done = workspaceTasks.filter((task) => task.status === "done").length;

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">Обзор пространства</div>
          <h1>{workspace.name}</h1>
          <p className="muted">
            {pluralizeTasks(workspaceTasks.length)} · участников: {workspace.members.length}
          </p>
        </div>
        <Link className="btn btn-primary btn-md" href={`/workspaces/${workspace.id}/boards`}>
          Все доски
        </Link>
      </div>

      <section className="stat-grid">
        <div className="stat-card">
          <b>{boards.length}</b>
          <span>Досок</span>
        </div>
        <div className="stat-card">
          <b>{inProgress}</b>
          <span>В работе</span>
        </div>
        <div className="stat-card">
          <b>{done}</b>
          <span>Готово</span>
        </div>
        <div className="stat-card">
          <b>{workspace.members.length}</b>
          <span>Участников</span>
        </div>
      </section>

      <h2>Доски</h2>
      <div className="feature-grid">
        {boards.map((board) => (
          <article className="card" key={board.id}>
            <div className="task-card-top">
              <Badge tone="blue">{board.columns.length} колонок</Badge>
              <Badge tone={boardProgress(board.id) > 50 ? "green" : "amber"}>
                {boardProgress(board.id)}%
              </Badge>
            </div>
            <h3>{board.title}</h3>
            <p className="muted small">{board.description}</p>
            <Link
              className="link-btn"
              href={`/workspaces/${workspace.id}/boards/${board.id}`}
            >
              Перейти к доске →
            </Link>
          </article>
        ))}
      </div>

      <h2>Активность</h2>
      <div className="card">
        <ul className="subtask-list">
          {activity.slice(0, 4).map((entry) => (
            <li key={entry.id}>
              <b>{entry.actor}</b> {entry.action} «{entry.target}» —{" "}
              <span className="muted">{formatRelative(entry.createdAt)}</span>
            </li>
          ))}
        </ul>
      </div>
    </>
  );
}
