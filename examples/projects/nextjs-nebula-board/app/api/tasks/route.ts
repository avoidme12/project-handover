import { NextResponse } from "next/server";
import { getBoard, tasksForBoard } from "@/lib/boards";
import { tasks } from "@/lib/mock-data";
import type { Task, TaskPriority, TaskStatus } from "@/lib/types";

const statuses: TaskStatus[] = ["backlog", "todo", "in_progress", "review", "blocked", "done"];
const priorities: TaskPriority[] = ["low", "medium", "high", "urgent"];

export async function GET(request: Request) {
  const { searchParams } = new URL(request.url);
  const boardId = searchParams.get("boardId");
  if (!boardId) {
    return NextResponse.json({ tasks });
  }
  return NextResponse.json({ tasks: tasksForBoard(boardId) });
}

export async function POST(request: Request) {
  let body: {
    boardId?: string;
    title?: string;
    status?: string;
    priority?: string;
    assignee?: string | null;
  };
  try {
    body = (await request.json()) as typeof body;
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  if (!body.boardId || !getBoard(body.boardId)) {
    return NextResponse.json(
      { error: "Доска не найдена", code: "board_not_found" },
      { status: 404 },
    );
  }
  const title = body.title?.trim();
  if (!title) {
    return NextResponse.json(
      { error: "Поле title обязательно", code: "title_required" },
      { status: 422 },
    );
  }
  const status = statuses.includes(body.status as TaskStatus)
    ? (body.status as TaskStatus)
    : "backlog";
  const priority = priorities.includes(body.priority as TaskPriority)
    ? (body.priority as TaskPriority)
    : "medium";
  const task: Task = {
    id: `task-${Date.now()}`,
    boardId: body.boardId,
    title,
    description: "",
    status,
    priority,
    assignee: body.assignee ?? null,
    labels: [],
    createdAt: new Date().toISOString(),
    dueDate: null,
    estimateHours: 0,
    subtasks: [],
  };
  return NextResponse.json({ task }, { status: 201 });
}
