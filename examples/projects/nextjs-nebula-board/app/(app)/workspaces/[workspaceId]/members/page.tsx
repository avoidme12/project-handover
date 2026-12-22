"use client";

import { useState } from "react";
import { useParams } from "next/navigation";
import { getWorkspace } from "@/lib/boards";
import { Avatar, Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { EmptyState } from "@/components/ui/spinner";
import { formatDate } from "@/lib/format";
import type { MemberRole, WorkspaceMember } from "@/lib/types";

const roleLabels: Record<MemberRole, string> = {
  owner: "Владелец",
  admin: "Администратор",
  member: "Участник",
  viewer: "Наблюдатель",
};

export default function MembersPage() {
  const params = useParams<{ workspaceId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  const [members, setMembers] = useState<WorkspaceMember[]>(workspace?.members ?? []);
  const [email, setEmail] = useState("");
  const [role, setRole] = useState<MemberRole>("member");
  const [message, setMessage] = useState("");

  if (!workspace) {
    return <EmptyState title="Пространство не найдено" description="Проверьте адрес." />;
  }

  const invite = () => {
    const trimmed = email.trim().toLowerCase();
    if (!trimmed.includes("@") || members.some((member) => member.email === trimmed)) {
      setMessage("Укажите новую корректную почту участника.");
      return;
    }
    setMembers((current) => [
      ...current,
      {
        id: `user-local-${current.length + 1}`,
        name: trimmed.split("@")[0],
        email: trimmed,
        role,
        avatarColor: "#4b6cb7",
        joinedAt: new Date().toISOString(),
      },
    ]);
    setEmail("");
    setMessage("Приглашение создано. Письмо будет отправлено после подключения почтового сервиса.");
  };

  const remove = (memberId: string) => {
    setMembers((current) => current.filter((member) => member.id !== memberId));
  };

  return (
    <>
      <div className="page-head">
        <div>
          <div className="eyebrow">Команда</div>
          <h1>Участники пространства</h1>
          <p className="muted">Всего участников: {members.length}</p>
        </div>
      </div>

      <div className="card" style={{ marginBottom: 18 }}>
        <h3>Пригласить участника</h3>
        <div className="toolbar-group">
          <input
            className="input"
            placeholder="name@company.com"
            value={email}
            onChange={(event) => setEmail(event.target.value)}
          />
          <select
            className="select"
            value={role}
            onChange={(event) => setRole(event.target.value as MemberRole)}
          >
            <option value="member">Участник</option>
            <option value="admin">Администратор</option>
            <option value="viewer">Наблюдатель</option>
          </select>
          <Button onClick={invite}>Пригласить</Button>
        </div>
        {message ? <p className="muted small">{message}</p> : null}
      </div>

      <div className="member-list">
        {members.map((member) => (
          <div className="member-row" key={member.id}>
            <Avatar name={member.name} color={member.avatarColor} />
            <div className="grow">
              <div>
                <b>{member.name}</b>{" "}
                <Badge tone={member.role === "owner" ? "purple" : "blue"}>
                  {roleLabels[member.role]}
                </Badge>
              </div>
              <div className="muted small">
                {member.email} · с {formatDate(member.joinedAt)}
              </div>
            </div>
            <Button
              variant="ghost"
              size="sm"
              disabled={member.role === "owner"}
              onClick={() => remove(member.id)}
            >
              Удалить
            </Button>
          </div>
        ))}
      </div>
    </>
  );
}
