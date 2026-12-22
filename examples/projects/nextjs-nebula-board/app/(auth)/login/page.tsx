"use client";

import Link from "next/link";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { Button } from "@/components/ui/button";

export default function LoginPage() {
  const router = useRouter();
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");

  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (!email.includes("@") || password.length < 6) {
      setError("Проверьте почту и пароль (минимум 6 символов).");
      return;
    }
    router.push("/dashboard");
  };

  return (
    <section className="auth-card">
      <h1>Вход</h1>
      <p className="muted">Продолжите работу с вашими досками.</p>
      <form onSubmit={submit}>
        <label className="field">
          <span>Почта</span>
          <input
            className="input"
            type="email"
            value={email}
            onChange={(event) => setEmail(event.target.value)}
            placeholder="you@example.com"
          />
        </label>
        <label className="field">
          <span>Пароль</span>
          <input
            className="input"
            type="password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </label>
        {error ? <p className="overdue small">{error}</p> : null}
        <Button type="submit">Войти</Button>
      </form>
      <div className="auth-alt">
        Нет аккаунта? <Link href="/register">Зарегистрироваться</Link>
      </div>
    </section>
  );
}
