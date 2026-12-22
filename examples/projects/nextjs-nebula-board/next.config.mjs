const nextConfig = {
  reactStrictMode: true,
  rewrites: async () => {
    return [
      { source: "/board/:id", destination: "/legacy/board/:id" },
      { source: "/app/:path*", destination: "/dashboard/:path*" },
    ];
  },
  redirects: async () => {
    return [
      { source: "/old-dashboard", destination: "/dashboard", permanent: false },
      { source: "/boards/:id", destination: "/workspaces/demo/boards/:id", permanent: false },
      { source: "/login-old", destination: "/login", permanent: true },
    ];
  },
  headers: async () => {
    return [
      { source: "/(.*)", headers: [{ key: "X-Frame-Options", value: "DENY" }] },
    ];
  },
};

export default nextConfig;
