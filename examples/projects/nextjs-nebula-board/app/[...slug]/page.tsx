"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { workspaces } from "@/lib/mock-data";

export default function CatchAllPage() {
  const params = useParams<{ slug: string[] }>();
  const path = Array.isArray(params.slug) ? params.slug.join("/") : String(params.slug ?? "");
  const workspace = workspaces.find((item) => item.slug === params.slug?.[0]);

  return (
    <main className="page-shell">
      <div className="empty-state">
        <div className="empty-mark">?</div>
        <h1>Раздел «{path}» не найден</h1>
        <p>
          Возможно, вы искали пространство «{workspace?.name ?? "неизвестное"}» или старую ссылку.
        </p>
        <div className="cta-row" style={{ justifyContent: "center" }}>
          <Link className="btn btn-primary btn-md" href="/dashboard">
            Открыть демо-доску
          </Link>
          <Link className="btn btn-secondary btn-md" href="/workspaces">
            Все пространства
          </Link>
        </div>
      </div>
    </main>
  );
}
