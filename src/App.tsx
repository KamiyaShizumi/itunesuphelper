// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect } from "react";
import { getDictionary, localizeError } from "@/i18n/index.ts";
import { useAppController } from "@/state/useAppController.ts";
import type { Backend, Failure } from "@ipc/types.ts";
import iconPng from "../art/icon/final/icon.png";
import { AboutModal } from "./components/AboutModal.tsx";
import { ActionDock } from "./components/ActionDock.tsx";
import { AppPathBrowser } from "./components/AppPathBrowser.tsx";
import { CompletionPanel } from "./components/CompletionPanel.tsx";
import { ExportProgressView } from "./components/ExportProgressView.tsx";
import { PreflightDialog } from "./components/PreflightDialog.tsx";
import { QueueView } from "./components/QueueView.tsx";
import { SettingsModal } from "./components/SettingsModal.tsx";
import { AppButton } from "./components/ui/AppButton.tsx";
import { SettingsIcon } from "./components/ui/Icons.tsx";

export interface AppProps {
  backend: Backend;
  versionError?: Failure | null;
}

export function App({ backend, versionError = null }: AppProps) {
  const ctrl = useAppController(backend, versionError);
  const dict = getDictionary(ctrl.lang);

  const isJobRunning =
    ctrl.activeJob !== null &&
    (ctrl.activeJob.state === "queued" ||
      ctrl.activeJob.state === "running" ||
      ctrl.activeJob.state === "awaiting_confirmation");

  const isJobComplete =
    ctrl.activeJob !== null &&
    (ctrl.activeJob.state === "finished" || ctrl.activeJob.state === "cancelled");

  const canImport = ctrl.ready && !isJobRunning && !isJobComplete && !ctrl.planning && !ctrl.preflight
    && !ctrl.browserState.open && !ctrl.settingsOpen && !ctrl.aboutOpen;
  const { discoverPaths, setBannerError, lang } = ctrl;
  useEffect(() => {
    if (!canImport || !backend.subscribeInputDrop) return;
    let active = true;
    const subscription = backend.subscribeInputDrop((paths) => {
      if (active) void discoverPaths(paths);
    });
    void subscription.catch((error: Failure) => {
      if (active) setBannerError(localizeError(error, lang));
    });
    return () => {
      active = false;
      void subscription.then((dispose) => dispose(), () => {});
    };
  }, [backend, canImport, discoverPaths, setBannerError, lang]);

  return (
    <div className="app-shell">
      <header className="app-header">
        <div className="app-header__brand">
          <img src={iconPng} alt="" className="app-header__icon" />
          <h1 className="app-header__title">{dict.app.name}</h1>
          {backend.mode === "mock" ? <span className="app-badge">MOCK</span> : null}
        </div>
        <div className="app-header__actions">
          <AppButton size="sm" variant="ghost" onClick={() => ctrl.setAboutOpen(true)}>
            {dict.app.about}
          </AppButton>
          <AppButton size="sm" variant="secondary" onClick={() => ctrl.setSettingsOpen(true)}>
            <SettingsIcon size={14} />
            <span>{dict.app.settings}</span>
          </AppButton>
        </div>
      </header>

      <main className="app-main">
        {ctrl.bannerError ? (
          <div className="app-banner app-banner--error" role="alert">
            <span>{ctrl.bannerError}</span>
            <AppButton size="sm" variant="ghost" onClick={ctrl.dismissBannerError}>
              {dict.app.dismiss}
            </AppButton>
          </div>
        ) : null}

        {isJobRunning && ctrl.activeJob ? (
          <ExportProgressView
            job={ctrl.activeJob}
            queue={ctrl.queue}
            cancelling={ctrl.cancelling}
            lang={ctrl.lang}
            onCancel={() => void ctrl.cancelActiveJob()}
            onResolveFinal={(conf, decision) => void ctrl.resolveFinalConfirmation(conf, decision)}
          />
        ) : isJobComplete && ctrl.activeJob ? (
          <CompletionPanel
            backend={backend}
            job={ctrl.activeJob}
            queue={ctrl.queue}
            resultDetails={ctrl.resultDetails}
            lang={ctrl.lang}
            onBackToQueue={ctrl.dismissCompletedJob}
            onError={ctrl.setBannerError}
          />
        ) : (
          <QueueView
            backendMode={backend.mode}
            queue={ctrl.queue}
            discoveryNotice={ctrl.discoveryNotice}
            lang={ctrl.lang}
            onDismissNotice={ctrl.dismissDiscoveryNotice}
            onOpenInputBrowser={ctrl.openInputBrowser}
            onDiscoverPaths={(paths) => void ctrl.discoverPaths(paths)}
            onSetItemPreset={ctrl.setItemPreset}
            onRemoveItem={ctrl.removeQueueItem}
            onClearQueue={ctrl.clearQueue}
            onRestoreAuto={ctrl.restoreAutoPresets}
          />
        )}
      </main>

      {!isJobRunning && !isJobComplete ? (
        <ActionDock
          queue={ctrl.queue}
          outputDirectory={ctrl.settings.output_directory}
          planning={ctrl.planning}
          lang={ctrl.lang}
          onBatchPreset={ctrl.setBatchPreset}
          onChangeOutputDir={() => ctrl.openOutputBrowser(false)}
          onExport={() => void ctrl.requestExport()}
        />
      ) : null}

      <AppPathBrowser
        open={ctrl.browserState.open}
        purpose={ctrl.browserState.purpose}
        initialPath={
          ctrl.browserState.purpose === "output" ? ctrl.settings.output_directory : null
        }
        backend={backend}
        lang={ctrl.lang}
        onClose={ctrl.closeBrowser}
        onSelectInputs={(paths) => void ctrl.discoverPaths(paths)}
        onSelectOutput={(path) => {
          const shouldExport = ctrl.browserState.pendingExport;
          void ctrl.updateSettings({ output_directory: path }).then((saved) => {
            if (saved && shouldExport) {
              void ctrl.runPreflight(path);
            }
          });
        }}
      />

      <PreflightDialog
        preflight={ctrl.preflight}
        planning={ctrl.planning}
        lang={ctrl.lang}
        onClose={ctrl.closePreflight}
        onSwitchSuggested={(sourceId, preset) => void ctrl.switchPreflightSuggestedPreset(sourceId, preset)}
        onSetDecision={ctrl.setPreflightDecision}
        onConfirmExport={() => void ctrl.confirmPreflightExport()}
      />

      <SettingsModal
        open={ctrl.settingsOpen}
        backend={backend}
        settings={ctrl.settings}
        lang={ctrl.lang}
        onClose={() => ctrl.setSettingsOpen(false)}
        onUpdateSettings={ctrl.updateSettings}
        onChooseOutputDir={() => ctrl.openOutputBrowser(false)}
        onOpenAbout={() => {
          ctrl.setSettingsOpen(false);
          ctrl.setAboutOpen(true);
        }}
      />

      <AboutModal
        open={ctrl.aboutOpen}
        backend={backend}
        lang={ctrl.lang}
        onClose={() => ctrl.setAboutOpen(false)}
      />
    </div>
  );
}
