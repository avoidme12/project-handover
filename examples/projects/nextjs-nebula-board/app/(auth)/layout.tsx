import type { ReactNode } from "react";
import Link from "next/link";

export default function AuthLayout({ children }: { children: ReactNode }) {
  return (
    <main className="page-shell">
      <div className="brand" style={{ justifyContent: "center" }}>
        <Link className="brand" href="/">
          <span className="brand-mark">N</span>
          <span>Nebula Board</span>
        </Link>
      </div>
      {children}
    </main>
  );
}
