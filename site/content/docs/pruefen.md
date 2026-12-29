+++
title = "Prüfbericht prüfen"
description = "Anleitung auf Deutsch für Wasserversorger und Labore: einen XWasser-Prüfbericht vor dem Versand prüfen."
weight = 20

[extra]
lang = "de"
seo_title = "XWasser-Prüfbericht vor dem Versand an SHAPTH prüfen"
+++

Sie haben einen Prüfbericht als XML-Datei bekommen und möchten wissen, ob ein Grenzwert überschritten ist und
ob SHAPTH den Bericht annimmt?

**Ohne Installation:** [Prüfbericht im Browser prüfen](@/pruefen.md). Die Datei bleibt auf Ihrem Rechner.

**Mit einem Befehl:** Dafür brauchen Sie nur ein Programm, [uv](https://docs.astral.sh/uv/).

```bash
uvx xwasser check bericht.xml
```

Auch hier wird nichts übertragen. Das Ergebnis ist dasselbe.

## Viele Berichte auf einmal

Statt einer Datei können Sie einen Ordner angeben:

```bash
uvx xwasser check berichte
```

Am Ende steht eine Übersicht. So sehen Sie sofort, welche Berichte Sie brauchen:

```text
Übersicht
  nichts gefunden     berichte/rathaus.xml
  HANDELN             berichte/schule.xml
  nicht alles geprüft berichte/turnhalle.xml
  nur Hinweise        berichte/wasserwerk.xml
```

## Was die Wörter bedeuten

| Wort | Bedeutung |
|---|---|
| `HANDELN` | Jemand muss nach dem Gesetz etwas tun, zum Beispiel einen überschrittenen Grenzwert anzeigen. Der Text sagt, wer und was. |
| `ABGELEHNT` | SHAPTH lehnt den Bericht so ab. |
| `ABLEHNBAR` | SHAPTH kann den Bericht so ablehnen. |
| `HINWEIS` | Gut zu wissen, zum Beispiel wenn die Bewertung des Labors nicht zum Messwert passt. |
| `laut Labor` | Dafür gibt es keine Zahl, zum Beispiel beim Geruch. Es zählt, was das Labor sagt. |
| `nicht geprüft` | Dieser Wert ließ sich nicht mit einem Grenzwert vergleichen. Der Grund steht dabei. |

SHAPTH setzt seine Regeln schrittweise durch. Was ablehnbar ist, geht also vielleicht heute noch durch.

Zu jedem Befund steht die Zeile in der Datei. Ist der Bericht vom Labor, schicken Sie dem Labor am besten den
ganzen Text.

## „Nicht geprüft“ heißt nicht „in Ordnung“

Steht dort `nicht geprüft`, fehlt dem Programm etwas, zum Beispiel die Einheit. Bewertet das Labor einen solchen Wert
als überschritten, steht das trotzdem bei den Befunden. Pestizide erkennt
die Prüfung nur, wenn Sie ihr die
[amtliche Parameterliste](https://www.xrepository.de/details/urn:xoev-de:xwasser:codeliste:shapth-parameter)
im Format Genericode geben:

```bash
uvx xwasser check --parameters shapth-parameter_5.xml bericht.xml
```

## Was sind XWasser und SHAPTH?

XWasser ist der Datenstandard der öffentlichen Verwaltung für Trinkwasserdaten. Prüfberichte gehen damit als XML-Datei über
die Plattform SHAPTH an das Gesundheitsamt.

## Ab wann ist XWasser Pflicht?

Das regelt jedes Land mit einer
[Allgemeinverfügung](https://shapth.info/allgemeinverfuegungen) (Stand 18.12.2026):

- **Ab 01.01.2027:** Baden-Württemberg, Brandenburg, Bremen, Hamburg, Mecklenburg-Vorpommern, Niedersachsen,
  Nordrhein-Westfalen und Sachsen. Einige Länder haben Übergangsfristen.
- **Ab 01.07.2027:** Bayern, Berlin und Schleswig-Holstein.
- **Noch ohne Verfügung:** Hessen, Rheinland-Pfalz, Saarland, Sachsen-Anhalt und Thüringen.

## Was die Prüfung nicht sieht

- Ob SHAPTH die Kennungen von Untersuchungsstelle, Anlage und Probennahmestelle kennt.
- Ob das Gesundheitsamt für Ihr Gebiet andere Werte zugelassen hat.
- Ob die Signatur echt ist.

Die Prüfung hilft, Fehler vor dem Versand zu finden. Sie ersetzt nicht die Beurteilung durch das Labor oder das
Gesundheitsamt.
