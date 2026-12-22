"use client";

import Link from "next/link";
import { useState } from "react";
import { useParams } from "next/navigation";
import { findBoardInWorkspace } from "@/lib/boards";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";

export default function BoardSettingsPage() {
  const params = useParams<{ workspaceId: string; boardId: string }>();
  const board = findBoardInWorkspace(params.workspaceId, params.boardId);
  const [title, setTitle] = useState(board?.title ?? "");
  const [description, setDescription] = useState(board?.description ?? "");
  const [saved, setSaved] = useState(false);

  if (!board) {
    return (
      <EmptyState
        title="Доска не найдена"
        description="Настройки недоступны для несуществующей доски."
        action={
          <Link className="btn btn-secondary btn-md" href="/workspaces">
            К пространствам
          </Link>
        }
      />
    );
  }

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">Настройки доски</div>
          <h1>{board.title}</h1>
        </div>
        <Link
          className="btn btn-secondary btn-md"
          href={`/workspaces/${params.workspaceId}/boards/${params.boardId}`}
        >
          К доске
        </Link>
      </div>
      <div className="card">
        <label className="field">
          <span>Название</span>
          <input
            className="input"
            value={title}
            onChange={(event) => {
              setTitle(event.target.value);
              setSaved(false);
            }}
          />
        </label>
        <label className="field">
          <span>Описание</span>
          <textarea
            className="textarea"
            rows={4}
            value={description}
            onChange={(event) => {
              setDescription(event.target.value);
              setSaved(false);
            }}
          />
        </label>
        <label className="field">
          <span>Лимит колонки «В работе»</span>
          <input className="input" type="number" defaultValue={4} min={1} max={20} />
        </label>
        <div className="toolbar-group">
          <Button onClick={() => setSaved(true)}>Сохранить изменения</Button>
          {saved ? <span className="muted small">Изменения сохранены локально.</span> : null}
        </div>
      </div>
      <div className="card" style={{ marginTop: 16 }}>
        <h3>Архивирование</h3>
        <p className="muted small">
          Архивирование скрывает доску из списка, но сохраняет задачи и историю.
        </p>
        <Button variant="danger" size="sm" disabled>
          Архивировать доску
        </Button>
      </div>
    </>
  );
}
