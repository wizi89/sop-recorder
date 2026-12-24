# Datenschutz bei der Aufnahme

Was der Recorder bei einer Aufnahme festhält, was davon an den Server geht, was geprüft wird und
was nicht. Stand: die Version mit „Aktives Fenster“, „Passwortfelder schwärzen“ und den
Schwärzungen auf dem Prüfbildschirm. Ältere Versionen kennen weder die Schwärzungen noch die
Prüfmarkierungen.

## Was aufgenommen wird

- **Ein Screenshot pro Schritt:** bei jedem Klick und bei der Eingabetaste.
  - **Windows, „Aktives Fenster“ (Standard):** nur das Fenster, in dem geklickt wird, zusammen
    mit seinen Dialogen und Menüs. Taskleiste und andere Fenster sind nicht zu sehen, außer
    bei einem Klick auf die Taskleiste: dann nur diese.
  - **Klick auf den Desktop:** der ganze Bildschirm, wenn sich kein aktives Fenster bestimmen
    lässt. Solche Schritte werden zur Prüfung markiert (siehe unten).
  - **„Ganzer Bildschirm“:** der Bildschirm, auf dem geklickt wird, mit Taskleiste,
    Benachrichtigungen und allen sichtbaren Fenstern.
  - **macOS:** immer der ganze Bildschirm, ohne Schwärzen von Passwortfeldern.
- **Ton:** das Mikrofon, während die Aufnahme läuft.
- **Pro Schritt:** Zeitpunkt, Klickposition, Auslöser (Klick oder Eingabetaste), der
  Aufnahmebereich, das Ergebnis der Passwortprüfung und ob die Liste der offenen Fenster
  unvollständig war.

Nicht aufgenommen werden getippter Text (nur die Eingabetaste wird erkannt), Namen von
Bedienelementen, andere Maustasten und das Scrollen.

## Was vor dem Speichern geschwärzt wird (Windows)

- **Passwortfelder**, wenn „Passwortfelder schwärzen“ eingeschaltet ist (Standard). Das gilt
  auch für Felder, in die nicht geklickt wurde. Gefundene Felder werden geschwärzt, bevor der
  Screenshot auf die Festplatte geschrieben wird. Es entsteht also keine ungeschwärzte Kopie
  eines gefundenen Feldes.
- **Fenster anderer Programme**, die über dem aufgenommenen Fenster liegen, in der Einstellung
  „Aktives Fenster“: Benachrichtigungen, Info-Center, Schnelleinstellungen, Fenster, die
  immer im Vordergrund sind, Kontextmenüs anderer Programme und Vorschaubilder der Taskleiste. Sie werden dort geschwärzt, wo sie das Fenster überdecken.
  Einblendungen, durch die man hindurchklicken kann (etwa eine Diktierleiste), bleiben sichtbar.
- **Lücken:** Liegt ein Dialog weit entfernt von seinem Hauptfenster, wird die Fläche zwischen
  beiden geschwärzt.

## Was geprüft wird und was nicht

**Geprüft:**

- **Passwortfelder auf Windows**, wenn das Schwärzen eingeschaltet ist.
  - Lässt sich ein Schritt nicht sicher prüfen, markiert der Prüfbildschirm ihn mit „Prüfen“:
    zum Beispiel eine Prüfung, die zu lange dauert.
  - Ebenso markiert werden Schritte, bei denen statt des aktiven Fensters der ganze Bildschirm
    aufgenommen wurde, Schritte, bei denen die Liste der offenen Fenster unvollständig war
    (dann ist eine Benachrichtigung oder ein anderes Fenster darüber vielleicht nicht geschwärzt; mit und ohne
    Schwärzen von Passwortfeldern), und Schritte ohne Aufzeichnung, wie sie aufgenommen wurden
    (Aufnahmen älterer Versionen).
  - „Erstellen“ geht erst, wenn „Ich habe die markierten Schritte geprüft“ angehakt ist.
