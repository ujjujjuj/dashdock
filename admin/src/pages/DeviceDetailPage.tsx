import { useEffect, useState } from "react";
import { ArrowLeft, Trash2 } from "lucide-react";
import { Link, useNavigate, useParams } from "react-router";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useAdminEvents } from "@/context/AdminEventsContext";
import {
  applyDeviceLogs,
  deleteDevice,
  fetchDeviceDetail,
  formatTs,
  type DeviceDetail,
  type DeviceLog,
} from "@/lib/api";

export function DeviceDetailPage() {
  const { clientId = "" } = useParams();
  const navigate = useNavigate();
  const { deviceLogs, registry } = useAdminEvents();
  const [device, setDevice] = useState<DeviceDetail | null>(null);
  const [logs, setLogs] = useState<DeviceLog[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);

  const live = registry.find((d) => d.client_id === clientId);
  const online = live?.online ?? device?.online ?? false;

  useEffect(() => {
    let cancelled = false;
    setLoading(true);
    void fetchDeviceDetail(clientId)
      .then(({ device: d, logs: l }) => {
        if (cancelled) return;
        setDevice(d);
        setLogs(l);
        setError(null);
      })
      .catch((e) => {
        if (cancelled) return;
        setError(e instanceof Error ? e.message : "load failed");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
    };
  }, [clientId]);

  useEffect(() => {
    const streamLogs = deviceLogs(clientId);
    if (streamLogs.length === 0) return;
    setLogs((prev) => {
      let next = prev;
      for (const entry of streamLogs) {
        next = applyDeviceLogs(next, {
          v: 1,
          event: "device_log",
          ts: entry.ts,
          client_id: entry.client_id,
          kind: entry.kind,
          session: entry.session,
          replaced: entry.replaced,
        });
      }
      return next;
    });
  }, [clientId, deviceLogs]);

  const onDelete = async () => {
    if (
      !window.confirm(
        `Delete ${device?.name ?? clientId} from the registry? This cannot be undone.`,
      )
    ) {
      return;
    }
    setDeleting(true);
    setError(null);
    try {
      await deleteDevice(clientId);
      navigate("/", { replace: true });
    } catch (e) {
      setError(e instanceof Error ? e.message : "delete failed");
      setDeleting(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex items-center gap-3">
        <Button asChild variant="outline" size="sm">
          <Link to="/">
            <ArrowLeft className="size-4" />
            Back
          </Link>
        </Button>
        <div className="min-w-0 flex-1">
          <h2 className="truncate text-xl font-semibold">
            {device?.name ?? clientId}
          </h2>
          <p className="truncate font-mono text-xs text-muted-foreground">
            {clientId}
          </p>
        </div>
        <Badge variant={online ? "success" : "outline"}>
          {online ? "online" : "offline"}
        </Badge>
      </div>

      {error ? (
        <Card>
          <CardContent className="py-5 text-sm text-neon-danger">{error}</CardContent>
        </Card>
      ) : null}

      {loading ? (
        <p className="text-sm text-muted-foreground">Loading device…</p>
      ) : (
        <>
          <Card>
            <CardHeader>
              <CardTitle>Stored config</CardTitle>
              <CardDescription>
                Server default pushed to the device on connect via{" "}
                <code className="text-xs">set_config</code>
              </CardDescription>
            </CardHeader>
            <CardContent>
              <pre className="overflow-x-auto rounded-lg border border-border bg-muted/80 p-4 text-xs leading-relaxed text-foreground/90">
                {JSON.stringify(device?.config ?? {}, null, 2)}
              </pre>
            </CardContent>
          </Card>

          <Card>
            <CardHeader>
              <CardTitle>Connection log</CardTitle>
              <CardDescription>
                Connect and disconnect events (live via SSE)
              </CardDescription>
            </CardHeader>
            <CardContent>
              {logs.length === 0 ? (
                <p className="text-sm text-muted-foreground">No log entries yet.</p>
              ) : (
                <ul className="space-y-2">
                  {logs.map((log) => (
                    <li
                      key={`${log.ts}-${log.session}-${log.kind}`}
                      className="flex flex-wrap items-center gap-2 rounded-md border border-border px-3 py-2 text-sm"
                    >
                      <Badge
                        variant={log.kind === "connect" ? "success" : "outline"}
                      >
                        {log.kind}
                      </Badge>
                      <span className="text-muted-foreground">
                        session {log.session}
                      </span>
                      <span className="text-muted-foreground">
                        {formatTs(log.ts)}
                      </span>
                      {log.replaced ? (
                        <span className="text-xs text-neon-warning">replaced</span>
                      ) : null}
                    </li>
                  ))}
                </ul>
              )}
            </CardContent>
          </Card>

          <Card className="border-neon-danger/30">
            <CardHeader>
              <CardTitle className="text-neon-danger">Danger zone</CardTitle>
              <CardDescription>
                Remove this device from MongoDB. The ESP will get a fresh default
                config on next connect.
              </CardDescription>
            </CardHeader>
            <CardContent>
              <Button
                variant="outline"
                className="border-neon-danger/40 text-neon-danger hover:bg-neon-danger/10"
                onClick={() => void onDelete()}
                disabled={deleting}
              >
                <Trash2 className="size-4" />
                {deleting ? "Deleting…" : "Delete device"}
              </Button>
            </CardContent>
          </Card>
        </>
      )}
    </div>
  );
}
