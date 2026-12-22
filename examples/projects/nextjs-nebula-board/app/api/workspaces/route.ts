import { NextResponse } from "next/server";
import { workspaces } from "@/lib/mock-data";

export async function GET() {
  return NextResponse.json({ workspaces });
}

export async function POST(request: Request) {
  let body: { name?: string; slug?: string };
  try {
    body = (await request.json()) as { name?: string; slug?: string };
  } catch {
    return NextResponse.json(
      { error: "Некорректный JSON", code: "invalid_json" },
      { status: 400 },
    );
  }
  const name = body.name?.trim();
  if (!name) {
    return NextResponse.json(
      { error: "Поле name обязательно", code: "name_required" },
      { status: 422 },
    );
  }
  const workspace = {
    id: `ws-${Date.now()}`,
    name,
    slug: body.slug ?? name.toLowerCase().replace(/\s+/g, "-"),
    plan: "free",
    createdAt: new Date().toISOString(),
    boards: [],
    members: [],
  };
  return NextResponse.json({ workspace }, { status: 201 });
}
