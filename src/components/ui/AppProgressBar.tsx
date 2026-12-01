// SPDX-License-Identifier: GPL-3.0-or-later

export interface AppProgressBarProps {
  ariaLabel: string;
  value?: number | null;
  max?: number;
}

export function AppProgressBar({ ariaLabel, value = null, max = 100 }: AppProgressBarProps) {
  const isDeterminate = value !== null && max > 0;
  const pct = isDeterminate ? Math.min(100, Math.max(0, (value / max) * 100)) : undefined;

  return (
    <div
      className="app-progress"
      role="progressbar"
      aria-label={ariaLabel}
      aria-valuemin={isDeterminate ? 0 : undefined}
      aria-valuemax={isDeterminate ? max : undefined}
      aria-valuenow={isDeterminate ? value : undefined}
    >
      <div
        className={isDeterminate ? "app-progress__fill" : "app-progress__fill app-progress__fill--indeterminate"}
        style={isDeterminate ? { width: `${pct}%` } : undefined}
      />
    </div>
  );
}
