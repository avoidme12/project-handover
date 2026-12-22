"use client";

import Link from "next/link";
import { useParams } from "next/navigation";
import { blogPosts } from "@/lib/mock-data";
import { formatDate } from "@/lib/format";

export default function BlogPostPage() {
  const params = useParams<{ slug: string }>();
  const post = blogPosts.find((item) => item.slug === params.slug);

  if (!post) {
    return (
      <div className="empty-state">
        <h1>Статья не найдена</h1>
        <Link className="btn btn-secondary btn-md" href="/blog">
          Все статьи
        </Link>
      </div>
    );
  }

  return (
    <article className="article">
      <div className="eyebrow">{formatDate(post.publishedAt)}</div>
      <h1>{post.title}</h1>
      <p className="muted">Автор: {post.author}</p>
      <div className="article-body">{post.body}</div>
      <div className="cta-row">
        <Link className="btn btn-secondary btn-md" href="/blog">
          Назад к блогу
        </Link>
        <Link className="btn btn-primary btn-md" href="/register">
          Попробовать Nebula Board
        </Link>
      </div>
    </article>
  );
}
