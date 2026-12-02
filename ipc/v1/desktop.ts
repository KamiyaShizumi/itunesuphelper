// SPDX-License-Identifier: GPL-3.0-or-later

import { INPUT_DRAG_EVENT, INPUT_DROP_EVENT, IPC_VERSION, JOB_EVENT } from "./types.ts";
import type { Backend, CommandName, Failure, JobEvent, Request, Response } from "./types.ts";

export interface TauriTransport {
  invoke<T>(command: string, args: Record<string, unknown>): Promise<T>;
  listen<T>(event: string, listener: (event: { payload: T }) => void): Promise<() => void>;
}

function failure(error: unknown): Failure {
  if (typeof error === "object" && error !== null && "code" in error && "message" in error
      && typeof error.code === "string" && typeof error.message === "string") {
    return { code: error.code, message: error.message };
  }
  const message = error instanceof Error || typeof error === "string" ? String(error) : "Desktop command failed.";
  return { code: "transport_error", message };
}

// Inject Tauri's invoke/listen only in the desktop composition root.
export async function connectDesktopBackend(transport: TauriTransport): Promise<Backend> {
  const backend: Backend = {
    mode: "desktop",
    async invoke<K extends CommandName>(command: K, request: Request<K>): Promise<Response<K>> {
      try {
        return await transport.invoke<Response<K>>(command, {
          request: { ipc_version: IPC_VERSION, payload: request },
        });
      } catch (error) {
        throw failure(error);
      }
    },
    async subscribe(listener) {
      try {
        return await transport.listen<JobEvent>(JOB_EVENT, ({ payload }) => {
          if (payload?.ipc_version === IPC_VERSION && payload.snapshot) {
            listener(payload);
          }
        });
      } catch (error) {
        throw failure(error);
      }
    },
    async subscribeInputDrop(listener) {
      try {
        return await transport.listen<{ paths: string[] }>(INPUT_DROP_EVENT, ({ payload }) => {
          if (Array.isArray(payload?.paths) && payload.paths.length > 0
              && payload.paths.every((path) => typeof path === "string")) {
            listener(payload.paths);
          }
        });
      } catch (error) {
        throw failure(error);
      }
    },
    async subscribeInputDrag(listener) {
      try {
        return await transport.listen<{ active: boolean }>(INPUT_DRAG_EVENT, ({ payload }) => {
          if (typeof payload?.active === "boolean") listener(payload.active);
        });
      } catch (error) {
        throw failure(error);
      }
    },
  };
  const info = await backend.invoke("get_backend_info", {});
  if (info?.ipc_version !== IPC_VERSION || info.mode !== "desktop") {
    throw { code: "ipc_version_mismatch", message: "The desktop backend does not support IPC v1." } satisfies Failure;
  }
  return backend;
}
