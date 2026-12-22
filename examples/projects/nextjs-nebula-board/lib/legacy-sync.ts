import type { Board, Task, TaskStatus } from "@/lib/types";

export interface LegacyBoardPayload {
  board: {
    id: string;
    name: string;
    workspace: string;
    columns: Array<{ key: string; label: string; wip?: number }>;
  };
  cards: Array<{
    id: string;
    column: string;
    name: string;
    notes?: string;
    owner?: string;
    tags?: string[];
    deadline?: string;
  }>;
}

const statusMap: Record<string, TaskStatus> = {
  backlog: "backlog",
  todo: "todo",
  doing: "in_progress",
  review: "review",
  blocked: "blocked",
  done: "done",
};

export function mapLegacyStatus(column: string): TaskStatus {
  return statusMap[column.toLowerCase()] ?? "backlog";
}

export function legacyPayloadToBoard(payload: LegacyBoardPayload): Board {
  return {
    id: payload.board.id,
    workspaceId: payload.board.workspace,
    title: payload.board.name,
    description: "Импортировано из старой версии Nebula",
    createdAt: "2024-01-01T00:00:00.000Z",
    updatedAt: new Date().toISOString(),
    archived: false,
    columns: payload.board.columns.map((column) => ({
      id: `legacy-col-${column.key}`,
      title: column.label,
      status: mapLegacyStatus(column.key),
      limit: column.wip ?? null,
    })),
  };
}

export function legacyPayloadToTasks(payload: LegacyBoardPayload): Task[] {
  return payload.cards.map((card) => ({
    id: card.id,
    boardId: payload.board.id,
    title: card.name,
    description: card.notes ?? "",
    status: mapLegacyStatus(card.column),
    priority: card.tags?.includes("urgent") ? "urgent" : "medium",
    assignee: card.owner ?? null,
    labels: card.tags ?? [],
    createdAt: "2024-01-01T00:00:00.000Z",
    dueDate: card.deadline ?? null,
    estimateHours: 0,
    subtasks: [],
  }));
}

export function boardToLegacyPayload(board: Board, tasks: Task[]): LegacyBoardPayload {
  return {
    board: {
      id: board.id,
      name: board.title,
      workspace: board.workspaceId,
      columns: board.columns.map((column) => ({
        key: column.status === "in_progress" ? "doing" : column.status,
        label: column.title,
        wip: column.limit ?? undefined,
      })),
    },
    cards: tasks.map((task) => ({
      id: task.id,
      column: task.status === "in_progress" ? "doing" : task.status,
      name: task.title,
      notes: task.description,
      owner: task.assignee ?? undefined,
      tags: task.labels,
      deadline: task.dueDate ?? undefined,
    })),
  };
}

export function legacyBoardUrl(id: string): string {
  return `/legacy/board/${encodeURIComponent(id)}`;
}

export function legacyTaskUrl(boardId: string, taskId: string): string {
  return `/legacy/board/${encodeURIComponent(boardId)}/task/${encodeURIComponent(taskId)}`;
}

export function migratedTaskCount(payload: LegacyBoardPayload): number {
  return payload.cards.filter((card) => card.name.trim().length > 0).length;
}
