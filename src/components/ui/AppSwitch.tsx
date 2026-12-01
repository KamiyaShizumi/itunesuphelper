// SPDX-License-Identifier: GPL-3.0-or-later

import { useId } from "react";

export interface AppSwitchProps {
  label: string;
  description?: string;
  checked: boolean;
  onChange: (checked: boolean) => void;
  disabled?: boolean;
}

export function AppSwitch({
  label,
  description,
  checked,
  onChange,
  disabled = false,
}: AppSwitchProps) {
  const labelId = useId();
  const descId = useId();

  return (
    <div className="app-switch-row">
      <div className="app-switch-label">
        <span id={labelId} className="app-switch-label__title">
          {label}
        </span>
        {description ? (
          <span id={descId} className="app-switch-label__desc">
            {description}
          </span>
        ) : null}
      </div>
      <button
        type="button"
        role="switch"
        aria-checked={checked}
        aria-labelledby={labelId}
        aria-describedby={description ? descId : undefined}
        disabled={disabled}
        className="app-switch"
        onClick={() => onChange(!checked)}
      >
        <span className="app-switch__thumb" aria-hidden="true" />
      </button>
    </div>
  );
}
