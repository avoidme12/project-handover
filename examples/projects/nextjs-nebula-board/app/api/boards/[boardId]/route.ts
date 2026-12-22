import { NextResponse } from "next/server";
import { getBoard, tasksForBoard } from "@/lib/boards";

export async function GET(
  request: Request,
  { params }: { params: { boardId: string } },
) {
  const board = getBoard(params.boardId);
  if (!board) {
    return NextResponse.json(
      { error: "Доска не найдена", code: "board_not_found" },
      { status: 404 },
    );
  }
  const { searchParams } = new URL(request.url);
  const tasks = searchParams.get("withTasks") === "0" ? [] : tasksForBoard(board.id);
  return NextResponse.json({ board, tasks });
}

export async function PATCH(
  request: Request,
  { params }: { params: { boardId: string } },
) {
  const board = getBoard(params.boardId);
  if (!board) {
    return NextResponse.json(
      { error: "Доска не найдена", code: "board_not_found" },
      { status: 404 },
    );
  }
  let patch: { title?: string; description?: string; archived?: boolean };
  try {
    patch = (await request.json()) as { title?: string; description?: string; archived?: boolean };
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  const updated = {
    ...board,
    title: patch.title?.trim() || board.title,
    description: patch.description ?? board.description,
    archived: patch.archived ?? board.archived,
    updatedAt: new Date().toISOString(),
  };
  return NextResponse.json({ board: updated });
}

export async function DELETE(
  _request: Request,
  { params }: { params: { boardId: string } },
) {
  const board = getBoard(params.boardId);
  if (!board) {
    return NextResponse.json(
      { error: "Доска не найдена", code: "board_not_found" },
      { status: 404 },
    );
  }
  return NextResponse.json({ ok: true, archived: board.id });
}
