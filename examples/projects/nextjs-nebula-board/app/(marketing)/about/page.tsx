"use client";

import Link from "next/link";

export default function AboutPage() {
  return (
    <article className="article">
      <div className="eyebrow">О продукте</div>
      <h1>Nebula Board — доски задач, которые не мешают работать</h1>
      <p className="muted">
        Мы делаем инструмент для небольших продуктовых команд: без сложных настроек,
        с понятными колонками, сроками и ответственными.
      </p>
      <div className="card">
        <h3>Принципы</h3>
        <ul>
          <li>Быстрый старт: доска создаётся за минуту.</li>
          <li>Прозрачность: каждая задача имеет владельца и срок.</li>
          <li>Лёгкость: интерфейс работает на ноутбуке и планшете.</li>
        </ul>
      </div>
      <p>
        Проект развивается как открытый эксперимент. Часть функций находится в разработке,
        поэтому мы собираем обратную связь от первых команд.
      </p>
      <Link className="btn btn-primary btn-md" href="/register">
        Попробовать
      </Link>
    </article>
  );
}
