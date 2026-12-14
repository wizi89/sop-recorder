import type { ReactNode } from "react";

/** Focus ring for every control in the settings window (DESIGN: Ink Teal, 2px). */
export const FOCUS =
  "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-accent-ink";

/** A native select on an inset row: the pane colour lifts it off the row. */
export const SELECT = `h-9 shrink-0 max-w-[13rem] rounded-control bg-pane px-3 text-sm text-ink shadow-pane disabled:opacity-60 ${FOCUS}`;

/** The rows of one group: inset tone, split by 2px of the pane, no rules. */
export function Panel({ children }: { children: ReactNode }) {
  return (
    <div className="flex flex-col gap-0.5 overflow-hidden rounded-pane">
      {children}
    </div>
  );
}

/** A hint under a label or below a row: 12px, muted. */
export function Hint({ id, children }: { id?: string; children: ReactNode }) {
  return (
    <p id={id} className="mt-1 text-xs leading-normal text-ink-muted">
      {children}
    </p>
  );
}

/**
 * One setting: the label on the left, the control on the right, and under
 * both the full width for an optional hint and for `below`, such as a folder
 * field.
 */
export function Row({
  label,
  htmlFor,
  hint,
  hintId,
  control,
  below,
}: {
  label: ReactNode;
  htmlFor?: string;
  hint?: ReactNode;
  hintId?: string;
  control?: ReactNode;
  below?: ReactNode;
}) {
  return (
    <div className="bg-inset px-4 py-3">
      <div
        className={`flex items-center justify-between gap-4 ${control ? "min-h-9" : ""}`}
      >
        <label
          htmlFor={htmlFor}
          className="min-w-0 text-sm font-medium leading-snug text-ink"
        >
          {label}
        </label>
        {control}
      </div>
      {hint && <Hint id={hintId}>{hint}</Hint>}
      {below}
    </div>
  );
}

export function Switch({
  id,
  checked,
  disabled,
  describedBy,
  onChange,
}: {
  id: string;
  checked: boolean;
  disabled?: boolean;
  describedBy?: string;
  onChange: () => void;
}) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-describedby={describedBy}
      className={`switch-track ${FOCUS}`}
      data-checked={checked}
      disabled={disabled}
      onClick={onChange}
    >
      <span className="switch-thumb" style={{ left: checked ? 21 : 3 }} />
    </button>
  );
}

/** A path in a field with one action beside it ("Wählen", "Anzeigen"). */
export function PathField({
  id,
  value,
  readOnly,
  disabled,
  onChange,
  action,
  actionDisabled,
  onAction,
}: {
  id: string;
  value: string;
  readOnly?: boolean;
  disabled?: boolean;
  onChange?: (value: string) => void;
  action: string;
  actionDisabled?: boolean;
  onAction: () => void;
}) {
  const ink = readOnly ? "text-ink-secondary" : "text-ink";
  return (
    <div className="mt-2 flex gap-2">
      <div
        className={`relative min-w-0 flex-1 ${disabled ? "opacity-60" : ""}`}
      >
        <input
          id={id}
          type="text"
          value={value}
          readOnly={readOnly}
          disabled={disabled}
          title={value}
          onChange={(e) => onChange?.(e.target.value)}
          className={`peer h-9 w-full rounded-control bg-pane px-3 text-sm text-transparent shadow-pane ${readOnly ? "focus:text-ink-secondary" : "focus:text-ink"} ${FOCUS}`}
        />
        {/* At rest the path is cut at its start, so the folder's own name
            stays visible; the field shows it whole while it has focus. */}
        <span
          aria-hidden="true"
          className={`pointer-events-none absolute inset-y-0 right-3 left-3 flex items-center text-sm peer-focus:hidden ${ink}`}
        >
          <span className="w-full truncate text-left [direction:rtl]">
            <bdi>{value}</bdi>
          </span>
        </span>
      </div>
      <button
        type="button"
        onClick={onAction}
        disabled={actionDisabled}
        className={`btn-secondary h-9 shrink-0 px-4 text-sm disabled:opacity-60 ${FOCUS}`}
      >
        {action}
      </button>
    </div>
  );
}

// One stroke set: 24 grid, 1.75 stroke, round caps (DESIGN.md).
export function Icon({
  size,
  children,
}: {
  size: number;
  children: ReactNode;
}) {
  return (
    <svg
      aria-hidden="true"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.75"
      strokeLinecap="round"
      strokeLinejoin="round"
      className="shrink-0"
    >
      {children}
    </svg>
  );
}

/** A neutral, centred message for a page without a list; `alert` for a
 *  failure, so it is announced at once. */
export function Status({
  icon,
  title,
  body,
  action,
  alert,
}: {
  icon: ReactNode;
  title: string;
  body: string;
  action?: ReactNode;
  alert?: boolean;
}) {
  return (
    <div
      role={alert ? "alert" : "status"}
      className="flex flex-col items-center rounded-pane bg-inset px-6 py-8 text-center"
    >
      <span className="mb-3 flex size-10 items-center justify-center rounded-full bg-pane text-ink-muted shadow-pane">
        <Icon size={20}>{icon}</Icon>
      </span>
      <p className="text-sm font-semibold text-ink">{title}</p>
      <p className="mt-1 max-w-xs text-sm leading-normal text-balance text-ink-secondary">
        {body}
      </p>
      {action}
    </div>
  );
}
