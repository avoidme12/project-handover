"use client";

import Link from "next/link";
import { boards } from "@/lib/mock-data";

export default function LegacyIndexPage() {
  return (
    <main className="page-shell">
      <div className="eyebrow">Архив</div>
      <h1>Старые адреса досок</h1>
      <p className="muted">
        Эти ссылки сохранены для совместимости. Новые доски открываются в пространствах.
      </p>
      <div className="feature-grid">
        {boards.map((board) => (
          <article className="card" key={board.id}>
            <h3>{board.title}</h3>
            <div className="toolbar-group">
              <Link className="btn btn-secondary btn-sm" href={`/legacy/board/${board.id}`}>
                /legacy/board/{board.id}
              </Link>
              <Link
                className="btn btn-ghost btn-sm"
                href={`/workspaces/${board.workspaceId}/boards/${board.id}`}
              >
                Современный адрес
              </Link>
            </div>
          </article>
        ))}
      </div>
    </main>
  );
}
