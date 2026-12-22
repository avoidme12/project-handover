"use client";

import Link from "next/link";
import { SiteHeader } from "@/components/site-header";
import { SiteFooter } from "@/components/site-footer";

const features = [
  {
    title: "Доски и колонки",
    text: "Гибкие колонки с лимитами, метками, сроками и подзадачами.",
  },
  {
    title: "Командная работа",
    text: "Приглашайте участников, распределяйте роли и следите за загрузкой.",
  },
  {
    title: "Шаблоны",
    text: "Канбан, спринт и маркетинговая доска создаются в один клик.",
  },
];

export default function HomePage() {
  return (
    <>
      <SiteHeader />
      <main className="page-shell">
        <section className="hero">
          <div>
            <div className="eyebrow">Доски задач для небольших команд</div>
            <h1>Порядок в задачах без лишней сложности</h1>
            <p className="lead">
              Nebula Board помогает команде видеть, кто чем занят, что горит и что уже готово.
              Настраиваемые колонки, шаблоны и понятные приоритеты.
            </p>
            <div className="cta-row">
              <Link className="btn btn-primary btn-lg" href="/register">
                Создать пространство
              </Link>
              <Link className="btn btn-secondary btn-lg" href="/dashboard">
                Открыть демо-доску
              </Link>
            </div>
          </div>
          <div className="hero-card">
            <div className="mini-columns">
              <div className="mini-column">
                <h4>К выполнению</h4>
                <div className="mini-card">Подготовить чек-лист релиза</div>
                <div className="mini-card">Приглашение участников</div>
              </div>
              <div className="mini-column">
                <h4>В работе</h4>
                <div className="mini-card">Починить перетаскивание карточек</div>
                <div className="mini-card">Экран приветствия</div>
              </div>
              <div className="mini-column">
                <h4>Готово</h4>
                <div className="mini-card">Резервное копирование</div>
              </div>
            </div>
          </div>
        </section>

        <section>
          <div className="eyebrow">Возможности</div>
          <h2 className="section-title">Всё необходимое для ежедневной работы</h2>
          <div className="feature-grid">
            {features.map((feature) => (
              <article className="feature-card" key={feature.title}>
                <h3>{feature.title}</h3>
                <p className="muted">{feature.text}</p>
              </article>
            ))}
          </div>
        </section>

        <section>
          <div className="eyebrow">Как начать</div>
          <h2 className="section-title">Три шага до первой доски</h2>
          <div className="feature-grid">
            <article className="feature-card">
              <h3>1. Зарегистрируйтесь</h3>
              <p className="muted">Создайте аккаунт и пригласите команду по ссылке.</p>
            </article>
            <article className="feature-card">
              <h3>2. Выберите шаблон</h3>
              <p className="muted">Канбан, спринт или маркетинговая доска.</p>
            </article>
            <article className="feature-card">
              <h3>3. Работайте</h3>
              <p className="muted">Распределяйте задачи и следите за сроками.</p>
            </article>
          </div>
        </section>
      </main>
      <SiteFooter />
    </>
  );
}
