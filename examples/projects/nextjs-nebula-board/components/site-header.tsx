"use client";

import Link from "next/link";
import { usePathname } from "next/navigation";
import clsx from "clsx";

const links = [
  { href: "/", label: "Главная" },
  { href: "/pricing", label: "Тарифы" },
  { href: "/about", label: "О продукте" },
  { href: "/blog", label: "Блог" },
  { href: "/dashboard", label: "Доска" },
];

export function SiteHeader() {
  const pathname = usePathname();
  return (
    <header className="site-header">
      <Link href="/" className="brand">
        <span className="brand-mark">N</span>
        <span>Nebula Board</span>
      </Link>
      <nav className="site-nav" aria-label="Основная навигация">
        {links.map((link) => (
          <Link
            key={link.href}
            href={link.href}
            className={clsx("nav-link", pathname === link.href && "nav-link-active")}
          >
            {link.label}
          </Link>
        ))}
      </nav>
      <div className="site-actions">
        <Link className="link-btn" href="/login">
          Войти
        </Link>
        <Link className="btn btn-primary btn-sm" href="/register">
          Начать бесплатно
        </Link>
      </div>
    </header>
  );
}
