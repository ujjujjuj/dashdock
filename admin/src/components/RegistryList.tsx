import { ChevronRight } from "lucide-react";
import { Link } from "react-router";

import { Badge } from "@/components/ui/badge";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { formatTs, type RegistryDevice } from "@/lib/api";

export function RegistryList({ devices }: { devices: RegistryDevice[] }) {
  if (devices.length === 0) {
    return (
      <Card>
        <CardContent className="py-8 text-center text-sm text-muted-foreground">
          No registered devices yet. A device appears here after its first hub
          connection.
        </CardContent>
      </Card>
    );
  }

  return (
    <div className="grid gap-3">
      {devices.map((device) => (
        <Link
          key={device.client_id}
          to={`/devices/${encodeURIComponent(device.client_id)}`}
          className="block"
        >
          <Card className="transition-colors hover:border-primary/40">
            <CardHeader className="pb-3">
              <div className="flex items-center justify-between gap-3">
                <div className="min-w-0">
                  <CardTitle className="truncate">{device.name}</CardTitle>
                  <CardDescription className="truncate font-mono text-xs">
                    {device.client_id}
                  </CardDescription>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <Badge variant={device.online ? "success" : "outline"}>
                    {device.online ? "online" : "offline"}
                  </Badge>
                  <ChevronRight className="size-4 text-muted-foreground" />
                </div>
              </div>
            </CardHeader>
            <CardContent className="flex flex-wrap gap-x-4 gap-y-1 text-sm text-muted-foreground">
              <span>
                Theme:{" "}
                <span className="text-foreground">{device.theme}</span>
              </span>
              <span>
                TZ:{" "}
                <span className="text-foreground">{device.timezone}</span>
              </span>
              <span>
                Updated:{" "}
                <span className="text-foreground">
                  {formatTs(device.updated_at)}
                </span>
              </span>
            </CardContent>
          </Card>
        </Link>
      ))}
    </div>
  );
}
