import { createBrowserRouter } from "react-router";

import { AdminEventsProvider } from "@/context/AdminEventsContext";
import { AdminLayout } from "@/layouts/AdminLayout";
import { DeviceDetailPage } from "@/pages/DeviceDetailPage";
import { HomePage } from "@/pages/HomePage";

export const router = createBrowserRouter([
  {
    path: "/",
    element: (
      <AdminEventsProvider>
        <AdminLayout />
      </AdminEventsProvider>
    ),
    children: [
      { index: true, element: <HomePage /> },
      { path: "devices/:clientId", element: <DeviceDetailPage /> },
    ],
  },
]);
