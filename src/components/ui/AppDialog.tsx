// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useId, useRef, type KeyboardEvent, type ReactNode } from "react";
import { AppButton } from "./AppButton.tsx";
import { CloseIcon } from "./Icons.tsx";

export interface AppDialogProps {
  open: boolean;
  title: string;
  size?: "md" | "lg";
  className?: string;
  dismissible?: boolean;
  closeLabel: string;
  onClose?: () => void;
  footer?: ReactNode;
  children: ReactNode;
}

export function AppDialog({
  open,
  title,
  size = "md",
  className = "",
  dismissible = true,
  closeLabel,
  onClose,
  footer,
  children,
}: AppDialogProps) {
  const titleId = useId();
  const dialogRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const previousFocus = document.activeElement as HTMLElement | null;
    const dialogEl = dialogRef.current;
    if (dialogEl) {
      const firstFocusable = dialogEl.querySelector<HTMLElement>(
        'button:not([disabled]), [href], input:not([disabled]), [tabindex]:not([tabindex="-1"])',
      );
      firstFocusable?.focus();
    }
    return () => {
      previousFocus?.focus?.();
    };
  }, [open]);

  if (!open) {
    return null;
  }

  const handleKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    if (event.key === "Escape" && dismissible && onClose) {
      event.stopPropagation();
      onClose();
      return;
    }
    if (event.key === "Tab" && dialogRef.current) {
      const focusables = Array.from(
        dialogRef.current.querySelectorAll<HTMLElement>(
          'button:not([disabled]), [href], input:not([disabled]), [tabindex]:not([tabindex="-1"])',
        ),
      );
      if (focusables.length === 0) return;
      const first = focusables[0];
      const last = focusables[focusables.length - 1];
      if (!first || !last) return;
      if (event.shiftKey && document.activeElement === first) {
        event.preventDefault();
        last.focus();
      } else if (!event.shiftKey && document.activeElement === last) {
        event.preventDefault();
        first.focus();
      }
    }
  };

  return (
    <div
      className="app-dialog-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget && dismissible && onClose) {
          onClose();
        }
      }}
    >
      <div
        ref={dialogRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby={titleId}
        className={`app-dialog app-dialog--${size} ${className}`.trim()}
        onKeyDown={handleKeyDown}
      >
        <div className="app-dialog__header">
          <h2 id={titleId} className="app-dialog__title">
            {title}
          </h2>
          {dismissible && onClose ? (
            <AppButton variant="ghost" size="sm" iconOnly aria-label={closeLabel} onClick={onClose}>
              <CloseIcon size={14} />
            </AppButton>
          ) : null}
        </div>
        <div className="app-dialog__body">{children}</div>
        {footer ? <div className="app-dialog__footer">{footer}</div> : null}
      </div>
    </div>
  );
}
