// SPDX-License-Identifier: GPL-3.0-or-later

import type { ButtonHTMLAttributes, ReactNode } from "react";

export interface AppButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  variant?: "primary" | "secondary" | "ghost" | "danger";
  size?: "sm" | "md";
  iconOnly?: boolean;
  children: ReactNode;
}

export function AppButton({
  variant = "secondary",
  size = "md",
  iconOnly = false,
  type = "button",
  className = "",
  children,
  ...rest
}: AppButtonProps) {
  const classes = [
    "app-btn",
    `app-btn--${variant}`,
    `app-btn--${size}`,
    iconOnly ? "app-btn--icon-only" : "",
    className,
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <button type={type} className={classes} {...rest}>
      {children}
    </button>
  );
}
