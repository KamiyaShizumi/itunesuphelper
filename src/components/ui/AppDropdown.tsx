// SPDX-License-Identifier: GPL-3.0-or-later

import { useEffect, useId, useLayoutEffect, useRef, useState, type KeyboardEvent } from "react";
import { CheckIcon, ChevronDownIcon } from "./Icons.tsx";

export interface DropdownOption<T extends string> {
  value: T;
  label: string;
}

export interface AppDropdownProps<T extends string> {
  ariaLabel: string;
  options: readonly DropdownOption<T>[];
  value: T;
  onChange: (value: T) => void;
  disabled?: boolean;
  displayLabel?: string;
  badge?: string;
  badgeAccent?: boolean;
}

export function AppDropdown<T extends string>({
  ariaLabel,
  options,
  value,
  onChange,
  disabled = false,
  displayLabel,
  badge,
  badgeAccent = false,
}: AppDropdownProps<T>) {
  const [open, setOpen] = useState(false);
  const [openUp, setOpenUp] = useState(false);
  const [activeIndex, setActiveIndex] = useState(() => Math.max(0, options.findIndex((o) => o.value === value)));
  const rootRef = useRef<HTMLDivElement>(null);
  const triggerRef = useRef<HTMLButtonElement>(null);
  const listId = useId();

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: MouseEvent) => {
      if (rootRef.current && !rootRef.current.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown);
    return () => document.removeEventListener("mousedown", onPointerDown);
  }, [open]);

  useLayoutEffect(() => {
    if (!open || !triggerRef.current) return;
    const rect = triggerRef.current.getBoundingClientRect();
    const spaceBelow = window.innerHeight - rect.bottom;
    const spaceAbove = rect.top;
    setOpenUp(spaceBelow < 210 && spaceAbove > spaceBelow);
  }, [open]);

  const currentOption = options.find((o) => o.value === value);

  const selectIndex = (index: number) => {
    const option = options[index];
    if (option) {
      onChange(option.value);
    }
    setOpen(false);
  };

  const handleKeyDown = (event: KeyboardEvent<HTMLButtonElement>) => {
    if (disabled) return;
    if (!open) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp" || event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        setActiveIndex(Math.max(0, options.findIndex((o) => o.value === value)));
        setOpen(true);
      }
      return;
    }

    switch (event.key) {
      case "ArrowDown":
        event.preventDefault();
        setActiveIndex((prev) => (prev + 1) % options.length);
        break;
      case "ArrowUp":
        event.preventDefault();
        setActiveIndex((prev) => (prev - 1 + options.length) % options.length);
        break;
      case "Home":
        event.preventDefault();
        setActiveIndex(0);
        break;
      case "End":
        event.preventDefault();
        setActiveIndex(options.length - 1);
        break;
      case "Enter":
      case " ":
        event.preventDefault();
        selectIndex(activeIndex);
        break;
      case "Escape":
        event.preventDefault();
        setOpen(false);
        break;
    }
  };

  return (
    <div ref={rootRef} className="app-dropdown">
      <button
        ref={triggerRef}
        type="button"
        className="app-dropdown__trigger"
        aria-label={ariaLabel}
        aria-haspopup="listbox"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        disabled={disabled}
        onClick={() => {
          setActiveIndex(Math.max(0, options.findIndex((o) => o.value === value)));
          setOpen((prev) => !prev);
        }}
        onKeyDown={handleKeyDown}
      >
        <span className="app-dropdown__trigger-main">
          {badge ? (
            <span className={badgeAccent ? "app-dropdown__pill app-dropdown__pill--accent" : "app-dropdown__pill"}>
              {badge}
            </span>
          ) : null}
          <span className="app-dropdown__value">{displayLabel ?? currentOption?.label ?? value}</span>
        </span>
        <ChevronDownIcon size={13} />
      </button>
      {open ? (
        <ul
          id={listId}
          role="listbox"
          aria-label={ariaLabel}
          className={openUp ? "app-dropdown__menu app-dropdown__menu--up" : "app-dropdown__menu"}
        >
          {options.map((option, index) => {
            const selected = option.value === value;
            const active = index === activeIndex;
            return (
              <li
                key={option.value}
                role="option"
                aria-selected={selected}
                className={[
                  "app-dropdown__option",
                  active ? "app-dropdown__option--active" : "",
                  selected ? "app-dropdown__option--selected" : "",
                ]
                  .filter(Boolean)
                  .join(" ")}
                onMouseEnter={() => setActiveIndex(index)}
                onClick={() => selectIndex(index)}
              >
                <span>{option.label}</span>
                {selected ? <CheckIcon size={12} /> : null}
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
