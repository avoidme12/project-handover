import { NextResponse } from "next/server";
import { getTask } from "@/lib/tasks";
import type { Task } from "@/lib/types";

export async function GET(
  _request: Request,
  { params }: { params: { taskId: string } },
) {
  const task = getTask(params.taskId);
  if (!task) {
    return NextResponse.json(
      { error: "Задача не найдена", code: "task_not_found" },
      { status: 404 },
    );
  }
  return NextResponse.json({ task });
}

export async function PATCH(
  request: Request,
  { params }: { params: { taskId: string } },
) {
  const task = getTask(params.taskId);
  if (!task) {
    return NextResponse.json(
      { error: "Задача не найдена", code: "task_not_found" },
      { status: 404 },
    );
  }
  let patch: Partial<Task>;
  try {
    patch = (await request.json()) as Partial<Task>;
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  const updated: Task = {
    ...task,
    title: patch.title?.trim() || task.title,
    description: patch.description ?? task.description,
    status: patch.status ?? task.status,
    priority: patch.priority ?? task.priority,
    assignee: patch.assignee === undefined ? task.assignee : patch.assignee,
    labels: patch.labels ?? task.labels,
    dueDate: patch.dueDate === undefined ? task.dueDate : patch.dueDate,
  };
  return NextResponse.json({ task: updated });
}

export async function DELETE(
  _request: Request,
  { params }: { params: { taskId: string } },
) {
  const task = getTask(params.taskId);
  if (!task) {
    return NextResponse.json(
      { error: "Задача не найдена", code: "task_not_found" },
      { status: 404 },
    );
  }
  return NextResponse.json({ ok: true, deleted: task.id });
}