- **Bestimmte Daten auf dem Server:** Bevor die KI die Anleitung schreibt, werden Transkript und
  Bildschirmtext nach E-Mail-Adressen, IBANs, IP-Adressen, Steuer-IDs sowie Kreditkarten-,
  Sozialversicherungs- und Personalausweisnummern durchsucht. Bei einem Fund wird keine Anleitung
  erstellt.
  - Die Prüfung findet nicht alles. IP-Adressen, Steuer-IDs, Sozialversicherungs- und
    Personalausweisnummern findet sie nur, wenn ein passendes Wort davor steht, zum Beispiel
    „Steuer-ID“.
  - Namen, Anschriften, Passwörter und vertrauliche Inhalte erkennt sie nicht, Telefonnummern nur
    selten.
  - Durchsucht wird Text. Die Texterkennung für die Screenshots und die Spracherkennung für den Ton
    laufen deshalb vor der Prüfung.
  - Sie lässt sich in den Einstellungen abschalten.

**Nicht geprüft:**

- **Der Inhalt des Tons auf Ihrem PC:** Was Sie sagen, wird gesendet und erst auf dem Server als
  Transkript durchsucht.
- **Alles andere, was im aufgenommenen Fenster sichtbar ist:** Namen, E-Mail-Adressen, Kunden-
  oder Kontodaten und Text in gewöhnlichen Eingabefeldern bleiben sichtbar, solange Sie sie
  nicht selbst schwärzen.
- **Sichtbar geschaltete Passwörter:** Ein Passwort, das mit „Passwort anzeigen“ sichtbar
  gemacht wurde, ist kein Passwortfeld mehr und wird nicht geschwärzt.
- **„Ganzer Bildschirm“:** Fenster anderer Programme werden nicht geschwärzt, nur Passwortfelder.
- **macOS:** Dort wird nichts automatisch geschwärzt.
- **Gelöschte Schritte:** Was ein gelöschter Schritt geöffnet hat, wird im Screenshot des
  nächsten Schritts nicht geschwärzt.

**Nicht aufgenommen:** Klicks und die Eingabetaste in Programmen, die mit Administratorrechten
laufen, werden nicht aufgenommen, auch nicht in Installationsprogrammen und in der
Windows-Sicherheitsabfrage. Von dort gelangt nichts in die Aufnahme. Solange ein solches Fenster
vorne ist, sagt es die Aufnahmeleiste. Der Prüfbildschirm zeigt an der Stelle, an der es
geschah, „Nicht aufgenommen“ mit den Namen der Programme (nicht den Fenstertiteln). Diese Angabe
bleibt auf Ihrem PC und wird nicht hochgeladen; was Sie in dieser Zeit sagen, wird wie bisher
mit dem Ton gesendet.

## Schwärzen und Löschen auf dem Prüfbildschirm

- **Schwärzen:** Klicken Sie einen Schritt an, um ihn vergrößert zu öffnen. Ziehen Sie dort
  einen Rahmen auf („Schwärzen“). Die Rahmen werden beim Zeichnen gespeichert, überstehen einen
  Neustart und lassen sich bis zum Erstellen wieder entfernen.
- **Wann die Rahmen wirken:** Sie werden erst beim Hochladen in eine Kopie eingebrannt. Die
  Screenshot-Dateien auf Ihrem PC bleiben unverändert. Kann ein Rahmen nicht angewendet werden,
  wird nichts hochgeladen, und Sie kommen zurück zum Prüfbildschirm.
- **Spätere Rahmen:** Rahmen wirken nur auf Uploads, die nach dem Zeichnen stattfinden. Eine
  Anleitung, die vorher erstellt wurde, behält ihre Screenshots auf dem Server, bis sie dort
  gelöscht wird.
- **„Schritt löschen“:** Entfernt den Screenshot und seine Angaben. Der Ton wird nicht
  geschnitten. Was Sie während dieses Schritts gesagt haben, wird mitgesendet und kann im Text
  eines benachbarten Schritts erscheinen.
  Was dieser Schritt geöffnet hat (ein Menü, ein Dialog, eine Seite), kann im Screenshot des
  nächsten Schritts noch zu sehen sein. Schwärzen Sie es dort.

## Was den Rechner verlässt

Beim Erstellen (und nur dann) werden an den CogniClone-Server gesendet:

- **Die Screenshots:** jeder nicht gelöschte Screenshot, so wie er gespeichert wurde, also
  zugeschnitten und mit geschwärzten Passwortfeldern und fremden Fenstern, dazu mit den
  eingebrannten Rahmen vom Prüfbildschirm.
- **Der Ton** der ganzen Aufnahme.
- **Die Angaben pro Schritt** (siehe oben) und die Zahl der Schritte je Aufnahmebereich und je
  Ergebnis der Passwortprüfung, dazu die Zahl der Schritte mit unvollständiger Fensterliste.
