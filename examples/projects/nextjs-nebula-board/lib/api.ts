import type { Board, Task, Workspace } from "@/lib/types";

export interface ApiErrorBody {
  error: string;
  code: string;
}

export class ApiError extends Error {
  status: number;
  code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

async function request<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: {
      "Content-Type": "application/json",
      ...(init?.headers ?? {}),
    },
  });
  if (!response.ok) {
    let body: ApiErrorBody | null = null;
    try {
      body = (await response.json()) as ApiErrorBody;
    } catch {
      body = null;
    }
    throw new ApiError(
      response.status,
      body?.code ?? "unknown_error",
      body?.error ?? `Запрос завершился с кодом ${response.status}`,
    );
  }
  return (await response.json()) as T;
}

export function fetchWorkspaces(): Promise<{ workspaces: Workspace[] }> {
  return request<{ workspaces: Workspace[] }>("/api/workspaces");
}

export function fetchBoards(workspaceId?: string): Promise<{ boards: Board[] }> {
  const query = workspaceId ? `?workspaceId=${encodeURIComponent(workspaceId)}` : "";
  return request<{ boards: Board[] }>(`/api/boards${query}`);
}

export function fetchTasks(boardId: string): Promise<{ tasks: Task[] }> {
  return request<{ tasks: Task[] }>(`/api/tasks?boardId=${encodeURIComponent(boardId)}`);
}

export function createTask(boardId: string, title: string): Promise<{ task: Task }> {
  return request<{ task: Task }>("/api/tasks", {
    method: "POST",
    body: JSON.stringify({ boardId, title, status: "backlog", priority: "medium" }),
  });
}

export function updateTask(taskId: string, patch: Partial<Task>): Promise<{ task: Task }> {
  return request<{ task: Task }>(`/api/tasks/${encodeURIComponent(taskId)}`, {
    method: "PATCH",
    body: JSON.stringify(patch),
  });
}

export function deleteTask(taskId: string): Promise<{ ok: true }> {
  return request<{ ok: true }>(`/api/tasks/${encodeURIComponent(taskId)}`, {
    method: "DELETE",
  });
}

export function updateBoard(boardId: string, patch: Partial<Board>): Promise<{ board: Board }> {
  return request<{ board: Board }>(`/api/boards/${encodeURIComponent(boardId)}`, {
    method: "PATCH",
    body: JSON.stringify(patch),
  });
}

export function fetchLegacyBoard(id: string): Promise<{ board: Board; tasks: Task[] }> {
  return request<{ board: Board; tasks: Task[] }>(`/api/boards/${encodeURIComponent(id)}?legacy=1`);
}

export function syncLegacyBoard(id: string): Promise<{ synced: number; boardId: string }> {
  return request<{ synced: number; boardId: string }>("/api/legacy/sync", {
    method: "POST",
    body: JSON.stringify({ boardId: id }),
  });
}

export function checkHealth(): Promise<{ status: string; uptimeSeconds: number }> {
  return request<{ status: string; uptimeSeconds: number }>("/api/health");
}

export function errorMessage(error: unknown): string {
  if (error instanceof ApiError) {
    return `${error.message} (${error.code})`;
  }
  if (error instanceof Error) {
    return error.message;
  }
  return "Неизвестная ошибка";
}
