// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react";
import {
  formatDecimalBytes,
  getDictionary,
  interpolate,
  localizeError,
  type Language,
} from "@/i18n/index.ts";
import type { Backend, Failure, Settings, SettingsValues, StorageCategory, StorageUsage } from "@ipc/types.ts";
import { AppButton } from "./ui/AppButton.tsx";
import { AppCheckbox } from "./ui/AppCheckbox.tsx";
import { AppDialog } from "./ui/AppDialog.tsx";
import { AppSegmentedControl } from "./ui/AppSegmentedControl.tsx";
import { AppSwitch } from "./ui/AppSwitch.tsx";

export interface SettingsModalProps {
  open: boolean;
  backend: Backend;
  settings: Settings;
  lang: Language;
  onClose: () => void;
  onUpdateSettings: (changes: Partial<SettingsValues>) => Promise<Settings | null>;
  onChooseOutputDir: () => void;
  onOpenAbout: () => void;
}

export function SettingsModal({
  open,
  backend,
  settings,
  lang,
  onClose,
  onUpdateSettings,
  onChooseOutputDir,
  onOpenAbout,
}: SettingsModalProps) {
  const dict = getDictionary(lang);
  const [usage, setUsage] = useState<StorageUsage | null>(null);
  const [selectedCategories, setSelectedCategories] = useState<Set<StorageCategory>>(new Set());
  const [confirmCleanOpen, setConfirmCleanOpen] = useState(false);
  const [pendingCategories, setPendingCategories] = useState<StorageCategory[]>([]);
  const [cleanNotice, setCleanNotice] = useState<string | null>(null);
  const [cleanIssues, setCleanIssues] = useState<{ category: StorageCategory; error: Failure }[]>([]);

  useEffect(() => {
    if (!open) return;
    setCleanNotice(null);
    setCleanIssues([]);
    void backend.invoke("get_storage_usage", {}).then((res) => {
      setUsage(res);
      setSelectedCategories(
        new Set(res.categories.filter((c) => c.cleanable_bytes > 0).map((c) => c.category)),
      );
    });
  }, [open, backend]);

  const totalBytes = usage?.categories.reduce((sum, c) => sum + c.bytes, 0) ?? 0;
  const totalCleanableBytes = usage?.categories.reduce((sum, c) => sum + c.cleanable_bytes, 0) ?? 0;
  const selectedCleanableBytes =
    usage?.categories
      .filter((c) => selectedCategories.has(c.category))
      .reduce((sum, c) => sum + c.cleanable_bytes, 0) ?? 0;

  const toggleCategory = (cat: StorageCategory, checked: boolean) => {
    setSelectedCategories((prev) => {
      const next = new Set(prev);
      if (checked) next.add(cat);
      else next.delete(cat);
      return next;
    });
  };

  const executeClean = async (categories: StorageCategory[]) => {
    setConfirmCleanOpen(false);
    try {
      const res = await backend.invoke("clean_storage", { categories });
      setUsage(res.usage);
      setCleanNotice(
        interpolate(dict.settings.cleanResultNotice, {
          bytes: formatDecimalBytes(res.removed_bytes, lang),
        }),
      );
      setCleanIssues(res.issues);
      setSelectedCategories(
        new Set(res.usage.categories.filter((c) => c.cleanable_bytes > 0).map((c) => c.category)),
      );
    } catch (err) {
      setCleanNotice(localizeError(err as Failure, lang));
    }
  };

  return (
    <>
      <AppDialog
        open={open}
        title={dict.settings.title}
        size="lg"
        className="settings-dialog"
        closeLabel={dict.app.close}
        onClose={onClose}
        footer={
          <>
            <AppButton variant="ghost" onClick={onOpenAbout} className="dialog-footer-left">
              {dict.settings.openAbout}
            </AppButton>
            <AppButton variant="primary" onClick={onClose}>
              {dict.app.close}
            </AppButton>
          </>
        }
      >
        <section className="settings-section">
          <h3 className="settings-section__title">{dict.settings.generalTitle}</h3>

          <AppSwitch
            label={dict.settings.autoPresetTitle}
            description={dict.settings.autoPresetDesc}
            checked={settings.automatic_preset}
            onChange={(checked) => void onUpdateSettings({ automatic_preset: checked })}
          />

          <div className="app-switch-row">
            <div className="app-switch-label">
              <span className="app-switch-label__title">{dict.settings.languageTitle}</span>
              <span className="app-switch-label__desc">{dict.settings.languageDesc}</span>
            </div>
            <AppSegmentedControl<Language>
              ariaLabel={dict.settings.languageTitle}
              value={settings.language}
              options={[
                { value: "zh-CN", label: "简体中文" },
                { value: "en", label: "English" },
              ]}
              onChange={(nextLang) => void onUpdateSettings({ language: nextLang })}
            />
          </div>
        </section>

        <section className="settings-section">
          <div className="settings-section__heading">
            <h3 className="settings-section__title">{dict.settings.outputTitle}</h3>
            <AppButton size="sm" variant="secondary" onClick={onChooseOutputDir}>
              {dict.settings.chooseOutput}
            </AppButton>
          </div>
          <span className="settings-path mono">
            {settings.output_directory ?? dict.settings.outputUnset}
          </span>
        </section>

        <section className="settings-section">
          <h3 className="settings-section__title">{dict.settings.storageTitle}</h3>
          {usage ? (
            <>
              <div className="storage-summary num">
                <span className="storage-summary__directory">
                  <span>{dict.settings.appDirLabel}</span>
                  <span className="settings-path mono">{usage.app_directory}</span>
                </span>
                <span>{interpolate(dict.settings.totalUsed, { bytes: formatDecimalBytes(totalBytes, lang) })}</span>
                <span>{interpolate(dict.settings.cleanable, { bytes: formatDecimalBytes(totalCleanableBytes, lang) })}</span>
              </div>

              <div className="storage-table">
                <div className="storage-table__head">
                  <span>{dict.settings.colCategory}</span>
                  <span className="storage-table__num">{dict.settings.colCleanable}</span>
                  <span className="storage-table__num">{dict.settings.colTotal}</span>
                </div>
                {usage.categories.map((cat) => {
                  const meta = dict.settings.categories[cat.category];
                  return (
                    <div key={cat.category} className="storage-table__row">
                      <AppCheckbox
                        checked={selectedCategories.has(cat.category)}
                        disabled={cat.cleanable_bytes === 0}
                        onChange={(checked) => toggleCategory(cat.category, checked)}
                        label={
                          <span>
                            <strong>{meta.name}</strong>
                            {cat.cleanable_bytes === 0 && cat.bytes > 0 ? (
                              <span className="app-badge storage-table__protected">
                                {dict.settings.inUseProtected}
                              </span>
                            ) : null}
                            <span className="storage-table__desc">{meta.desc}</span>
                          </span>
                        }
                      />
                      <span className="storage-table__num num">
                        {formatDecimalBytes(cat.cleanable_bytes, lang)}
                      </span>
                      <span className="storage-table__num storage-table__total num">
                        {formatDecimalBytes(cat.bytes, lang)}
                      </span>
                    </div>
                  );
                })}
              </div>

              <div className="preflight-footnote">{dict.settings.protectedNote}</div>

              {cleanNotice ? (
                <div className="app-banner" role="status">
                  <span>{cleanNotice}</span>
                </div>
              ) : null}

              {cleanIssues.length > 0 ? (
                <div className="app-banner app-banner--warn">
                  <div className="app-banner__body">
                    <strong>{dict.settings.cleanIssueNotice}</strong>
                    <ul className="app-banner__list">
                      {cleanIssues.map((issue) => (
                        <li key={issue.category}>
                          {dict.settings.categories[issue.category].name}: {localizeError(issue.error, lang)}
                        </li>
                      ))}
                    </ul>
                  </div>
                </div>
              ) : null}

              <div className="storage-actions">
                <AppButton
                  size="sm"
                  variant="secondary"
                  disabled={selectedCleanableBytes === 0}
                  onClick={() => {
                    setPendingCategories(Array.from(selectedCategories));
                    setConfirmCleanOpen(true);
                  }}
                >
                  {interpolate(dict.settings.cleanSelected, {
                    bytes: formatDecimalBytes(selectedCleanableBytes, lang),
                  })}
                </AppButton>
                <AppButton
                  size="sm"
                  variant="danger"
                  disabled={totalCleanableBytes === 0}
                  onClick={() => {
                    setPendingCategories(
                      usage.categories.filter((c) => c.cleanable_bytes > 0).map((c) => c.category),
                    );
                    setConfirmCleanOpen(true);
                  }}
                >
                  {dict.settings.cleanAllNonEssential}
                </AppButton>
              </div>
            </>
          ) : null}
        </section>
      </AppDialog>

      <AppDialog
        open={confirmCleanOpen}
        title={dict.settings.cleanConfirmTitle}
        size="md"
        closeLabel={dict.app.close}
        onClose={() => setConfirmCleanOpen(false)}
        footer={
          <>
            <AppButton variant="ghost" onClick={() => setConfirmCleanOpen(false)}>
              {dict.app.cancel}
            </AppButton>
            <AppButton variant="danger" onClick={() => void executeClean(pendingCategories)}>
              {dict.settings.cleanConfirmAction}
            </AppButton>
          </>
        }
      >
        <p className="preflight-intro">{dict.settings.cleanConfirmDesc}</p>
        <ul className="app-banner__list">
          {pendingCategories.map((cat) => (
            <li key={cat}>{dict.settings.categories[cat].name}</li>
          ))}
        </ul>
      </AppDialog>
    </>
  );
}
