"use client";

import { useState } from "react";
import { useParams } from "next/navigation";
import { getWorkspace } from "@/lib/boards";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";

export default function WorkspaceSettingsPage() {
  const params = useParams<{ workspaceId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  const [name, setName] = useState(workspace?.name ?? "");
  const [slug, setSlug] = useState(workspace?.slug ?? "");
  const [weekStart, setWeekStart] = useState("monday");
  const [digest, setDigest] = useState(true);
  const [notice, setNotice] = useState("");

  if (!workspace) {
    return <EmptyState title="Пространство не найдено" description="Проверьте адрес." />;
  }

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">Настройки</div>
          <h1>{workspace.name}</h1>
        </div>
      </div>

      <div className="card">
        <h3>Основные сведения</h3>
        <label className="field">
          <span>Название пространства</span>
          <input className="input" value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        <label className="field">
          <span>Слаг в адресе</span>
          <input className="input" value={slug} onChange={(event) => setSlug(event.target.value)} />
        </label>
        <div className="toolbar-group">
          <label className="field" style={{ marginBottom: 0 }}>
            <span>Начало недели</span>
            <select
              className="select"
              value={weekStart}
              onChange={(event) => setWeekStart(event.target.value)}
            >
              <option value="monday">Понедельник</option>
              <option value="sunday">Воскресенье</option>
            </select>
          </label>
          <label className="toolbar-group" style={{ marginTop: 18 }}>
            <input
              type="checkbox"
              checked={digest}
              onChange={(event) => setDigest(event.target.checked)}
            />
            <span className="small muted">Еженедельная сводка на почту</span>
          </label>
        </div>
        <Button
          onClick={() =>
            setNotice(
              `Черновик настроек: ${name.trim() || "без названия"} / ${slug.trim() || "без слага"}.`,
            )
          }
        >
          Сохранить
        </Button>
        {notice ? <p className="muted small">{notice}</p> : null}
      </div>

      <div className="card" style={{ marginTop: 16 }}>
        <h3>Опасная зона</h3>
        <p className="muted small">
          Удаление пространства необратимо. В демо-режиме действие отключено.
        </p>
        <Button variant="danger" size="sm" disabled>
          Удалить пространство
        </Button>
      </div>
    </>
  );
}
