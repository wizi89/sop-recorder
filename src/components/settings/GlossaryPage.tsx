import { type ReactNode, useCallback, useEffect, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useTranslation } from "../../hooks/useTranslation";
import {
  getOrgGlossary,
  getWebappUrl,
  type OrgGlossary,
} from "../../lib/tauri";
import { FOCUS } from "./controls";

/** Where the org glossary is edited: the web app's Wörterbuch tab. */
export const GLOSSARY_EDIT_PATH = "/account?tab=woerterbuch";

type Load =
  | { kind: "loading" }
  | { kind: "ready"; glossary: OrgGlossary }
  /** The server does not offer the glossary (an older build answers 404). */
  | { kind: "unavailable" }
  | { kind: "failed"; retrying: boolean };

// One stroke set: 24 grid, 1.75 stroke, round caps (DESIGN.md).
function Icon({ size, children }: { size: number; children: ReactNode }) {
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

const BOOK = (
  <path d="M4 19.5v-15A2.5 2.5 0 0 1 6.5 2H19a1 1 0 0 1 1 1v18a1 1 0 0 1-1 1H6.5a1 1 0 0 1 0-5H20" />
);
const CLOUD_OFF = (
  <path d="m2 2 20 20M5.78 5.78A7 7 0 0 0 9 19h8.5a4.5 4.5 0 0 0 1.31-.2M21.53 16.8A4.5 4.5 0 0 0 17.5 10h-1.79A7 7 0 0 0 9.2 5.03" />
);

/** A neutral, centred message for a page without a list. */
function Status({
  icon,
  title,
  body,
  action,
}: {
  icon: ReactNode;
  title: string;
  body: string;
  action?: ReactNode;
}) {
  return (
    <div
      role="status"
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

/** For whoever may edit: terms are added in the web app, with a link there. */
function EditHint() {
  const { t } = useTranslation();
  const open = async () => {
    try {
      const base = await getWebappUrl();
      await openUrl(`${base.replace(/\/+$/, "")}${GLOSSARY_EDIT_PATH}`);
    } catch (e) {
      console.warn("Could not open the web app's Wörterbuch:", e);
    }
  };
  return (
    <div className="mb-4 flex gap-3 rounded-control bg-accent-soft px-4 py-3 text-accent-ink">
      <span className="mt-0.5">
        <Icon size={16}>
          <path d="M12 20h9M16.38 3.62a1 1 0 0 1 3 3L7.37 18.64a2 2 0 0 1-.86.5l-2.87.84a.5.5 0 0 1-.62-.62l.84-2.87a2 2 0 0 1 .5-.86z" />
        </Icon>
      </span>
      <div className="min-w-0 text-sm leading-normal">
        <p className="text-ink-secondary">{t("settings.glossary_edit_hint")}</p>
        <button
          type="button"
          onClick={() => void open()}
          className={`-mx-1 mt-1 inline-flex cursor-pointer items-center gap-1 rounded-chip border-none bg-transparent px-1 py-0 font-semibold text-accent-ink hover:underline ${FOCUS}`}
        >
          {t("settings.glossary_edit_link")}
          <Icon size={14}>
            <path d="M7 7h10v10M7 17 17 7" />
          </Icon>
        </button>
      </div>
    </div>
  );
}

/**
 * "Wörterbuch": the org glossary, read-only for every member. It is loaded
 * each time the page is shown; a server without it and a failed load each get
 * a neutral message, never an error.
 */
export function GlossaryPage() {
  const { t } = useTranslation();
  const [load, setLoad] = useState<Load>({ kind: "loading" });

  const fetchGlossary = useCallback(() => {
    getOrgGlossary()
      .then((glossary) =>
        setLoad(
          glossary ? { kind: "ready", glossary } : { kind: "unavailable" },
        ),
      )
      .catch((e) => {
        console.warn("Org glossary not loaded:", e);
        setLoad({ kind: "failed", retrying: false });
      });
  }, []);

  useEffect(fetchGlossary, [fetchGlossary]);

  // The button stays in place while it retries, so keyboard focus is not lost.
  const retry = () => {
    if (load.kind !== "failed" || load.retrying) return;
    setLoad({ kind: "failed", retrying: true });
    fetchGlossary();
  };

  return (
    <div aria-busy={load.kind === "loading"}>
      <p className="mb-4 text-sm leading-normal text-ink-secondary">
        {t("settings.glossary_intro")}
      </p>

      {load.kind === "loading" && (
        <>
          <span className="sr-only" role="status">
            {t("settings.glossary_loading")}
          </span>
          <div
            aria-hidden="true"
            className="grid grid-cols-2 gap-0.5 overflow-hidden rounded-pane"
          >
            {[60, 45, 70, 50, 40, 65].map((w) => (
              <div key={w} className="bg-inset px-4 py-2.5">
                <div
                  className="h-3.5 animate-pulse rounded-chip bg-ink/8 motion-reduce:animate-none"
                  style={{ width: `${w}%` }}
                />
              </div>
            ))}
          </div>
        </>
      )}

      {load.kind === "ready" && (
        <>
          {load.glossary.can_edit && <EditHint />}
          {load.glossary.terms.length === 0 ? (
            <Status
              icon={BOOK}
              title={t("settings.glossary_empty_title")}
              body={t("settings.glossary_empty")}
            />
          ) : (
            <>
              <p className="mb-2 text-xs font-semibold text-ink-muted">
                {load.glossary.terms.length === 1
                  ? t("settings.glossary_count_one")
                  : t("settings.glossary_count", {
                      count: load.glossary.terms.length,
                    })}
              </p>
              <ul
                aria-label={t("settings.glossary_list")}
                className="grid grid-cols-2 gap-0.5 overflow-hidden rounded-pane"
              >
                {load.glossary.terms.map((term) => (
                  <li
                    key={term.id}
                    className="bg-inset px-4 py-2 text-sm leading-snug text-ink select-text [overflow-wrap:anywhere]"
                  >
                    {term.term}
                  </li>
                ))}
              </ul>
            </>
          )}
        </>
      )}

      {load.kind === "unavailable" && (
        <Status
          icon={BOOK}
          title={t("settings.glossary_unavailable_title")}
          body={t("settings.glossary_unavailable")}
        />
      )}

      {load.kind === "failed" && (
        <Status
          icon={CLOUD_OFF}
          title={t("settings.glossary_failed_title")}
          body={t("settings.glossary_failed")}
          action={
            <button
              type="button"
              onClick={retry}
              aria-disabled={load.retrying}
              className={`btn-secondary mt-4 h-9 px-5 text-sm aria-disabled:opacity-60 ${FOCUS}`}
            >
              {load.retrying
                ? t("settings.loading")
                : t("settings.glossary_retry")}
            </button>
          }
        />
      )}
    </div>
  );
}
