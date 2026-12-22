import { NextResponse } from "next/server";
import { listBoards } from "@/lib/boards";

export async function GET(request: Request) {
  const { searchParams } = new URL(request.url);
  const workspaceId = searchParams.get("workspaceId") ?? undefined;
  const boards = listBoards(workspaceId);
  return NextResponse.json({ boards });
}

export async function POST(request: Request) {
  let body: { title?: string; workspaceId?: string };
  try {
    body = (await request.json()) as { title?: string; workspaceId?: string };
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  if (!body.title?.trim() || !body.workspaceId?.trim()) {
    return NextResponse.json(
      { error: "Нужны поля title и workspaceId", code: "validation_error" },
      { status: 422 },
    );
  }
  return NextResponse.json(
    {
      board: {
        id: `board-${Date.now()}`,
        workspaceId: body.workspaceId,
        title: body.title.trim(),
        description: "",
        createdAt: new Date().toISOString(),
        updatedAt: new Date().toISOString(),
        archived: false,
        columns: [
          { id: "col-backlog", title: "Бэклог", status: "backlog", limit: null },
          { id: "col-todo", title: "К выполнению", status: "todo", limit: null },
          { id: "col-done", title: "Готово", status: "done", limit: null },
        ],
      },
    },
    { status: 201 },
  );
}
