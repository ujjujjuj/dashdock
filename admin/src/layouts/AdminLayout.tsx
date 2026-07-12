import { RefreshCw } from "lucide-react";
import { Link, Outlet } from "react-router";

import { Button } from "@/components/ui/button";
import { useAdminEvents } from "@/context/AdminEventsContext";

export function AdminLayout() {
  const { refresh } = useAdminEvents();

  return (
    <div className="min-h-screen">
      <div className="h-0.5 w-full bg-gradient-to-r from-transparent via-primary to-transparent opacity-80" />
      <div className="mx-auto max-w-3xl space-y-6 p-6">
        <header className="flex items-center justify-between gap-4">
          <Link to="/" className="flex items-center gap-3">
            <img
              src="/logo.svg"
              alt=""
              className="size-9"
              aria-hidden
            />
            <div>
              <h1 className="text-2xl font-semibold tracking-tight text-foreground">
                dashdock{" "}
                <span className="text-primary">admin</span>
              </h1>
              <p className="text-sm text-muted-foreground">
                Device registry and live connections
              </p>
            </div>
          </Link>
          <Button variant="outline" size="sm" onClick={() => void refresh()}>
            <RefreshCw className="size-4" />
            Refresh
          </Button>
        </header>
        <Outlet />
      </div>
    </div>
  );
}
