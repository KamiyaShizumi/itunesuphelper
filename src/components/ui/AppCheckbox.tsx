// SPDX-License-Identifier: GPL-3.0-or-later

import type { ReactNode } from "react";
import { CheckIcon } from "./Icons.tsx";

export interface AppCheckboxProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: ReactNode;
  ariaLabel?: string;
  disabled?: boolean;
}

export function AppCheckbox({
  checked,
  onChange,
  label,
  ariaLabel,
  disabled = false,
}: AppCheckboxProps) {
  return (
    <button
      type="button"
      role="checkbox"
      aria-checked={checked}
      aria-label={ariaLabel}
      disabled={disabled}
      className="app-checkbox"
      onClick={() => onChange(!checked)}
    >
      <span className="app-checkbox__box" aria-hidden="true">
        {checked ? <CheckIcon size={11} /> : null}
      </span>
      <span>{label}</span>
    </button>
  );
}
