import Link from "next/link";

export function SiteFooter() {
  return (
    <footer className="site-footer">
      <div className="footer-grid">
        <div>
          <div className="brand">
            <span className="brand-mark">N</span>
            <span>Nebula Board</span>
          </div>
          <p className="muted">
            Доски задач для небольших продуктовых команд. Проект находится в активной разработке.
          </p>
        </div>
        <div>
          <h4>Продукт</h4>
          <Link href="/pricing">Тарифы</Link>
          <Link href="/templates">Шаблоны</Link>
          <Link href="/dashboard">Демо-доска</Link>
        </div>
        <div>
          <h4>Компания</h4>
          <Link href="/about">О нас</Link>
          <Link href="/blog">Блог</Link>
          <Link href="/legacy/index">Старая версия</Link>
        </div>
        <div>
          <h4>Аккаунт</h4>
          <Link href="/login">Вход</Link>
          <Link href="/register">Регистрация</Link>
          <Link href="/workspaces">Мои пространства</Link>
        </div>
      </div>
      <div className="footer-bottom">
        <span>© 2024 Nebula Board</span>
        <span>Сделано для команд, которые ценят порядок</span>
      </div>
    </footer>
  );
}
