import { tasks } from "@/lib/mock-data";
import type { Subtask, Task, TaskPriority, TaskStatus } from "@/lib/types";
import { priorityWeight } from "@/lib/format";

export function getTask(taskId: string): Task | undefined {
  return tasks.find((task) => task.id === taskId);
}

export function getTasksByBoardAndTask(
  boardId: string,
  taskId: string,
): Task | undefined {
  return tasks.find((task) => task.id === taskId && task.boardId === boardId);
}

export function sortTasksByPriority(list: Task[]): Task[] {
  return [...list].sort((a, b) => priorityWeight(b.priority) - priorityWeight(a.priority));
}

export function sortTasksByDueDate(list: Task[]): Task[] {
  return [...list].sort((a, b) => {
    if (!a.dueDate && !b.dueDate) {
      return 0;
    }
    if (!a.dueDate) {
      return 1;
    }
    if (!b.dueDate) {
      return -1;
    }
    return a.dueDate.localeCompare(b.dueDate);
  });
}

export function filterTasks(
  list: Task[],
  options: {
    status?: TaskStatus;
    priority?: TaskPriority;
    assignee?: string;
    query?: string;
    label?: string;
  },
): Task[] {
  const query = options.query?.trim().toLowerCase() ?? "";
  return list.filter((task) => {
    if (options.status && task.status !== options.status) {
      return false;
    }
    if (options.priority && task.priority !== options.priority) {
      return false;
    }
    if (options.assignee && task.assignee !== options.assignee) {
      return false;
    }
    if (options.label && !task.labels.includes(options.label)) {
      return false;
    }
    if (query) {
      const haystack = `${task.title} ${task.description} ${task.labels.join(" ")}`.toLowerCase();
      if (!haystack.includes(query)) {
        return false;
      }
    }
    return true;
  });
}

export function taskCompletion(task: Task): number {
  if (task.subtasks.length === 0) {
    return task.status === "done" ? 100 : 0;
  }
  const done = task.subtasks.filter((subtask) => subtask.done).length;
  return Math.round((done / task.subtasks.length) * 100);
}

export function toggleSubtask(task: Task, subtaskId: string): Task {
  return {
    ...task,
    subtasks: task.subtasks.map((subtask) =>
      subtask.id === subtaskId ? { ...subtask, done: !subtask.done } : subtask,
    ),
  };
}

export function addSubtask(task: Task, title: string): Task {
  const subtask: Subtask = {
    id: `st-local-${task.subtasks.length + 1}`,
    title,
    done: false,
  };
  return { ...task, subtasks: [...task.subtasks, subtask] };
}

export function moveTaskToStatus(task: Task, status: TaskStatus): Task {
  if (task.status === status) {
    return task;
  }
  return { ...task, status };
}

export function nextPriority(priority: TaskPriority): TaskPriority {
  const order: TaskPriority[] = ["low", "medium", "high", "urgent"];
  const index = order.indexOf(priority);
  return order[Math.min(order.length - 1, index + 1)];
}

export function collectLabels(list: Task[]): string[] {
  const labels = new Set<string>();
  for (const task of list) {
    for (const label of task.labels) {
      labels.add(label);
    }
  }
  return Array.from(labels).sort();
}

export function workloadByAssignee(list: Task[]): Record<string, number> {
  const workload: Record<string, number> = {};
  for (const task of list) {
    if (task.status === "done") {
      continue;
    }
    const key = task.assignee ?? "Не назначено";
    workload[key] = (workload[key] ?? 0) + task.estimateHours;
  }
  return workload;
}

export function serializeTask(task: Task): string {
  return JSON.stringify({
    id: task.id,
    boardId: task.boardId,
    title: task.title,
    status: task.status,
    priority: task.priority,
    assignee: task.assignee,
    dueDate: task.dueDate,
    labels: task.labels,
  });
}

export function parseTaskDraft(raw: string): Partial<Task> | null {
  try {
    const value = JSON.parse(raw) as Partial<Task>;
    if (typeof value.title !== "string" || value.title.trim().length === 0) {
      return null;
    }
    return value;
  } catch {
    return null;
  }
}
