// SPDX-License-Identifier: GPL-3.0-or-later

import { useCallback, useEffect, useState } from "react";
import { getDictionary, interpolate, localizeError, type Language } from "@/i18n/index.ts";
import type { Backend, DirectoryListing, Failure } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { AppCheckbox } from "./ui/AppCheckbox.tsx";
import { AppDialog } from "./ui/AppDialog.tsx";
import { AudioFileIcon, ChevronRightIcon, FolderIcon } from "./ui/Icons.tsx";

export interface AppPathBrowserProps {
  open: boolean;
  purpose: "input" | "output";
  initialPath?: string | null;
  backend: Backend;
  lang: Language;
  onClose: () => void;
  onSelectInputs?: (paths: string[]) => void;
  onSelectOutput?: (path: string) => void;
}

interface Crumb {
  label: string;
  path: string | null;
}

function buildBreadcrumbs(path: string | null, rootLabel: string): Crumb[] {
  const crumbs: Crumb[] = [{ label: rootLabel, path: null }];
  if (!path) return crumbs;

  const normalized = path.replace(/\\/g, "/").replace(/\/+$/, "");
  const parts = normalized.split("/").filter(Boolean);
  let acc = "";
  for (let i = 0; i < parts.length; i += 1) {
    const part = parts[i]!;
    if (i === 0 && /^[A-Za-z]:$/.test(part)) {
      acc = part;
    } else if (acc === "" && normalized.startsWith("/")) {
      acc = "/" + part;
    } else {
      acc = acc ? `${acc}/${part}` : part;
    }
    crumbs.push({ label: part, path: acc });
  }
  return crumbs;
}

