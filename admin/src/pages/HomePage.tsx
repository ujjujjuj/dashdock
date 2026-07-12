import { useState } from "react";

import { DeviceCard } from "@/components/DeviceCard";
import { RegistryList } from "@/components/RegistryList";
import { Tabs } from "@/components/ui/tabs";
import {
  Card,
  CardContent,
} from "@/components/ui/card";
import { useAdminEvents } from "@/context/AdminEventsContext";

export function HomePage() {
  const { activeDevices, registry, themes, loading, error } = useAdminEvents();
  const [tab, setTab] = useState<"active" | "all">("active");

  return (
    <div className="space-y-6">
      <Tabs
        value={tab}
        onValueChange={(v) => setTab(v as "active" | "all")}
        items={[
          { value: "active", label: "Active connections", count: activeDevices.length },
          { value: "all", label: "All devices", count: registry.length },
        ]}
      />

      {error ? (
        <Card>
          <CardContent className="py-5 text-sm text-neon-danger">{error}</CardContent>
        </Card>
      ) : null}

      {loading ? (
        <p className="text-sm text-muted-foreground">Loading…</p>
      ) : tab === "active" ? (
        activeDevices.length === 0 ? (
          <Card>
            <CardContent className="py-8 text-center text-sm text-muted-foreground">
              No devices connected. Flash the ESP and ensure the hub server is
              running.
            </CardContent>
          </Card>
        ) : (
          <div className="grid gap-4">
            {activeDevices.map((d) => (
              <DeviceCard key={d.client_id} device={d} themes={themes} />
            ))}
          </div>
        )
      ) : (
        <RegistryList devices={registry} />
      )}
    </div>
  );
}
