import { useState } from "react";
import { useTranslation } from "../hooks/useTranslation";
import { isDark, setDark } from "../lib/theme";
import { Row, Switch } from "./settings/controls";

/** Light/dark for every recorder window; applies at once, not on save. */
export function ThemeSwitch() {
  const { t } = useTranslation();
  const [dark, setDarkState] = useState(isDark);
  const toggle = () => {
    setDark(!dark);
    setDarkState(!dark);
  };
  return (
    <Row
      label={t("settings.dark_mode")}
      htmlFor="dark-mode"
      control={<Switch id="dark-mode" checked={dark} onChange={toggle} />}
    />
  );
}