export function AppPathBrowser({
  open,
  purpose,
  initialPath = null,
  backend,
  lang,
  onClose,
  onSelectInputs,
  onSelectOutput,
}: AppPathBrowserProps) {
  const dict = getDictionary(lang);
  const [listing, setListing] = useState<DirectoryListing | null>(null);
  const [pathInput, setPathInput] = useState("");
  const [selectedPaths, setSelectedPaths] = useState<Set<string>>(new Set());
  const [error, setError] = useState<string | null>(null);
  const [loading, setLoading] = useState(false);

  const loadPath = useCallback(
    async (targetPath: string | null) => {
      setLoading(true);
      setError(null);
      try {
        const res = await backend.invoke("browse_directory", {
          path: targetPath,
          purpose,
        });
        setListing(res);
        setPathInput(res.path ?? "");
        setSelectedPaths(new Set());
      } catch (err) {
        setError(localizeError(err as Failure, lang));
      } finally {
        setLoading(false);
      }
    },
    [backend, lang, purpose],
  );

  useEffect(() => {
    if (!open) return;
    void loadPath(initialPath);
  }, [open, initialPath, loadPath]);

  const toggleSelect = (path: string, checked?: boolean) => {
    setSelectedPaths((prev) => {
      const next = new Set(prev);
      const shouldCheck = checked ?? !next.has(path);
      if (shouldCheck) {
        next.add(path);
      } else {
        next.delete(path);
      }
      return next;
    });
  };

  const crumbs = buildBreadcrumbs(listing?.path ?? null, dict.browser.rootCrumb);
  const title = purpose === "input" ? dict.browser.inputTitle : dict.browser.outputTitle;

  const footer = (
    <>
      <AppButton variant="ghost" onClick={onClose}>
        {dict.app.cancel}
      </AppButton>
      {purpose === "input" ? (
        <>
          {listing?.path ? (
            <AppButton
              variant="secondary"
              onClick={() => {
                onSelectInputs?.([listing.path!]);
                onClose();
              }}
            >
              {dict.browser.importCurrentDir}
            </AppButton>
          ) : null}
          <AppButton
            variant="primary"
            disabled={selectedPaths.size === 0}
            onClick={() => {
              onSelectInputs?.(Array.from(selectedPaths));
              onClose();
            }}
          >
            {interpolate(dict.browser.importSelected, { count: selectedPaths.size })}
          </AppButton>
        </>
      ) : (
        <AppButton
          variant="primary"
          disabled={!listing?.path || !listing.writable}
          onClick={() => {
            if (listing?.path && listing.writable) {
              onSelectOutput?.(listing.path);
              onClose();
            }
          }}
        >
          {dict.browser.selectThisDir}
        </AppButton>
      )}
    </>
  );

  return (
    <AppDialog
      open={open}
      title={title}
      size="lg"
      closeLabel={dict.app.close}
      onClose={onClose}
      footer={footer}
    >
      <form
        className="path-bar"
        onSubmit={(e) => {
          e.preventDefault();
          const trimmed = pathInput.trim();
          void loadPath(trimmed === "" ? null : trimmed);
        }}
      >
        <AppButton
          variant="secondary"
          size="sm"
          disabled={loading || listing?.path === null}
          onClick={() => void loadPath(listing?.parent_path ?? null)}
        >
          {dict.browser.goUp}
        </AppButton>
        <input
          type="text"
          className="app-input path-bar__input mono"
          aria-label={dict.browser.currentFolder}
          placeholder={dict.browser.pathPlaceholder}
          value={pathInput}
          onChange={(e) => setPathInput(e.target.value)}
        />
        <AppButton type="submit" variant="secondary" size="sm" disabled={loading}>
          {dict.browser.go}
        </AppButton>
      </form>

      <nav className="breadcrumbs" aria-label={dict.browser.currentFolder}>
        {crumbs.map((crumb, idx) => {
          const isLast = idx === crumbs.length - 1;
          return (
            <span key={`${crumb.label}-${idx}`} className="breadcrumbs__item">
              {idx > 0 ? <ChevronRightIcon size={12} /> : null}
              <button
                type="button"
                className={isLast ? "breadcrumbs__btn breadcrumbs__btn--current" : "breadcrumbs__btn"}
                disabled={loading || isLast}
                onClick={() => void loadPath(crumb.path)}
              >
                {crumb.label}
              </button>
            </span>
          );
        })}
      </nav>

      {error ? (
        <div className="app-banner app-banner--error" role="alert">
          <span>{error}</span>
        </div>
      ) : null}

      {purpose === "output" && listing?.path !== null && listing ? (
        <div className={listing.writable ? "app-badge app-badge--ok" : "app-badge app-badge--warn"}>
          {listing.writable ? dict.browser.writableOk : dict.browser.writableNo}
        </div>
      ) : null}

      <div className="browser-list" role="region" aria-label={listing?.path ?? dict.browser.rootLabel}>
        {listing && listing.entries.length === 0 ? (
          <div className="browser-empty">{dict.browser.emptyDir}</div>
        ) : (
          listing?.entries.map((entry) => {
            const isDir = entry.kind === "directory";
            const checked = selectedPaths.has(entry.path);
            return (
              <div
                key={entry.path}
                className={checked ? "browser-entry browser-entry--selected" : "browser-entry"}
              >
                <div className="browser-entry__left">
                  {purpose === "input" ? (
                    <AppCheckbox
                      checked={checked}
                      onChange={(next) => toggleSelect(entry.path, next)}
                      ariaLabel={interpolate(dict.browser.selectItem, { name: entry.name })}
                      label={<span className="sr-only">{entry.name}</span>}
                    />
                  ) : null}
                  {isDir ? (
                    <button
                      type="button"
                      className="browser-entry__open"
                      onClick={() => void loadPath(entry.path)}
                    >
                      <FolderIcon size={15} />
                      <span className="browser-entry__name">{entry.name}</span>
                    </button>
                  ) : (
                    <button
                      type="button"
                      className="browser-entry__open"
                      onClick={() => {
                        if (purpose === "input") toggleSelect(entry.path);
                      }}
                    >
                      <AudioFileIcon size={15} />
                      <span className="browser-entry__name">{entry.name}</span>
                    </button>
                  )}
                </div>
                <span className="app-badge">
                  {isDir ? dict.browser.folderBadge : dict.browser.fileBadge}
                </span>
              </div>
            );
          })
        )}
      </div>
    </AppDialog>
  );
}
