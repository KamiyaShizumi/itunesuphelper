// SPDX-License-Identifier: GPL-3.0-or-later

if (["http://tauri.localhost", "https://tauri.localhost", "tauri://localhost"].includes(
  window.location.protocol + "//" + window.location.host
)) {
  Object.defineProperty(window, "__ITUNES_TAURI_TRANSPORT__", {
    value: Object.freeze({
      invoke: (command, args) => window.__TAURI__.core.invoke(command, args),
      listen: (event, handler) => window.__TAURI__.event.listen(event, handler),
    }),
  });
}