- **Titel, Pipeline-Auswahl und Modell.**
- **Eine zufällige Kennung des Sendens** (Upload-Schlüssel): dieselbe bei jedem Versuch, damit der
  Server eine schon angenommene Aufnahme nicht ein zweites Mal verarbeitet. Sie verrät nichts über
  Sie oder die Aufnahme.

Jede Anfrage an den Server nennt außerdem die Version des Recorders, damit der Server einen
veralteten Recorder zum Aktualisieren auffordern kann. Sie verrät nichts über Sie oder Ihren
Rechner.

Während der Aufnahme wird nichts gesendet. Was sonst gesendet wird, etwa ein Fehlerbericht nur
nach Ihrer Zustimmung, steht in [ARCHITECTURE.md](./ARCHITECTURE.md#what-leaves-the-machine).

## Was auf dem Server bleibt

- **Die hochgeladene Aufnahme** (Ton und Screenshots, wie gesendet) wartet dort verschlüsselt,
  bis die Anleitung erstellt ist oder die Erstellung endgültig fehlschlägt, und wird dann
  gelöscht. Klappt das nicht sofort, holt der Server es nach, sobald die Aufnahme älter als
  24 Stunden ist.
- **Screenshots, Transkripte und Anleitungen** bleiben dort gespeichert,
  bis Sie die Anleitung löschen. Ihr Inhalt ist verschlüsselt. Unverschlüsselt bleiben
  einzelne Angaben dazu, zum Beispiel Datum und Besitzer, Zahlenwerte für die Suche, die aus dem
  Text der Anleitung berechnet sind, Kurznamen aus Titeln und die Anweisungen, mit denen Sie eine
  Anleitung neu erstellen lassen.
- **Sicherungskopien** entstehen regelmäßig. Was Sie auf dem Server löschen, bleibt darin noch eine
  Zeit lang erhalten, bis auch die Kopie gelöscht wird. Das kann auch eine hochgeladene Aufnahme
  mit Ton betreffen, die während der Sicherung noch auf ihre Verarbeitung wartete.
- **Inhalte der KI-Aufrufe** (was an die KI-Dienste geht und von dort zurückkommt) werden nicht
  gespeichert, außer Ihr Unternehmen hat das eingeschaltet.

## Was auf Ihrem Rechner bleibt

**Die Aufnahmedatei.** Jede Aufnahme ist eine Datei im Datenordner der App
(`recordings/<id>.sqlite`), nicht im Ausgabeordner. Sie enthält:

- den Ton,
- die Screenshots, mit geschwärzten Passwortfeldern und fremden Fenstern, aber **ohne** die
  Rahmen vom Prüfbildschirm,
- die Angaben pro Schritt,
- die gezeichneten Rahmen,
- die Fenster, die nicht aufgenommen werden konnten (nur Programmnamen),
- den Auftrag beim Server (Auftragsnummer, Zeitpunkt, Stand und gegebenenfalls die Fehlermeldung).

Eine Aufnahme, aus der keine Anleitung erstellt wurde, löscht der Recorder 30 Tage nach dem
Beenden der Aufnahme. Eine Aufnahme, aus der eine Anleitung erstellt wurde, bleibt, bis Sie sie
auf der Seite „Aufnahmen“ löschen. „Verwerfen“ auf dem Prüfbildschirm und „Abbrechen“ in der
Aufnahmeleiste löschen die Datei sofort.

**Der Anleitungsordner.** Jede Anleitung bekommt im Ausgabeordner einen eigenen Ordner mit
`guide.md`, `guide.pdf` und dem Unterordner `bilder/`. In `bilder/` liegt eine Kopie jedes
Screenshots der Anleitung, **mit** den eingebrannten Rahmen vom Prüfbildschirm. Erneutes Erstellen
schreibt den Ordner neu; Änderungen an `guide.md` gehen dabei verloren. Den Anleitungsordner
verwalten Sie selbst; der Recorder löscht ihn nicht.

**Aufnahme-Ordner älterer Versionen.** Ordner, die frühere Versionen im Ausgabeordner angelegt
haben, bleiben, wie sie sind: Der Recorder liest, verschiebt und löscht sie nicht. Eine dort
noch nicht erstellte Aufnahme wird nicht mehr angeboten. Nur ein Auftrag, der vor dem Update an
den Server übergeben wurde, wird in dieser Version noch abgeholt; seine Anleitung landet in
diesem Ordner.
