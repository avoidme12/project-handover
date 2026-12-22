"use client";

import Link from "next/link";
import { useState } from "react";
import { workspaces, boards } from "@/lib/mock-data";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ModalShell } from "@/components/ui/modal-shell";

export default function WorkspacesPage() {
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const [items, setItems] = useState(workspaces);

  const create = () => {
    const trimmed = name.trim();
    if (!trimmed) {
      return;
    }
    setItems((current) => [
      ...current,
      {
        id: `ws-local-${current.length + 1}`,
        name: trimmed,
        slug: trimmed.toLowerCase().replace(/\s+/g, "-"),
        plan: "free",
        createdAt: new Date().toISOString(),
        boards: [],
        members: workspaces[0].members.slice(0, 1),
      },
    ]);
    setName("");
    setCreating(false);
  };

  return (
    <main className="page-shell">
      <div className="page-head">
        <div>
          <div className="eyebrow">Пространства</div>
          <h1>Мои пространства</h1>
          <p className="muted">Каждое пространство объединяет доски и участников команды.</p>
        </div>
        <Button onClick={() => setCreating(true)}>Новое пространство</Button>
      </div>

      <div className="feature-grid">
        {items.map((workspace) => {
          const workspaceBoards = boards.filter((board) => board.workspaceId === workspace.id);
          return (
            <article className="card" key={workspace.id}>
              <div className="task-card-top">
                <Badge tone={workspace.plan === "free" ? "neutral" : "green"}>
                  {workspace.plan}
                </Badge>
                <Badge tone="blue">{workspace.members.length} участников</Badge>
              </div>
              <h3>{workspace.name}</h3>
              <p className="muted small">
                Досок: {workspaceBoards.length}. Слаг: {workspace.slug}.
              </p>
              <div className="toolbar-group">
                <Link className="btn btn-secondary btn-sm" href={`/workspaces/${workspace.id}`}>
                  Открыть
                </Link>
                <Link
                  className="btn btn-ghost btn-sm"
                  href={`/legacy/index?id=${workspace.slug}`}
                >
                  Старый адрес
                </Link>
              </div>
            </article>
          );
        })}
      </div>

      {creating ? (
        <ModalShell
          title="Новое пространство"
          onClose={() => setCreating(false)}
          footer={
            <>
              <Button variant="ghost" onClick={() => setCreating(false)}>
                Отмена
              </Button>
              <Button onClick={create}>Создать</Button>
            </>
          }
        >
          <label className="field">
            <span>Название</span>
            <input
              className="input"
              value={name}
              onChange={(event) => setName(event.target.value)}
              autoFocus
            />
          </label>
        </ModalShell>
      ) : null}
    </main>
  );
}
