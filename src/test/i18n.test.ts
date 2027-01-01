import { describe, it, expect } from "vitest";
import { t } from "../i18n";
import de from "../i18n/de";

describe("i18n", () => {
  it("returns the German translation for known keys", () => {
    expect(t("login.email")).toBe("E-Mail");
    expect(t("login.password")).toBe("Passwort");
    expect(t("status.ready")).toBe("Bereit");
    expect(t("status.start")).toBe("Aufnahme starten");
    expect(t("status.stop")).toBe("Aufnahme stoppen");
  });

  it("substitutes placeholders", () => {
    expect(t("update.available", { version: "0.7.7" })).toBe(
      "Version 0.7.7 verfügbar",
    );
  });

  it("returns the key itself for unknown keys", () => {
    // @ts-expect-error testing unknown key
    expect(t("nonexistent.key")).toBe("nonexistent.key");
  });

  it("has all required UI keys", () => {
    const requiredKeys = [
      // Login
      "login.email",
      "login.password",
      "login.sign_in",
      "login.signing_in",
      "login.forgot_password",
      "login.sign_out",
      // Browser sign-in
      "login.browser_sign_in",
      "login.browser_waiting",
      "login.browser_waiting_hint",
      "login.browser_cancel",
      "login.browser_cancelled",
      "login.browser_timeout",
      "login.browser_verification",
      "login.browser_denied",
      "login.browser_unsupported",
      "login.without_browser",
      "login.with_browser_instead",
      // Recording
      "status.ready",
      "status.start",
      "status.stop",
      "status.done_uploaded",
      "status.open_folder",
      "status.retry",
      // Settings
      "settings.title",
      "settings.hide_screenshots",
      "settings.workflows_dir",
      "settings.logs_dir",
      "settings.save",
      "settings.cancel",
      // PII blocked modal
      "pii.title",
      "pii.message",
      "pii.settings_hint",
      "pii.dismiss",
      "pii.copy",
      "pii.copied",
      "pii.link_legal",
      "pii.link_privacy",
      "pii.link_terms",
      // PII disable confirmation
      "pii.confirm_title",
      "pii.confirm_intro",
      "pii.confirm_explain",
      "pii.confirm_limits",
      "pii.confirm_responsibility",
      "pii.confirm_scope",
      "pii.confirm_accept",
      "pii.confirm_cancel",
      // PII disabled chip
      "pii.disabled_chip",
      // Tray
      "tray.show",
      "tray.hide",
      "tray.quit",
      // Errors
      "network.connection_failed",
      "network.session_expired",
    ];

    for (const key of requiredKeys) {
      expect(de).toHaveProperty(key);
      expect((de as Record<string, string>)[key]).toBeTruthy();
    }
  });

  it("promises only what the server does", () => {
    // The audio goes, the screenshots and the transcript stay.
    const notice = t("review.upload_notice");
    expect(notice).toContain("Der Ton wird nach der Verarbeitung");
    expect(notice).toContain("Screenshots und Transkript bleiben");
    expect(notice).toContain("aus Sicherungskopien erst später");
    expect(t("settings.privacy_retention")).toContain(
      "bis Sie die Anleitung löschen. In Sicherungskopien bleiben sie noch eine Zeit lang erhalten.",
    );
    // Without a word such as "Steuer-ID" before it, such a number is not found.
    expect(t("pii.confirm_explain")).toContain("„Steuer-ID“ davor steht");
    // Names, addresses, passwords and confidential content are not detected.
    expect(t("pii.confirm_explain")).not.toMatch(
      /Namen|Anschrift|Passw|vertraulich|sensibl|Telefon/,
    );
    for (const kind of ["Namen", "Anschriften", "Passwörter", "vertrauliche"])
      expect(t("pii.confirm_limits")).toContain(kind);
  });

  it("uses proper German umlauts (not ASCII substitutes)", () => {
    // Spot check specific strings that must have umlauts
    expect(t("status.open_folder")).toContain("ö"); // Ordner offnen -> Ordner öffnen
    expect(t("settings.workflows_dir")).not.toContain("ue"); // no ASCII substitutes
  });
});
