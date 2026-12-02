// SPDX-License-Identifier: GPL-3.0-or-later

import { connectDesktopBackend, type TauriTransport } from "@ipc/desktop.ts";
import { IPC_VERSION, type Backend, type Failure, type JobSnapshot } from "@ipc/types.ts";

declare global {
  interface Window {
    __ITUNES_TAURI_TRANSPORT__?: TauriTransport;
  }
}

export interface BackendInitResult {
  backend: Backend;
  versionError: Failure | null;
}

export async function createAppBackend(options?: {
  transport?: TauriTransport;
  mockStageDelayMs?: number;
}): Promise<BackendInitResult> {
  const transport = options?.transport ?? (typeof window !== "undefined" ? window.__ITUNES_TAURI_TRANSPORT__ : undefined);
  if (transport) {
    try {
      const backend = await connectDesktopBackend(transport);
      return { backend, versionError: null };
    } catch (error) {
      const failure = error as Failure;
      const { createMockBackend } = await import("@ipc/mock.ts");
      return {
        backend: createMockBackend({ stageDelayMs: options?.mockStageDelayMs }),
        versionError: failure,
      };
    }
  }

  const { createMockBackend } = await import("@ipc/mock.ts");
  const backend = createMockBackend({ stageDelayMs: options?.mockStageDelayMs ?? 180 });
  const info = await backend.invoke("get_backend_info", {});
  if (info.ipc_version !== IPC_VERSION) {
    return {
      backend,
      versionError: { code: "ipc_version_mismatch", message: "IPC version mismatch." },
    };
  }
  return { backend, versionError: null };
}

export function mergeJobSnapshot(current: JobSnapshot | null, incoming: JobSnapshot): JobSnapshot {
  if (!current || current.id !== incoming.id) {
    return incoming;
  }
  return incoming.sequence > current.sequence ? incoming : current;
}
