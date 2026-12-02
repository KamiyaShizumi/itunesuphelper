// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useState } from "react";
import { getDictionary, type Language } from "@/i18n/index.ts";
import type { About, Backend } from "@ipc/types.ts";
import gplLicenseText from "../../LICENSE?raw";
import iconPng from "../../art/icon/final/ui-256.png";
import { AppButton } from "./ui/AppButton.tsx";
import { AppDialog } from "./ui/AppDialog.tsx";

export interface AboutModalProps {
  open: boolean;
  backend: Backend;
  lang: Language;
  onClose: () => void;
}

export function AboutModal({ open, backend, lang, onClose }: AboutModalProps) {
  const dict = getDictionary(lang);
  const [about, setAbout] = useState<About | null>(null);
  const [showLicense, setShowLicense] = useState(false);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!open) return;
    setShowLicense(false);
    void backend.invoke("get_about", {}).then(setAbout);
  }, [open, backend]);

  const versionDisplay = about
    ? about.version
      ? `${about.version}${about.build_week_utc ? ` (${about.build_week_utc})` : ""}`
      : dict.app.notProvided
    : dict.app.unknown;

  const copyDiagnostics = async () => {
    if (!about) return;
    const payload = [
      `Name: ${about.name}`,
      `Version: ${about.version ?? "N/A"}`,
      `Build Week (UTC): ${about.build_week_utc ?? "N/A"}`,
      `Built At (UTC): ${about.built_at_utc ?? "N/A"}`,
      `Commit: ${about.commit ?? "N/A"}`,
      `Build Type: ${about.build_type ?? "N/A"}`,
      `Target: ${about.target ?? "N/A"}`,
      `License: ${about.license}`,
      `Backend Mode: ${backend.mode}`,
      `Dependencies: ${about.dependencies.map((d) => `${d.name} ${d.version ?? "?"} (${d.license ?? "?"})`).join("; ") || "None"}`,
    ].join("\n");
    try {
      await navigator.clipboard?.writeText(payload);
      setCopied(true);
      setTimeout(() => setCopied(false), 1800);
    } catch {
      // Clipboard unavailable
    }
  };

  return (
    <AppDialog
      open={open}
      title={dict.about.title}
      size="lg"
      closeLabel={dict.app.close}
      onClose={onClose}
      footer={
        <>
          <AppButton variant="secondary" onClick={() => void copyDiagnostics()} className="dialog-footer-left">
            {copied ? dict.app.copied : dict.about.copyDiagnostics}
          </AppButton>
          <AppButton variant="primary" onClick={onClose}>
            {dict.app.close}
          </AppButton>
        </>
      }
    >
      <div className="about-hero">
        <img src={iconPng} alt="" className="about-hero__icon" />
        <div className="about-hero__meta">
          <h3 className="about-hero__name">{about?.name ?? dict.app.name}</h3>
          <p className="about-hero__tagline">{dict.app.tagline}</p>
          <div className="about-hero__links">
            <span className="about-hero__dev">
              {dict.about.developerLabel}:{" "}
              <a
                href={about?.developer_url ?? "https://github.com/KamiyaShizumi"}
                target="_blank"
                rel="noopener noreferrer"
              >
                {about?.developer ?? "KamiyaShizumi"}
              </a>
            </span>
            <span className="app-badge mono">{about?.license ?? "GPL-3.0-or-later"}</span>
          </div>
        </div>
      </div>

      <div className="about-meta-grid">
        <div className="detail-kv">
          <span className="detail-kv__k">{dict.about.versionLabel}</span>
          <span className="detail-kv__v mono">{versionDisplay}</span>
        </div>
        <div className="detail-kv">
          <span className="detail-kv__k">{dict.about.builtAtUtc}</span>
          <span className="detail-kv__v mono">{about?.built_at_utc ?? dict.app.notProvided}</span>
        </div>
        <div className="detail-kv">
          <span className="detail-kv__k">{dict.about.commit}</span>
          <span className="detail-kv__v mono">{about?.commit ?? dict.app.notProvided}</span>
        </div>
        <div className="detail-kv">
          <span className="detail-kv__k">{dict.about.buildType} / {dict.about.target}</span>
          <span className="detail-kv__v mono">
            {about?.build_type ?? dict.app.notProvided} / {about?.target ?? dict.app.notProvided}
          </span>
        </div>
      </div>

      <div className="about-license-block">
        <div className="about-license-block__grant">{dict.about.licenseGrant}</div>
        <div>
          <AppButton
            size="sm"
            variant="secondary"
            aria-expanded={showLicense}
            onClick={() => setShowLicense((prev) => !prev)}
          >
            {showLicense ? dict.about.hideLicense : dict.about.viewLicense}
          </AppButton>
        </div>
        {showLicense ? <pre className="license-pre">{gplLicenseText}</pre> : null}
      </div>

      <div className="about-deps">
        <strong>{dict.about.dependenciesTitle}</strong>
        <ul className="app-banner__list">
          <li>{dict.about.frontFramework}</li>
          <li>{dict.about.frontFonts}</li>
          {about?.dependencies.map((dep) => (
            <li key={dep.name}>
              {dep.name} {dep.version ?? dict.app.unknown} ({dep.license ?? dict.app.unknown})
            </li>
          ))}
        </ul>
      </div>
    </AppDialog>
  );
}
