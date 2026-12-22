"use client";

import type { ReactNode } from "react";
import { useParams } from "next/navigation";
import { WorkspaceSidebar } from "@/components/workspace-sidebar";
import { getWorkspace, listBoards } from "@/lib/boards";
import { EmptyState } from "@/components/ui/spinner";
import Link from "next/link";

export default function WorkspaceLayout({ children }: { children: ReactNode }) {
  const params = useParams<{ workspaceId: string }>();
  const workspace = getWorkspace(params.workspaceId);
  if (!workspace) {
    return (
      <main className="page-shell">
        <EmptyState
          title="Пространство не найдено"
          description="Проверьте адрес или вернитесь к списку пространств."
          action={
            <Link className="btn btn-primary btn-md" href="/workspaces">
              К списку
            </Link>
          }
        />
      </main>
    );
  }
  const boards = listBoards(workspace.id);
  return (
    <div className="workspace-layout">
      <WorkspaceSidebar workspace={workspace} boards={boards} />
      <div className="workspace-content">{children}</div>
    </div>
  );
}
