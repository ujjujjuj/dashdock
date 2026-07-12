import { useEffect, useState } from "react";
import { Link } from "react-router";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { sendChangeTheme, type Device } from "@/lib/api";

export function DeviceCard({
  device,
  themes,
}: {
  device: Device;
  themes: string[];
}) {
  const [theme, setTheme] = useState(device.theme);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setTheme(device.theme);
  }, [device.theme]);

  const apply = async () => {
    setBusy(true);
    setError(null);
    try {
      await sendChangeTheme(device.client_id, theme);
    } catch (e) {
      setError(e instanceof Error ? e.message : "failed");
    } finally {
      setBusy(false);
    }
  };

  return (
    <Card>
      <CardHeader>
        <div className="flex items-start justify-between gap-3">
          <div>
            <CardTitle>{device.name}</CardTitle>
            <CardDescription className="font-mono text-xs">
              {device.client_id}
            </CardDescription>
          </div>
          <div className="flex shrink-0 items-center gap-2">
            <Badge variant={device.online ? "success" : "outline"}>
              {device.online ? "online" : "offline"}
            </Badge>
            <Button asChild variant="ghost" size="sm">
              <Link to={`/devices/${encodeURIComponent(device.client_id)}`}>
                Details
              </Link>
            </Button>
          </div>
        </div>
      </CardHeader>
      <CardContent className="space-y-3">
        <div className="text-sm text-muted-foreground">
          Current theme: <span className="text-foreground">{device.theme}</span>
        </div>
        <div className="flex gap-2">
          <Select value={theme} onValueChange={setTheme}>
            <SelectTrigger>
              <SelectValue placeholder="Theme" />
            </SelectTrigger>
            <SelectContent>
              {themes.map((t) => (
                <SelectItem key={t} value={t}>
                  {t}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          <Button onClick={apply} disabled={busy}>
            {busy ? "Sending…" : "Apply"}
          </Button>
        </div>
        {error ? <p className="text-sm text-neon-danger">{error}</p> : null}
      </CardContent>
    </Card>
  );
}
