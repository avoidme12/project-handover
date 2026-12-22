"use client";

import Link from "next/link";
import { blogPosts } from "@/lib/mock-data";
import { formatDate } from "@/lib/format";

export default function BlogPage() {
  return (
    <>
      <div className="eyebrow">Блог</div>
      <h1 className="section-title">Заметки о планировании и командной работе</h1>
      <div className="feature-grid">
        {blogPosts.map((post) => (
          <article className="feature-card" key={post.slug}>
            <div className="muted small">{formatDate(post.publishedAt)}</div>
            <h3>
              <Link href={`/blog/${post.slug}`}>{post.title}</Link>
            </h3>
            <p className="muted">{post.excerpt}</p>
            <div className="small muted">Автор: {post.author}</div>
          </article>
        ))}
      </div>
    </>
  );
}
