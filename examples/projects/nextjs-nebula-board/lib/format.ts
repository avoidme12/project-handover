import { format, formatDistanceToNowStrict, isPast, parseISO } from "date-fns";
import { ru } from "date-fns/locale";
import type { TaskPriority, TaskStatus } from "@/lib/types";

export function formatDate(value: string | null): string {
  if (!value) {
    return "Без срока";
  }
  return format(parseISO(value), "d MMM yyyy", { locale: ru });
}

export function formatRelative(value: string): string {
  return formatDistanceToNowStrict(parseISO(value), { locale: ru, addSuffix: true });
}

export function isOverdue(value: string | null): boolean {
  if (!value) {
    return false;
  }
  return isPast(parseISO(value));
}

export function statusLabel(status: TaskStatus): string {
  switch (status) {
    case "backlog":
      return "Бэклог";
    case "todo":
      return "К выполнению";
    case "in_progress":
      return "В работе";
    case "review":
      return "Ревью";
    case "blocked":
      return "Заблокировано";
    case "done":
      return "Готово";
  }
}

export function priorityLabel(priority: TaskPriority): string {
  switch (priority) {
    case "low":
      return "Низкий";
    case "medium":
      return "Средний";
    case "high":
      return "Высокий";
    case "urgent":
      return "Срочный";
  }
}

export function priorityWeight(priority: TaskPriority): number {
  const weights: Record<TaskPriority, number> = {
    low: 1,
    medium: 2,
    high: 3,
    urgent: 4,
  };
  return weights[priority];
}

export function initials(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((part) => part[0]?.toUpperCase() ?? "")
    .join("");
}

export function pluralizeTasks(count: number): string {
  const mod10 = count % 10;
  const mod100 = count % 100;
  if (mod10 === 1 && mod100 !== 11) {
    return `${count} задача`;
  }
  if (mod10 >= 2 && mod10 <= 4 && (mod100 < 12 || mod100 > 14)) {
    return `${count} задачи`;
  }
  return `${count} задач`;
}

export function formatHours(hours: number): string {
  if (hours <= 0) {
    return "Без оценки";
  }
  if (hours === 1) {
    return "1 час";
  }
  if (hours < 5) {
    return `${hours} часа`;
  }
  return `${hours} часов`;
}

export function truncate(text: string, length: number): string {
  if (text.length <= length) {
    return text;
  }
  return `${text.slice(0, Math.max(0, length - 1)).trimEnd()}…`;
}
