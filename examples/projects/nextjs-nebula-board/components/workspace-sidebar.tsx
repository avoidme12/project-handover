"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import clsx from "clsx";
import type { Board, Workspace } from "@/lib/types";
import { boardPath, workspacePath } from "@/lib/slug";
import { Avatar } from "@/components/ui/badge";

export function WorkspaceSidebar({
  workspace,
  boards,
}: {
  workspace: Workspace;
  boards: Board[];
}) {
  const pathname = usePathname();
  const base = workspacePath(workspace);

  return (
    <aside className="workspace-sidebar">
      <div className="workspace-switcher">
        <div className="workspace-name">{workspace.name}</div>
        <div className="muted">Тариф: {workspace.plan}</div>
      </div>
      <nav className="sidebar-nav" aria-label="Навигация пространства">
        <Link className={clsx("sidebar-link", pathname === base && "active")} href={base}>
          Обзор
        </Link>
        <Link
          className={clsx("sidebar-link", pathname === `${base}/boards` && "active")}
          href={`${base}/boards`}
        >
          Доски
        </Link>
        <Link
          className={clsx("sidebar-link", pathname === `${base}/members` && "active")}
          href={`${base}/members`}
        >
          Участники
        </Link>
        <Link
          className={clsx("sidebar-link", pathname === `${base}/settings` && "active")}
          href={`${base}/settings`}
        >
          Настройки
        </Link>
      </nav>
      <div className="sidebar-section">
        <div className="sidebar-caption">Доски</div>
        {boards.map((board) => (
          <Link
            key={board.id}
            className={clsx(
              "sidebar-link",
              pathname.startsWith(boardPath(workspace, board)) && "active",
            )}
            href={boardPath(workspace, board)}
          >
            {board.title}
          </Link>
        ))}
      </div>
      <div className="sidebar-section">
        <div className="sidebar-caption">Команда</div>
        <div className="avatar-row">
          {workspace.members.map((member) => (
            <Avatar key={member.id} name={member.name} color={member.avatarColor} />
          ))}
        </div>
      </div>
    </aside>
  );
}
