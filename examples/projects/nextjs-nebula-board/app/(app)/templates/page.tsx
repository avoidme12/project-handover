"use client";

import { useState } from "react";
import { templates } from "@/lib/mock-data";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ModalShell } from "@/components/ui/modal-shell";

export default function TemplatesPage() {
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const selected = templates.find((template) => template.id === selectedId);

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">Шаблоны</div>
          <h1>Готовые доски для быстрого старта</h1>
          <p className="muted">Выберите шаблон, чтобы создать доску с колонками и первыми задачами.</p>
        </div>
      </div>

      <div className="feature-grid">
        {templates.map((template) => (
          <article className="card" key={template.id}>
            <div className="task-card-top">
              <Badge tone="purple">{template.columns.length} колонок</Badge>
              <Badge tone="blue">{template.taskTitles.length} задачи</Badge>
            </div>
            <h3>{template.name}</h3>
            <p className="muted small">{template.description}</p>
            <div className="toolbar-group">
              {template.columns.slice(0, 4).map((column) => (
                <span className="label-chip" key={column.id}>
                  {column.title}
                </span>
              ))}
            </div>
            <div style={{ marginTop: 14 }}>
              <Button size="sm" onClick={() => setSelectedId(template.id)}>
                Использовать шаблон
              </Button>
            </div>
          </article>
        ))}
      </div>

      {selected ? (
        <ModalShell
          title={`Шаблон «${selected.name}»`}
          subtitle={selected.description}
          onClose={() => setSelectedId(null)}
          footer={
            <Button size="sm" onClick={() => setSelectedId(null)}>
              Создать доску
            </Button>
          }
        >
          <h4>Колонки</h4>
          <ul className="subtask-list">
            {selected.columns.map((column) => (
              <li key={column.id}>
                {column.title}
                {column.limit ? ` (лимит ${column.limit})` : ""}
              </li>
            ))}
          </ul>
          <h4>Стартовые задачи</h4>
          <ul className="subtask-list">
            {selected.taskTitles.map((title) => (
              <li key={title}>○ {title}</li>
            ))}
          </ul>
        </ModalShell>
      ) : null}
    </>
  );
}
