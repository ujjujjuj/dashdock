import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react";

import {
  applyAdminEvent,
  applyDeviceLogs,
  applyRegistryEvent,
  fetchDevices,
  fetchRegistry,
  fetchThemes,
  subscribeAdminEvents,
  type AdminEvent,
  type Device,
  type DeviceLog,
  type RegistryDevice,
} from "@/lib/api";

type AdminEventsState = {
  activeDevices: Device[];
  registry: RegistryDevice[];
  themes: string[];
  loading: boolean;
  error: string | null;
  refresh: () => Promise<void>;
  deviceLogs: (clientId: string) => DeviceLog[];
};

const AdminEventsContext = createContext<AdminEventsState | null>(null);

export function AdminEventsProvider({ children }: { children: ReactNode }) {
  const [activeDevices, setActiveDevices] = useState<Device[]>([]);
  const [registry, setRegistry] = useState<RegistryDevice[]>([]);
  const [themes, setThemes] = useState<string[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [logsByDevice, setLogsByDevice] = useState<Map<string, DeviceLog[]>>(
    () => new Map(),
  );

  const refresh = useCallback(async () => {
    try {
      const [active, reg, t] = await Promise.all([
        fetchDevices(),
        fetchRegistry(),
        fetchThemes(),
      ]);
      setActiveDevices(active);
      setRegistry(reg);
      setThemes(t);
      setError(null);
    } catch (e) {
      setError(e instanceof Error ? e.message : "load failed");
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    void refresh();

    const unsubscribe = subscribeAdminEvents((event: AdminEvent) => {
      setActiveDevices((prev) => applyAdminEvent(prev, event));
      setRegistry((prev) => applyRegistryEvent(prev, event));
      if (event.event === "device_log") {
        setLogsByDevice((prev) => {
          const next = new Map(prev);
          const current = next.get(event.client_id) ?? [];
          next.set(
            event.client_id,
            applyDeviceLogs(current, event, event.client_id),
          );
          return next;
        });
      }
      setLoading(false);
      setError(null);
    });

    return unsubscribe;
  }, [refresh]);

  const deviceLogs = useCallback(
    (clientId: string) => logsByDevice.get(clientId) ?? [],
    [logsByDevice],
  );

  const value = useMemo(
    () => ({
      activeDevices,
      registry,
      themes,
      loading,
      error,
      refresh,
      deviceLogs,
    }),
    [activeDevices, registry, themes, loading, error, refresh, deviceLogs],
  );

  return (
    <AdminEventsContext.Provider value={value}>
      {children}
    </AdminEventsContext.Provider>
  );
}

export function useAdminEvents() {
  const ctx = useContext(AdminEventsContext);
  if (!ctx) {
    throw new Error("useAdminEvents must be used within AdminEventsProvider");
  }
  return ctx;
}
