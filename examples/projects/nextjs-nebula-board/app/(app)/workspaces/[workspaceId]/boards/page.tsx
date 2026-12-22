"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { getWorkspace, listBoards, boardSummary, estimateBoardEffort } from "@/lib/boards";
import { formatHours } from "@/lib/format";
import { Badge } from "@/components/ui/badge";

export default function BoardsPage() {
  const params = useParams<{ workspaceId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  if (!workspace) {
    return <p className="muted">Пространство не найдено.</p>;
  }
  const boards = listBoards(workspace.id);

  return (
    <>
      <div className="page-head">
        <div>
          <h1>Доски пространства</h1>
          <p className="muted">Всего досок: {boards.length}</p>
        </div>
        <Link
          className="btn btn-secondary btn-md"
          href={`/workspaces/${workspace.id}/boards/board-1`}
        >
          Открыть основную доску
        </Link>
      </div>
      <div className="feature-grid">
        {boards.map((board) => (
          <article className="card" key={board.id}>
            <div className="task-card-top">
              <Badge tone="purple">доска</Badge>
              <span className="muted small">{formatHours(estimateBoardEffort(board.id))}</span>
            </div>
            <h3>{board.title}</h3>
            <p className="muted small">{board.description}</p>
            <p className="small">{boardSummary(board)}</p>
            <div className="toolbar-group">
              <Link
                className="btn btn-primary btn-sm"
                href={`/workspaces/${workspace.id}/boards/${board.id}`}
              >
                Открыть
              </Link>
              <Link
                className="btn btn-ghost btn-sm"
                href={`/workspaces/${workspace.id}/boards/${board.id}/settings`}
              >
                Настройки
              </Link>
              <Link className="btn btn-ghost btn-sm" href={`/legacy/board/${board.id}`}>
                Legacy
              </Link>
            </div>
          </article>
        ))}
      </div>
    </>
  );
}
