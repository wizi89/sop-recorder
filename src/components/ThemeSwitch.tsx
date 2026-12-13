import { useState } from "react";
import { useTranslation } from "../hooks/useTranslation";
import { isDark, setDark } from "../lib/theme";

/** Light/dark for every recorder window; applies at once, not on save. */
export function ThemeSwitch() {
  const { t } = useTranslation();
  const [dark, setDarkState] = useState(isDark);
  const toggle = () => {
    setDark(!dark);
    setDarkState(!dark);
  };
  return (
    <div className="flex items-center justify-between">
      <label className="label-sm">{t("settings.dark_mode")}</label>
      <button
        className="switch-track"
        role="switch"
        aria-checked={dark}
        aria-label={t("settings.dark_mode")}
        data-checked={dark}
        onClick={toggle}
      >
        <span className="switch-thumb" style={{ left: dark ? 21 : 3 }} />
      </button>
    </div>
  );
}
