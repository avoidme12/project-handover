export type TaskStatus =
  | "backlog"
  | "todo"
  | "in_progress"
  | "review"
  | "done"
  | "blocked";

export type TaskPriority = "low" | "medium" | "high" | "urgent";

export type MemberRole = "owner" | "admin" | "member" | "viewer";

export interface Subtask {
  id: string;
  title: string;
  done: boolean;
}

export interface Task {
  id: string;
  boardId: string;
  title: string;
  description: string;
  status: TaskStatus;
  priority: TaskPriority;
  assignee: string | null;
  labels: string[];
  createdAt: string;
  dueDate: string | null;
  estimateHours: number;
  subtasks: Subtask[];
}

export interface BoardColumn {
  id: string;
  title: string;
  status: TaskStatus;
  limit: number | null;
}

export interface Board {
  id: string;
  workspaceId: string;
  title: string;
  description: string;
  columns: BoardColumn[];
  createdAt: string;
  updatedAt: string;
  archived: boolean;
}

export interface WorkspaceMember {
  id: string;
  name: string;
  email: string;
  role: MemberRole;
  avatarColor: string;
  joinedAt: string;
}

export interface Workspace {
  id: string;
  name: string;
  slug: string;
  plan: "free" | "team" | "business";
  createdAt: string;
  members: WorkspaceMember[];
  boards: string[];
}

export interface Template {
  id: string;
  name: string;
  description: string;
  columns: BoardColumn[];
  taskTitles: string[];
}

export interface ActivityEntry {
  id: string;
  actor: string;
  action: string;
  target: string;
  createdAt: string;
}

export interface BlogPost {
  slug: string;
  title: string;
  excerpt: string;
  body: string;
  publishedAt: string;
  author: string;
}

export interface PricingPlan {
  id: string;
  name: string;
  monthlyPrice: number;
  seats: string;
  features: string[];
  highlighted: boolean;
}
