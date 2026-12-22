import Link from "next/link";

export default function NotFound() {
  return (
    <main className="page-shell">
      <div className="empty-state">
        <div className="empty-mark">404</div>
        <h1>Страница не найдена</h1>
        <p>Возможно, ссылка устарела или маршрут был перенесён.</p>
        <Link className="btn btn-primary btn-md" href="/">
          На главную
        </Link>
      </div>
    </main>
  );
}
