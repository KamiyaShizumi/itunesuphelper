// SPDX-License-Identifier: GPL-3.0-or-later

import "@fontsource/ibm-plex-sans/400.css";
import "@fontsource/ibm-plex-sans/500.css";
import "@fontsource/ibm-plex-sans/600.css";
import "@fontsource/ibm-plex-mono/400.css";
import "@fontsource/ibm-plex-mono/500.css";
import "@fontsource-variable/noto-sans-sc";

import "./styles/tokens.css";
import "./styles/base.css";
import "./styles/components.css";
import "./styles/workspace.css";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App.tsx";
import { createAppBackend } from "./backend/provider.ts";

async function bootstrap() {
  const { backend, versionError } = await createAppBackend();
  const rootEl = document.getElementById("root");
  if (!rootEl) return;

  createRoot(rootEl).render(
    <StrictMode>
      <App backend={backend} versionError={versionError} />
    </StrictMode>,
  );
}

void bootstrap();
