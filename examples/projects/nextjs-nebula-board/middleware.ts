import { NextResponse } from "next/server";
import type { NextRequest } from "next/server";

export function middleware(request: NextRequest) {
  const { pathname } = request.nextUrl;
  if (pathname.startsWith("/workspaces/demo/boards")) {
    return NextResponse.rewrite(new URL("/dashboard", request.url));
  }
  if (pathname === "/workspace") {
    return NextResponse.redirect(new URL("/workspaces", request.url));
  }
  if (pathname === "/signin") {
    return NextResponse.redirect(new URL("/login", request.url));
  }
  if (pathname.startsWith("/legacy/board/")) {
    return NextResponse.rewrite(new URL("/workspaces/demo/boards/board-1", request.url));
  }
  return NextResponse.next();
}

export const config = {
  matcher: ["/((?!api|_next/static|_next/image|favicon.ico).*)"],
};
