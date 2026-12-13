/** The settings window's texts, kept apart so `de.ts` stays under the token cap. */
const settings = {
  "settings.title": "Einstellungen",
  "settings.page_glossary": "Wörterbuch",
  "settings.page_capture": "Aufnahme",
  "settings.page_privacy": "Datenschutz",
  "settings.page_general": "Allgemein",
  "settings.page_advanced": "Erweitert",
  "settings.hide_screenshots": "In Screenshots ausblenden",
  "settings.skip_pii_check": "PII-Prüfung überspringen",
  "settings.beta_updates": "Beta-Versionen erhalten",
  "settings.dark_mode": "Dunkler Modus",
  "settings.beta_updates_leaving":
    "Sie bleiben auf {version}, bis {stable} erscheint – ein Update setzt immer eine höhere Version voraus.",
  "settings.capture_area": "Aufnahmebereich",
  "settings.capture_active_window": "Aktives Fenster",
  "settings.capture_active_window_hint":
    "Gespeichert wird das Fenster, in dem geklickt wird, bei Dialogen zusammen mit dem zugehörigen Hauptfenster.",
  "settings.capture_monitor": "Ganzer Bildschirm",
  "settings.capture_monitor_warning":
    "Taskleiste, Benachrichtigungen und alle sichtbaren Fenster werden mit aufgenommen.",
  "settings.mask_passwords": "Passwortfelder schwärzen",
  "settings.mask_passwords_off": "Passwortfelder werden mit aufgenommen.",
  "settings.privacy_summary":
    "Beim Erstellen gehen die Screenshots, so wie sie auf dem Prüfbildschirm zu sehen sind, und der ganze Ton an den Server. Was sonst sichtbar ist, schwärzen Sie dort selbst; die Dateien auf Ihrem PC bleiben unverändert.",
  "settings.privacy_retention":
    "Screenshots, Transkripte und Anleitungen bleiben auf dem Server gespeichert, bis Sie die Anleitung löschen. Inhalte der KI-Aufrufe werden nicht gespeichert, außer Ihr Unternehmen hat das eingeschaltet.",
  "settings.privacy_link": "Mehr zum Datenschutz bei der Aufnahme",
  "settings.capture_mac_note":
    "Auf macOS wird immer der ganze Bildschirm aufgenommen. Fensteraufnahme und das Schwärzen von Passwortfeldern folgen später.",
  "settings.reveal": "Anzeigen",
  "settings.loading": "Wird geladen...",
  "settings.save_failed":
    "Einstellungen wurden nicht gespeichert: {error}. Das Fenster bleibt offen, damit nichts verloren geht.",
  "settings.workflows_dir": "Anleitungsverzeichnis",
  "settings.logs_dir": "Protokollverzeichnis",
  "settings.choose": "Wählen",
  "settings.upload_to": "Hochladen an",
  "settings.pipeline_label": "Pipeline-Version",
  "settings.model_label": "KI-Modell",
  "settings.save": "Speichern",
  "settings.cancel": "Abbrechen",
  "settings.error_reports": "Fehlerberichte",
  "settings.error_reports_ask": "Vor dem Senden fragen",
  "settings.error_reports_always": "Automatisch senden",
  "settings.error_reports_never": "Keine Fehlerberichte",
  "settings.error_reports_hint":
    "Wenn CogniClone abstürzt oder ein Fehler auftritt, kann ein Bericht an uns gesendet werden. Er enthält nie Aufnahmen, Screenshots oder deine E-Mail-Adresse.",
  "settings.error_reports_disabled_by_org":
    "Von Ihrer Organisation deaktiviert",
  "settings.glossary_intro":
    "Namen und Fachbegriffe deiner Organisation. CogniClone schreibt sie in Anleitungen so, wie sie hier stehen.",
  "settings.glossary_list": "Begriffe",
  "settings.glossary_count_one": "1 Begriff",
  "settings.glossary_count": "{count} Begriffe",
  "settings.glossary_loading": "Wörterbuch wird geladen...",
  "settings.glossary_edit_hint":
    "Begriffe fügst du in der Web-App hinzu, unter Einstellungen → Wörterbuch.",
  "settings.glossary_edit_link": "In der Web-App öffnen",
  "settings.glossary_empty_title": "Noch keine Begriffe",
  "settings.glossary_empty":
    "Deine Organisation hat noch keine Begriffe eingetragen.",
  "settings.glossary_unavailable_title": "Noch nicht verfügbar",
  "settings.glossary_unavailable":
    "Das Wörterbuch steht hier bald zur Verfügung.",
  "settings.glossary_failed_title": "Wörterbuch nicht geladen",
  "settings.glossary_failed":
    "Prüfe deine Internetverbindung und versuche es erneut.",
  "settings.glossary_retry": "Erneut versuchen",
} as const;

export default settings;
