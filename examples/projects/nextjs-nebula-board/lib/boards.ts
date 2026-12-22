import { boards, tasks, workspaces } from "@/lib/mock-data";
import type { Board, BoardColumn, Task, Workspace } from "@/lib/types";

export function listWorkspaces(): Workspace[] {
  return workspaces;
}

export function getWorkspace(idOrSlug: string): Workspace | undefined {
  return workspaces.find(
    (workspace) => workspace.id === idOrSlug || workspace.slug === idOrSlug,
  );
}

export function listBoards(workspaceId?: string): Board[] {
  if (!workspaceId) {
    return boards.filter((board) => !board.archived);
  }
  return boards.filter(
    (board) =>
      !board.archived &&
      (board.workspaceId === workspaceId ||
        board.workspaceId === getWorkspace(workspaceId)?.id),
  );
}

export function getBoard(boardId: string): Board | undefined {
  return boards.find((board) => board.id === boardId && !board.archived);
}

export function getBoardByLegacyId(id: string): Board | undefined {
  const normalized = id.replace(/^board-/, "");
  return boards.find(
    (board) => board.id === id || board.id === `board-${normalized}` || board.title === id,
  );
}

export function tasksForBoard(boardId: string): Task[] {
  return tasks.filter((task) => task.boardId === boardId);
}

export function tasksForColumn(boardId: string, status: BoardColumn["status"]): Task[] {
  return tasksForBoard(boardId).filter((task) => task.status === status);
}

export function groupTasksByStatus(board: Board): Record<string, Task[]> {
  const grouped: Record<string, Task[]> = {};
  for (const column of board.columns) {
    grouped[column.status] = tasksForColumn(board.id, column.status);
  }
  return grouped;
}

export function boardProgress(boardId: string): number {
  const boardTasks = tasksForBoard(boardId);
  if (boardTasks.length === 0) {
    return 0;
  }
  const done = boardTasks.filter((task) => task.status === "done").length;
  return Math.round((done / boardTasks.length) * 100);
}

export function columnLoad(board: Board, status: BoardColumn["status"]): {
  count: number;
  limit: number | null;
  exceeded: boolean;
} {
  const column = board.columns.find((item) => item.status === status);
  const count = tasksForColumn(board.id, status).length;
  const limit = column?.limit ?? null;
  return {
    count,
    limit,
    exceeded: limit !== null && count > limit,
  };
}

export function boardSummary(board: Board): string {
  const count = tasksForBoard(board.id).length;
  const progress = boardProgress(board.id);
  return `${count} задач, прогресс ${progress}%`;
}

export function assignableMembers(workspaceId: string): string[] {
  const workspace = getWorkspace(workspaceId);
  if (!workspace) {
    return [];
  }
  return workspace.members
    .filter((member) => member.role !== "viewer")
    .map((member) => member.name);
}

export function findBoardInWorkspace(
  workspaceId: string,
  boardId: string,
): Board | undefined {
  const board = getBoard(boardId);
  if (!board) {
    return undefined;
  }
  const workspace = getWorkspace(workspaceId);
  if (!workspace) {
    return undefined;
  }
  return board.workspaceId === workspace.id ? board : undefined;
}

export function estimateBoardEffort(boardId: string): number {
  return tasksForBoard(boardId).reduce(
    (total, task) => total + task.estimateHours,
    0,
  );
}

export function overdueTasks(boardId: string): Task[] {
  const now = new Date("2024-05-22T00:00:00.000Z").getTime();
  return tasksForBoard(boardId).filter((task) => {
    if (!task.dueDate || task.status === "done") {
      return false;
    }
    return new Date(`${task.dueDate}T00:00:00.000Z`).getTime() < now;
  });
}
