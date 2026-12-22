"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { TaskBoard } from "@/components/task-board";
import { findBoardInWorkspace, boardProgress, tasksForBoard, overdueTasks } from "@/lib/boards";
import { getWorkspace } from "@/lib/boards";
import { EmptyState } from "@/components/ui/spinner";
import { Badge } from "@/components/ui/badge";

export default function BoardPage() {
  const params = useParams<{ workspaceId: string; boardId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  const board = findBoardInWorkspace(params.workspaceId, params.boardId);

  if (!workspace || !board) {
    return (
      <EmptyState
        title="Доска не найдена"
        description="Возможно, доска архивирована или находится в другом пространстве."
        action={
          <Link className="btn btn-secondary btn-md" href="/workspaces">
            К пространствам
          </Link>
        }
      />
    );
  }

  const boardTasks = tasksForBoard(board.id);
  const overdue = overdueTasks(board.id);

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">{workspace.name}</div>
          <h1>{board.title}</h1>
          <p className="muted">{board.description}</p>
        </div>
        <div className="toolbar-group">
          <Badge tone={overdue.length > 0 ? "red" : "green"}>
            {overdue.length > 0 ? `${overdue.length} просрочено` : "без просрочек"}
          </Badge>
          <Badge tone="blue">{boardProgress(board.id)}% готово</Badge>
          <Link
            className="btn btn-secondary btn-sm"
            href={`/workspaces/${workspace.id}/boards/${board.id}/settings`}
          >
            Настройки доски
          </Link>
        </div>
      </div>
      <TaskBoard board={board} initialTasks={boardTasks} />
    </>
  );
}
