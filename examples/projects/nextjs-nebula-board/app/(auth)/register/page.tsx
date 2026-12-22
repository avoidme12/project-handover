"use client";

import Link from "next/link";
import { useState } from "react";
import { useRouter } from "next/navigation";
import { Button } from "@/components/ui/button";

export default function RegisterPage() {
  const router = useRouter();
  const [name, setName] = useState("");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [error, setError] = useState("");

  const submit = (event: React.FormEvent) => {
    event.preventDefault();
    if (name.trim().length < 2) {
      setError("Укажите имя.");
      return;
    }
    if (!email.includes("@")) {
      setError("Укажите корректную почту.");
      return;
    }
    if (password.length < 8) {
      setError("Пароль должен быть не короче 8 символов.");
      return;
    }
    router.push("/workspaces");
  };

  return (
    <section className="auth-card">
      <h1>Регистрация</h1>
      <p className="muted">Создайте аккаунт и первое пространство команды.</p>
      <form onSubmit={submit}>
        <label className="field">
          <span>Имя</span>
          <input
            className="input"
            value={name}
            onChange={(event) => setName(event.target.value)}
            placeholder="Как к вам обращаться"
          />
        </label>
        <label className="field">
          <span>Почта</span>
          <input
            className="input"
            type="email"
            value={email}
            onChange={(event) => setEmail(event.target.value)}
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
        <Button type="submit">Создать аккаунт</Button>
      </form>
      <div className="auth-alt">
        Уже есть аккаунт? <Link href="/login">Войти</Link>
      </div>
    </section>
  );
}
