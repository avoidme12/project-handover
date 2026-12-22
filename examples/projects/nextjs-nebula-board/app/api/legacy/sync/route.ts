import { NextResponse } from "next/server";
import { getBoardByLegacyId, tasksForBoard } from "@/lib/boards";
import { boardToLegacyPayload } from "@/lib/legacy-sync";

export async function POST(request: Request) {
  let body: { boardId?: string };
  try {
    body = (await request.json()) as { boardId?: string };
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  if (!body.boardId) {
    return NextResponse.json(
      { error: "Поле boardId обязательно", code: "board_id_required" },
      { status: 422 },
    );
  }
  const board = getBoardByLegacyId(body.boardId);
  if (!board) {
    return NextResponse.json(
      { error: "Доска не найдена", code: "board_not_found" },
      { status: 404 },
    );
  }
  const tasks = tasksForBoard(board.id);
  const payload = boardToLegacyPayload(board, tasks);
  return NextResponse.json({
    synced: payload.cards.length,
    boardId: board.id,
    columns: payload.board.columns.length,
  });
}
