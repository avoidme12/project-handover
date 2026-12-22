import type { Board, Task, Workspace } from "@/lib/types";

export function slugify(value: string): string {
  const map: Record<string, string> = {
    а: "a", б: "b", в: "v", г: "g", д: "d", е: "e", ё: "e", ж: "zh",
    з: "z", и: "i", й: "y", к: "k", л: "l", м: "m", н: "n", о: "o",
    п: "p", р: "r", с: "s", т: "t", у: "u", ф: "f", х: "h", ц: "ts",
    ч: "ch", ш: "sh", щ: "sch", ъ: "", ы: "y", ь: "", э: "e", ю: "yu", я: "ya",
  };
  return value
    .toLowerCase()
    .split("")
    .map((char) => map[char] ?? char)
    .join("")
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 64);
}

export function workspacePath(workspace: Workspace): string {
  return `/workspaces/${workspace.id}`;
}

export function legacyWorkspacePath(workspace: Workspace): string {
  return `/workspace?id=${workspace.slug}`;
}

export function boardPath(workspace: Workspace, board: Board): string {
  return `/workspaces/${workspace.id}/boards/${board.id}`;
}

export function legacyBoardPath(board: Board): string {
  return `/legacy/board/${board.id}`;
}

export function taskPath(board: Board, task: Task): string {
  return `/workspaces/${board.workspaceId}/boards/${board.id}/tasks/${task.id}`;
}

export function legacyTaskPath(board: Board, task: Task): string {
  return `/legacy/board/${board.id}/task/${task.id}`;
}

export function findWorkspaceBySlug(
  workspaces: Workspace[],
  slug: string,
): Workspace | undefined {
  const normalized = slugify(slug);
  return workspaces.find(
    (workspace) =>
      workspace.slug === slug || slugify(workspace.slug) === normalized,
  );
}
